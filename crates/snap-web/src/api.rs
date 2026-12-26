//! JSON/REST API handlers.

use crate::error::ApiError;
use crate::state::AppState;
use argon2::password_hash::rand_core::OsRng;
use argon2::password_hash::SaltString;
use argon2::{Argon2, PasswordHasher};
use axum::extract::{Path, Query, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use chrono::Local;
use serde::Deserialize;
use serde_json::{json, Value};
use snap_core::models::{NewPhoto, Photo};
use snap_core::{ids, settings};

/// Liveness probe.
pub async fn health() -> Json<Value> {
    Json(json!({ "status": "ok", "version": snap_core::VERSION }))
}

/// Aggregate status for the admin dashboard: camera, setup state, counts.
pub async fn status(State(st): State<AppState>) -> Json<Value> {
    let camera_state = st.camera.subscribe_state().borrow().clone();
    let event = crate::events::active(&st).await.ok();
    let photo_count = match &event {
        Some(ev) => Photo::count_event(&st.db, ev.id).await.unwrap_or(0),
        None => 0,
    };
    let setup_complete = settings::is_setup_complete(&st.db).await.unwrap_or(false);
    let event_name = event.map(|e| e.name).unwrap_or_default();

    let chosen = crate::options::text(&st, settings::keys::PRINTER)
        .await
        .unwrap_or_default();
    // A hanging print system must not hang the dashboard.
    let printers = tokio::time::timeout(
        std::time::Duration::from_secs(2),
        st.printer.list_printers(),
    )
    .await
    .ok()
    .and_then(Result::ok)
    .map_or(0, |list| crate::print::usable_printers(&list, &chosen));

    Json(json!({
        "version": snap_core::VERSION,
        "setup_complete": setup_complete,
        "event_name": event_name,
        "camera": {
            "info": st.camera.info(),
            "state": camera_state,
        },
        "photo_count": photo_count,
        "printer_count": printers,
    }))
}

#[derive(Deserialize)]
pub struct Page {
    limit: Option<i64>,
    offset: Option<i64>,
}

/// Photos of the active event, most recent first, paginated.
pub async fn list_photos(
    State(st): State<AppState>,
    Query(p): Query<Page>,
) -> Result<Json<Vec<Photo>>, ApiError> {
    let limit = p.limit.unwrap_or(50).clamp(1, 200);
    let offset = p.offset.unwrap_or(0).max(0);
    let ev = crate::events::active(&st).await?;
    Ok(Json(Photo::list_event(&st.db, ev.id, limit, offset).await?))
}

#[derive(Deserialize, Default)]
pub struct CaptureReq {
    /// Look chosen by the guest (only when the admin allows choosing).
    look: Option<String>,
    /// One shot of a collage: no frame, no print, no phone pairing – those
    /// apply to the finished collage.
    #[serde(default)]
    collage: bool,
}

/// Trigger the shutter, store the original + thumbnail, index it in the DB.
/// The stored image already carries the event's background, look and frame.
pub async fn capture(
    State(st): State<AppState>,
    req: Option<Json<CaptureReq>>,
) -> Result<Json<Photo>, ApiError> {
    let req = req.map(|Json(r)| r).unwrap_or_default();
    let shot = st.camera.capture().await?;

    let (jpeg, width, height) = render_capture(&st, shot, &req).await?;

    // Organize files on disk by year/month.
    let rel_dir = Local::now().format("%Y/%m").to_string();
    let dir = st.config.photos_dir.join(&rel_dir);
    tokio::fs::create_dir_all(&dir).await?;

    let fid = ids::new_ulid();
    let orig_rel = format!("{rel_dir}/{fid}.jpg");
    let thumb_rel = format!("{rel_dir}/{fid}_thumb.jpg");

    tokio::fs::write(st.config.photos_dir.join(&orig_rel), &jpeg).await?;

    // Thumbnailing is CPU-bound -> run off the async runtime.
    let thumb_src = jpeg.clone();
    let thumb =
        tokio::task::spawn_blocking(move || snap_imaging::thumbnail_jpeg(&thumb_src, 480, 80))
            .await
            .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))??;
    tokio::fs::write(st.config.photos_dir.join(&thumb_rel), &thumb).await?;

    let event = crate::events::active(&st).await?;
    let photo = Photo::insert(
        &st.db,
        NewPhoto {
            session_id: Some(event.id),
            original_path: orig_rel,
            thumb_path: Some(thumb_rel),
            width: Some(i64::from(width)),
            height: Some(i64::from(height)),
            kind: "single".to_string(),
        },
    )
    .await?;

    if req.collage {
        return Ok(Json(photo));
    }
    // Auto-print if enabled (best-effort; does not block the capture response
    // on a slow/faulty printer beyond the submit).
    crate::print::maybe_autoprint(&st, &photo).await;
    crate::hotspot::photo_taken(&photo.token);

    Ok(Json(photo))
}

