//! Printing API: printer status, submitting prints, the job queue, plus
//! auto-print and per-photo print limits. Settings live in `options.rs`.

use crate::auth::AdminAuth;
use crate::error::ApiError;
use crate::state::AppState;
use axum::extract::State;
use axum::http::StatusCode;
use axum::Json;
use image::RgbImage;
use serde::Deserialize;
use serde_json::{json, Value};
use snap_core::models::{print_jobs, Photo};
use snap_core::settings::keys;
use snap_print::{JobState, PrintError, PrintOptions, PrinterInfo};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Longest wait for the system's printer search.
const SEARCH_SECONDS: u32 = 45;

struct PrintSettings {
    printer: String,
    copies: u32,
    media: String,
    /// What guests may ask for at once.
    max_copies: u32,
    /// Max prints per photo, 0 = unlimited.
    limit: i64,
}

fn print_err(e: PrintError) -> ApiError {
    ApiError::new(StatusCode::SERVICE_UNAVAILABLE, e.to_string())
}

fn job_state_str(s: JobState) -> &'static str {
    match s {
        JobState::Queued => "queued",
        JobState::Printing => "printing",
        JobState::Done => "done",
        JobState::Error => "error",
        JobState::Unknown => "unknown",
    }
}

/// Asks the system to search for printers and set them up
/// (`snapstation-printer-setup.path`). Without it there is only what CUPS has.
fn setup_request() -> Option<PathBuf> {
    std::env::var_os("SNAP_PRINTER_REQUEST").map(PathBuf::from)
}

/// What the last search by the system had to say.
fn setup_result(request: &Path) -> PathBuf {
    request.with_file_name("printer-setup.json")
}

async fn printer_view(st: &AppState) -> Result<Json<Value>, ApiError> {
    let printers = st.printer.list_printers().await.map_err(print_err)?;
    let mut problem = Value::Null;
    if let Some(request) = setup_request() {
        // An old complaint is void once a printer works.
        if !printers.iter().any(|p| p.connected && !p.discovered) {
            if let Ok(json) = tokio::fs::read(setup_result(&request)).await {
                problem = serde_json::from_slice::<Value>(&json)
                    .map_or(Value::Null, |v| v["problem"].clone());
            }
        }
    }
    Ok(Json(json!({
        "printers": printers,
        "problem": problem,
        "setup": setup_request().is_some(),
    })))
}

/// Detected printers.
pub async fn printers(
    _admin: AdminAuth,
    State(st): State<AppState>,
) -> Result<Json<Value>, ApiError> {
    printer_view(&st).await
}

/// Search for printers, set up new ones and return the list.
pub async fn search(
    _admin: AdminAuth,
    State(st): State<AppState>,
) -> Result<Json<Value>, ApiError> {
    if let Some(request) = setup_request() {
        let result = setup_result(&request);
        let modified = || std::fs::metadata(&result).and_then(|m| m.modified()).ok();
        let before = modified();
        tokio::fs::write(&request, b"").await?;
        // The helper removes the request when it starts and writes the result
        // when it is done.
        for _ in 0..SEARCH_SECONDS * 4 {
            tokio::time::sleep(Duration::from_millis(250)).await;
            if !request.exists() && modified() != before {
                break;
            }
        }
    }
    printer_view(&st).await
}

/// How many printers guests could print on right now.
pub(crate) fn usable_printers(printers: &[PrinterInfo], chosen: &str) -> usize {
    printers
        .iter()
        .filter(|p| p.connected && (!p.discovered || p.name == chosen))
        .count()
}

#[derive(Deserialize)]
pub struct PrintReq {
    token: String,
    /// Chosen by the guest (only when the admin allows more than one).
    copies: Option<u32>,
}

/// Print a photo identified by its share token.
pub async fn print_photo(
    State(st): State<AppState>,
    Json(req): Json<PrintReq>,
) -> Result<Json<Value>, ApiError> {
    let photo = Photo::by_token(&st.db, &req.token).await?;
    let result = do_print(&st, &photo, req.copies).await?;
    Ok(Json(result))
}

