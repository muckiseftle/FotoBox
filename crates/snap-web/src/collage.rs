//! Collage / multi-shot: an endpoint that composes several already-captured
//! photos into one collage image (and removes the sources). Settings: `options.rs`.

use crate::error::ApiError;
use crate::state::AppState;
use axum::extract::State;
use axum::http::StatusCode;
use axum::Json;
use chrono::Local;
use serde::Deserialize;
use snap_core::ids;
use snap_core::models::{NewPhoto, Photo};
use snap_core::settings::keys;

/// Map a layout id to (cols, rows, shot count).
pub fn layout_dims(layout: &str) -> (u32, u32, usize) {
    match layout {
        "strip1x3" => (1, 3, 3),
        "strip1x4" => (1, 4, 4),
        "duo1x2" => (1, 2, 2),
        "grid2x3" => (2, 3, 6),
        _ => (2, 2, 4), // grid2x2 default
    }
}

#[derive(Deserialize)]
pub struct ComposeReq {
    /// Share tokens of the already-captured shots, in order.
    tokens: Vec<String>,
    layout: String,
}

/// Compose the given shots into a single collage photo, delete the sources,
/// and return the new photo. The shots are produced by the normal capture
/// endpoint (with `collage: true`), so background and look are already applied.
pub async fn compose(
    State(st): State<AppState>,
    Json(req): Json<ComposeReq>,
) -> Result<Json<Photo>, ApiError> {
    let (cols, rows, _count) = layout_dims(&req.layout);
    if req.tokens.is_empty() || req.tokens.len() > 12 {
        return Err(ApiError::bad_request("ungültige Anzahl Bilder"));
    }

    // Load the source images from disk.
    let mut sources = Vec::new();
    for tok in &req.tokens {
        let photo = Photo::by_token(&st.db, tok).await?;
        let bytes = tokio::fs::read(st.config.photos_dir.join(&photo.original_path))
            .await
            .map_err(|_| ApiError::new(StatusCode::NOT_FOUND, "Quellbild fehlt"))?;
        sources.push(bytes);
    }

    let paper = match crate::options::text(&st, keys::COLLAGE_PAPER)
        .await?
        .as_str()
    {
        "black" => [16, 14, 20],
        "brand" => crate::branding::rgb(&crate::branding::load_theme(&st).await?.primary),
        _ => [255, 255, 255],
    };

    // Compose off the async runtime (CPU-bound).
    let jpeg =
        tokio::task::spawn_blocking(move || -> Result<Vec<u8>, snap_imaging::ImagingError> {
            let imgs = sources
                .iter()
                .map(|b| snap_imaging::decode(b))
                .collect::<Result<Vec<_>, _>>()?;
            let collage = snap_imaging::compose_collage(&imgs, cols, rows, paper);
            snap_imaging::encode_jpeg(&collage, 90)
        })
        .await
        .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))??;

    // Save the collage as a new photo.
    let rel_dir = Local::now().format("%Y/%m").to_string();
    let dir = st.config.photos_dir.join(&rel_dir);
    tokio::fs::create_dir_all(&dir).await?;
    let fid = ids::new_ulid();
    let orig_rel = format!("{rel_dir}/{fid}.jpg");
    let thumb_rel = format!("{rel_dir}/{fid}_thumb.jpg");
    tokio::fs::write(st.config.photos_dir.join(&orig_rel), &jpeg).await?;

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
            width: None,
            height: None,
            kind: "collage".to_string(),
        },
    )
    .await?;

    // Remove the individual source shots so only the collage remains.
    for tok in &req.tokens {
        if let Ok(src) = Photo::delete_by_token(&st.db, tok).await {
            let _ = tokio::fs::remove_file(st.config.photos_dir.join(&src.original_path)).await;
            if let Some(t) = src.thumb_path {
                let _ = tokio::fs::remove_file(st.config.photos_dir.join(&t)).await;
            }
        }
    }

    crate::print::maybe_autoprint(&st, &photo).await;
    crate::hotspot::photo_taken(&photo.token);
    Ok(Json(photo))
}