/// Apply the event's background (chroma key), look and frame to a fresh shot.
/// Without any of them the camera's own JPEG is kept untouched.
async fn render_capture(
    st: &AppState,
    shot: snap_camera::CaptureResult,
    req: &CaptureReq,
) -> Result<(Vec<u8>, u32, u32), ApiError> {
    use settings::keys;
    let key = crate::chroma::load_chroma(st).await?;
    let background = if key.enabled {
        crate::chroma::load_selected_background(st).await?
    } else {
        None
    };
    let chosen = if crate::options::flag(st, keys::FILTER_CHOICE).await? {
        req.look.clone()
    } else {
        None
    };
    let look = match chosen {
        Some(l) => snap_imaging::Look::parse(&l),
        None => snap_imaging::Look::parse(&crate::options::text(st, keys::PHOTO_FILTER).await?),
    };
    let frame = if req.collage {
        None
    } else {
        crate::branding::frame_bytes(st).await?
    };
    let wish = crate::camera::wants_bright_faces(st, shot.exposure.as_ref()).await?;
    if background.is_none() && look.is_none() && frame.is_none() && wish.is_none() {
        return Ok((shot.jpeg, shot.width, shot.height));
    }
    let camera = st.camera.clone();
    let out = tokio::task::spawn_blocking(
        move || -> Result<(Vec<u8>, u32, u32), snap_imaging::ImagingError> {
            let mut img = snap_imaging::decode(&shot.jpeg)?.into_rgb8();
            if let Some(wish) = wish {
                let v = crate::camera::judge(&camera, &img, shot.exposure.as_ref(), wish);
                // The background picture is bright enough, and the key was
                // calibrated on the colours of the camera.
                if background.is_none() && v.gain > 1.0 {
                    snap_imaging::light::brighten(&mut img, v.gain);
                } else if background.is_none() && look.is_none() && frame.is_none() {
                    return Ok((shot.jpeg, shot.width, shot.height));
                }
            }
            if let Some(bg) = background {
                img = snap_imaging::composite(&img, &bg, &key);
            }
            if let Some(look) = look {
                snap_imaging::apply_look(&mut img, look);
            }
            let mut img = image::DynamicImage::ImageRgb8(img);
            if let Some(frame) = frame {
                img = snap_imaging::apply_frame(&img, &snap_imaging::decode(&frame)?);
            }
            Ok((
                snap_imaging::encode_jpeg(&img, 92)?,
                img.width(),
                img.height(),
            ))
        },
    )
    .await
    .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))??;
    Ok(out)
}

/// Delete a photo (guest action). Allowed only when at least one of the delete
/// toggles is enabled; the frontend decides which contexts show the button.
pub async fn delete_photo(
    State(st): State<AppState>,
    Path(token): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let gallery = crate::options::flag(&st, settings::keys::ALLOW_DELETE_GALLERY).await?;
    let after = crate::options::flag(&st, settings::keys::ALLOW_DELETE_AFTER_CAPTURE).await?;
    if !gallery && !after {
        return Err(ApiError::new(
            StatusCode::FORBIDDEN,
            "Löschen ist deaktiviert",
        ));
    }
    let photo = Photo::delete_by_token(&st.db, &token).await?;
    let _ = tokio::fs::remove_file(st.config.photos_dir.join(&photo.original_path)).await;
    if let Some(t) = photo.thumb_path {
        let _ = tokio::fs::remove_file(st.config.photos_dir.join(&t)).await;
    }
    Ok(Json(json!({ "ok": true })))
}

/// Serve a photo's full-resolution original by its public share token.
pub async fn photo_file(
    State(st): State<AppState>,
    Path(token): Path<String>,
) -> Result<Response, ApiError> {
    let photo = Photo::by_token(&st.db, &token).await?;
    serve_image(st.config.photos_dir.join(&photo.original_path)).await
}