/// Recent print jobs, with active ones refreshed from the backend.
pub async fn jobs(_admin: AdminAuth, State(st): State<AppState>) -> Result<Json<Value>, ApiError> {
    let mut jobs = print_jobs::recent(&st.db, 50).await?;
    for job in jobs.iter_mut() {
        if job.status == "printing" || job.status == "queued" {
            if let Some(job_ref) = &job.job_ref {
                if let Ok(state) = st.printer.job_status(&job.printer, job_ref).await {
                    let new_status = job_state_str(state);
                    if new_status != job.status {
                        let _ = print_jobs::update_status(
                            &st.db,
                            job.id,
                            new_status,
                            job.message.as_deref(),
                        )
                        .await;
                        job.status = new_status.to_string();
                    }
                }
            }
        }
    }
    Ok(Json(json!({ "jobs": jobs })))
}

// ---- Shared logic ----------------------------------------------------------

async fn load_settings(st: &AppState) -> Result<PrintSettings, ApiError> {
    use crate::options::{int, text};
    Ok(PrintSettings {
        printer: text(st, keys::PRINTER).await?,
        copies: int(st, keys::PRINT_COPIES).await? as u32,
        media: text(st, keys::PRINT_MEDIA).await?,
        max_copies: int(st, keys::PRINT_MAX_COPIES).await? as u32,
        limit: int(st, keys::PRINT_LIMIT).await?,
    })
}

/// The printer to use right now.
async fn target(st: &AppState, settings: &PrintSettings) -> Result<String, ApiError> {
    let available = st.printer.list_printers().await.map_err(print_err)?;
    let Some(target) = snap_print::choose(&available, &settings.printer) else {
        return Err(ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "kein Drucker verfügbar",
        ));
    };
    if !target.connected {
        return Err(ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "Der Drucker ist ausgeschaltet oder nicht angesteckt",
        ));
    }
    Ok(target.name.clone())
}

/// Submit a print for a photo, enforcing the limit and recording the job.
/// Honest failures (e.g. "kein Papier") are stored and returned as errors.
async fn do_print(st: &AppState, photo: &Photo, wanted: Option<u32>) -> Result<Value, ApiError> {
    let settings = load_settings(st).await?;

    let target = target(st, &settings).await?;

    if settings.limit > 0 {
        let made = print_jobs::count_for_photo(&st.db, photo.id).await?;
        if made >= settings.limit {
            return Err(ApiError::new(
                StatusCode::TOO_MANY_REQUESTS,
                format!("Druck-Limit erreicht ({made}/{})", settings.limit),
            ));
        }
    }

    let opts = PrintOptions {
        copies: match wanted {
            Some(n) if settings.max_copies > 1 => n.clamp(1, settings.max_copies),
            _ => settings.copies.max(1),
        },
        media: (!settings.media.is_empty()).then(|| settings.media.clone()),
        fit: true,
    };
    let original = st.config.photos_dir.join(&photo.original_path);
    let look = (
        crate::options::int(st, keys::PRINT_BRIGHTNESS).await?,
        crate::options::int(st, keys::PRINT_WARMTH).await?,
    );
    let copy = if look == (0, 0) {
        None
    } else {
        let adapt = move |img: &mut RgbImage| {
            snap_imaging::light::for_paper(img, look.0, look.1);
        };
        match paper_copy(original.clone(), adapt).await {
            Ok(to) => Some(to),
            Err(e) => {
                tracing::warn!("print: no copy for paper: {e}");
                None
            }
        }
    };

    let submitted = st
        .printer
        .submit(&target, copy.as_ref().unwrap_or(&original), &opts)
        .await;
    // The printing system has its own copy by now.
    if let Some(copy) = copy {
        let _ = tokio::fs::remove_file(copy).await;
    }
    match submitted {
        Ok(job_ref) => {
            let state = st
                .printer
                .job_status(&target, &job_ref)
                .await
                .unwrap_or(JobState::Queued);
            let status = job_state_str(state);
            let id =
                print_jobs::insert(&st.db, photo.id, &target, Some(&job_ref), status, None).await?;
            Ok(json!({ "ok": true, "job_id": id, "printer": target, "status": status }))
        }
        Err(e) => {
            let message = e.to_string();
            print_jobs::insert(&st.db, photo.id, &target, None, "error", Some(&message)).await?;
            Err(ApiError::new(StatusCode::SERVICE_UNAVAILABLE, message))
        }
    }
}

