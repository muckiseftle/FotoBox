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
use snap_print::{JobState, PrintError, PrintOptions, PrinterInfo, PrinterState};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Longest wait for the system's printer search.
const SEARCH_SECONDS: u32 = 45;
/// Longest wait until a cleared queue is free.
const CLEAR_SECONDS: u32 = 8;
/// So long a single print may take; a SELPHY needs about one minute.
const PATIENCE_SECONDS: u64 = 240;

/// Clearing the queue and handing in a photo never overlap: a new job must not
/// vanish together with the old ones.
static QUEUE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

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

/// Recent print jobs.
pub async fn jobs(_admin: AdminAuth, State(st): State<AppState>) -> Result<Json<Value>, ApiError> {
    // Kept up to date by `follow`.
    let jobs = print_jobs::recent(&st.db, 50).await?;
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

/// The printer to use right now, ready for a new photo.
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
    if target.state == PrinterState::Stopped {
        // Released as it is, it would print the old photo again.
        clear_queue(st, &target.name, &target.message).await?;
    }
    Ok(target.name.clone())
}

/// Throw away everything that waits and let the printer go on. A photo is never
/// printed later or twice by itself: whoever still wants it presses the button.
async fn clear_queue(st: &AppState, printer: &str, why: &str) -> Result<(), ApiError> {
    tracing::warn!("print: clearing the queue of {printer}: {why}");
    // First the outcome, so that nobody takes the vanished jobs for printed.
    for job in print_jobs::give_up(&st.db, why).await? {
        st.printer.cancel(&job).await;
    }
    // A stopped printer and jobs of others need root: snapstation-printer-clear.path.
    if let Some(request) = setup_request().map(|r| r.with_file_name("printer-clear")) {
        tokio::fs::write(&request, printer).await?;
    }
    for _ in 0..CLEAR_SECONDS * 4 {
        let stopped = st.printer.list_printers().await.is_ok_and(|all| {
            all.iter()
                .any(|p| p.name == printer && p.state == PrinterState::Stopped)
        });
        let empty = st
            .printer
            .waiting(printer)
            .await
            .map_or(true, |w| w.is_empty());
        if !stopped && empty {
            break;
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    Ok(())
}

/// Admin: throw away everything that waits.
pub async fn clear(_admin: AdminAuth, State(st): State<AppState>) -> Result<Json<Value>, ApiError> {
    let settings = load_settings(&st).await?;
    let _queue = QUEUE.lock().await;
    let available = st.printer.list_printers().await.map_err(print_err)?;
    if let Some(p) = snap_print::choose(&available, &settings.printer) {
        clear_queue(&st, &p.name, "abgebrochen").await?;
    }
    Ok(Json(json!({ "ok": true })))
}

/// How a print is going, for the guest who waits for it.
pub async fn job(
    State(st): State<AppState>,
    axum::extract::Path(id): axum::extract::Path<i64>,
) -> Result<Json<Value>, ApiError> {
    let (status, message) = print_jobs::outcome(&st.db, id).await?;
    Ok(Json(json!({ "status": status, "message": message })))
}

/// After a start: what was open before is not printed any more.
pub(crate) async fn start_over(st: &AppState) {
    match print_jobs::give_up(&st.db, "abgebrochen").await {
        Ok(jobs) => {
            for job in jobs {
                st.printer.cancel(&job).await;
            }
        }
        Err(e) => tracing::warn!("print: {e}"),
    }
}

/// Watch a job until it is printed or the printer gives up.
async fn follow(st: AppState, id: i64, printer: String, job_ref: String, copies: u32) {
    let patience = Duration::from_secs(PATIENCE_SECONDS * u64::from(copies));
    let mut place = None;
    let mut since = Instant::now();
    loop {
        tokio::time::sleep(Duration::from_secs(2)).await;
        // Somebody else cleared the queue.
        if !print_jobs::outcome(&st.db, id)
            .await
            .is_ok_and(|(status, _)| status == "queued" || status == "printing")
        {
            return;
        }
        let Ok(waiting) = st.printer.waiting(&printer).await else {
            continue;
        };
        let now = waiting.iter().position(|j| *j == job_ref);
        if now.is_none() {
            let _ = print_jobs::finish(&st.db, id, "done", None).await;
            return;
        }
        if now != place {
            place = now;
            since = Instant::now();
        }
        let printers = st.printer.list_printers().await.unwrap_or_default();
        let trouble = printers
            .iter()
            .find(|p| p.name == printer)
            .filter(|p| p.state == PrinterState::Stopped || !p.connected)
            .map(|p| p.message.clone());
        let trouble = trouble
            .or_else(|| (since.elapsed() > patience).then(|| "Der Drucker antwortet nicht".into()));
        if let Some(why) = trouble {
            let _queue = QUEUE.lock().await;
            // Somebody was faster, and maybe the next photo is on its way already.
            if !print_jobs::outcome(&st.db, id)
                .await
                .is_ok_and(|(status, _)| status == "queued" || status == "printing")
            {
                return;
            }
            if let Err(e) = clear_queue(&st, &printer, &why).await {
                tracing::warn!("print: {}", e.message);
            }
            return;
        }
    }
}

/// Submit a print for a photo, enforcing the limit and recording the job.
/// Honest failures (e.g. "kein Papier") are stored and returned as errors.
async fn do_print(st: &AppState, photo: &Photo, wanted: Option<u32>) -> Result<Value, ApiError> {
    let settings = load_settings(st).await?;

    let _queue = QUEUE.lock().await;
    // Tapped again because nothing seemed to happen.
    if print_jobs::is_open(&st.db, photo.id).await? {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            "Dieses Foto wird gerade schon gedruckt",
        ));
    }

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
            if matches!(state, JobState::Queued | JobState::Printing) {
                tokio::spawn(follow(st.clone(), id, target.clone(), job_ref, opts.copies));
            }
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
    let _queue = QUEUE.lock().await;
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