/// Serve a photo's thumbnail (falls back to the original).
pub async fn thumb_file(
    State(st): State<AppState>,
    Path(token): Path<String>,
) -> Result<Response, ApiError> {
    let photo = Photo::by_token(&st.db, &token).await?;
    let rel = photo.thumb_path.unwrap_or(photo.original_path);
    serve_image(st.config.photos_dir.join(&rel)).await
}

pub(crate) async fn serve_image(path: std::path::PathBuf) -> Result<Response, ApiError> {
    let bytes = tokio::fs::read(&path)
        .await
        .map_err(|_| ApiError::new(StatusCode::NOT_FOUND, "image file missing"))?;
    let mime = mime_guess::from_path(&path).first_or_octet_stream();
    Ok((
        [
            (header::CONTENT_TYPE, mime.as_ref()),
            (header::CACHE_CONTROL, "public, max-age=31536000, immutable"),
        ],
        bytes,
    )
        .into_response())
}

// ---- First-run setup wizard ------------------------------------------------

/// Setup status: whether the wizard has been completed and current basics.
pub async fn setup_status(State(st): State<AppState>) -> Result<Json<Value>, ApiError> {
    Ok(Json(json!({
        "complete": settings::is_setup_complete(&st.db).await?,
        "event_name": settings::get_or(&st.db, settings::keys::EVENT_NAME, "").await?,
        "language": settings::get_or(&st.db, settings::keys::LANGUAGE, "de").await?,
    })))
}

#[derive(Deserialize)]
pub struct SetupForm {
    admin_password: String,
    event_name: Option<String>,
    language: Option<String>,
}

/// Complete first-run setup: set the admin password and event basics.
pub async fn setup_submit(
    State(st): State<AppState>,
    Json(form): Json<SetupForm>,
) -> Result<Json<Value>, ApiError> {
    // First-run setup is open exactly once. Afterwards the password is changed
    // under "Bedienung & Sicherheit" (needs the current one), events under "Events".
    if settings::is_setup_complete(&st.db).await? {
        return Err(ApiError::new(
            StatusCode::FORBIDDEN,
            "Bereits eingerichtet — das Passwort lässt sich unter „Bedienung & Sicherheit“ ändern.",
        ));
    }
    if form.admin_password.len() < 6 {
        return Err(ApiError::bad_request(
            "Admin-Passwort muss mindestens 6 Zeichen haben.",
        ));
    }

    let hash = hash_password(&form.admin_password)
        .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    snap_core::models::admin::set_password_hash(&st.db, &hash).await?;

    if let Some(name) = form.event_name {
        crate::events::start_first(&st, &name).await?;
    }
    settings::set(
        &st.db,
        settings::keys::LANGUAGE,
        form.language.as_deref().unwrap_or("de"),
    )
    .await?;
    settings::set(&st.db, settings::keys::SETUP_COMPLETE, "true").await?;

    Ok(Json(json!({ "ok": true })))
}

fn hash_password(password: &str) -> Result<String, String> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| e.to_string())
}

#[derive(Deserialize)]
pub struct PasswordChange {
    current: String,
    new: String,
}

/// Change the admin password (needs the current one, not just a session).
pub async fn change_password(
    _admin: crate::auth::AdminAuth,
    State(st): State<AppState>,
    Json(req): Json<PasswordChange>,
) -> Result<Json<Value>, ApiError> {
    use argon2::{PasswordHash, PasswordVerifier};
    let hash = snap_core::models::admin::password_hash(&st.db)
        .await?
        .ok_or_else(|| ApiError::bad_request("Noch kein Passwort gesetzt."))?;
    let parsed = PasswordHash::new(&hash)
        .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    if Argon2::default()
        .verify_password(req.current.as_bytes(), &parsed)
        .is_err()
    {
        return Err(ApiError::new(
            StatusCode::FORBIDDEN,
            "Das aktuelle Passwort stimmt nicht.",
        ));
    }
    if req.new.chars().count() < 6 {
        return Err(ApiError::bad_request(
            "Das neue Passwort braucht mindestens 6 Zeichen.",
        ));
    }
    let hash =
        hash_password(&req.new).map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    snap_core::models::admin::set_password_hash(&st.db, &hash).await?;
    Ok(Json(json!({ "ok": true })))
}