/// A temporary copy of a photo, changed for printing.
async fn paper_copy(
    from: PathBuf,
    change: impl FnOnce(&mut RgbImage) + Send + 'static,
) -> Result<PathBuf, String> {
    tokio::task::spawn_blocking(move || {
        let jpeg = std::fs::read(from).map_err(|e| e.to_string())?;
        let mut img = snap_imaging::decode(&jpeg)
            .map_err(|e| e.to_string())?
            .into_rgb8();
        change(&mut img);
        let jpeg = snap_imaging::encode_jpeg(&image::DynamicImage::ImageRgb8(img), 95)
            .map_err(|e| e.to_string())?;
        let to = std::env::temp_dir().join(format!(
            "snapstation-print-{}.jpg",
            snap_core::ids::new_ulid()
        ));
        std::fs::write(&to, jpeg).map_err(|e| e.to_string())?;
        Ok(to)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The fields of the proof sheet: brightness and warmth, numbered from 1.
const PROOF: [snap_imaging::proof::Look; 8] = [
    (2, 0),
    (4, 0),
    (6, 0),
    (8, 0),
    (2, 2),
    (4, 2),
    (6, 2),
    (8, 2),
];

/// What the fields of the proof sheet stand for.
pub async fn proof_fields(_admin: AdminAuth) -> Json<Value> {
    Json(json!({ "fields": PROOF.map(|(brightness, warmth)| json!({
        "brightness": brightness, "warmth": warmth,
    })) }))
}

/// Print the event's latest photo with different brightness on one sheet.
/// Counts towards no limit, it is the operator's print.
pub async fn proof(_admin: AdminAuth, State(st): State<AppState>) -> Result<Json<Value>, ApiError> {
    let event = crate::events::active(&st).await?;
    let photos = Photo::list_event(&st.db, event.id, 1, 0).await?;
    let Some(photo) = photos.first() else {
        return Err(ApiError::bad_request(
            "In diesem Event gibt es noch kein Foto. Erst eins aufnehmen, dann den Probeabzug drucken.",
        ));
    };
    let settings = load_settings(&st).await?;
    let target = target(&st, &settings).await?;
    let sheet = paper_copy(st.config.photos_dir.join(&photo.original_path), |img| {
        *img = snap_imaging::proof::sheet(img, &PROOF);
    })
    .await
    .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    let opts = PrintOptions {
        copies: 1,
        media: (!settings.media.is_empty()).then(|| settings.media.clone()),
        fit: true,
    };
    let submitted = st.printer.submit(&target, &sheet, &opts).await;
    let _ = tokio::fs::remove_file(sheet).await;
    submitted.map_err(print_err)?;
    Ok(Json(json!({ "ok": true, "printer": target })))
}

/// Print automatically after capture when enabled (best-effort).
pub(crate) async fn maybe_autoprint(st: &AppState, photo: &Photo) {
    if !crate::options::flag(st, keys::AUTO_PRINT)
        .await
        .unwrap_or(false)
    {
        return;
    }
    match do_print(st, photo, None).await {
        Ok(_) => tracing::info!("auto-print queued for photo {}", photo.ulid),
        Err(e) => tracing::warn!("auto-print failed: {}", e.message),
    }
}
