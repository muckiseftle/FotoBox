//! Events: every photo belongs to one event (wedding, birthday, …). The admin
//! creates, switches, renames, deletes and exports them; guests only ever see
//! the photos of the active event.
//!
//! After every start of the booth the kiosk asks for the event (admin login
//! required), so a box that comes from yesterday's party never mixes guests.
//! "Start" means a boot of the machine: on Linux the kernel's boot id is
//! remembered with the confirmation, so a mere service restart (an update in
//! the night, a crash) does not lock the kiosk in the middle of a party.

use crate::auth::AdminAuth;
use crate::drives;
use crate::error::ApiError;
use crate::state::AppState;
use crate::zipstore::{DosTime, ZipStore};
use axum::body::Body;
use axum::extract::{Path, Request, State};
use axum::http::{header, Method, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::Json;
use bytes::Bytes;
use chrono::{Datelike, Local, NaiveDateTime, TimeZone, Timelike, Utc};
use serde::Deserialize;
use serde_json::{json, Value};
use snap_core::models::{Event, Photo};
use snap_core::settings::{self, keys};
use std::io::Write;
use std::sync::{Mutex, OnceLock};

const DEFAULT_NAME: &str = "Mein Event";

/// Identifies this boot of the machine (or, where unknown, this process).
fn boot_id() -> &'static str {
    static ID: OnceLock<String> = OnceLock::new();
    ID.get_or_init(|| {
        std::fs::read_to_string("/proc/sys/kernel/random/boot_id")
            .map(|s| s.trim().to_string())
            .ok()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(snap_core::ids::new_token)
    })
}

/// Validate an event name typed by the admin.
fn valid_name(name: &str) -> Result<String, ApiError> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 80 {
        return Err(ApiError::bad_request(
            "Der Event-Name braucht 1 bis 80 Zeichen.",
        ));
    }
    if name.chars().any(char::is_control) {
        return Err(ApiError::bad_request(
            "Der Event-Name enthält ungültige Zeichen.",
        ));
    }
    Ok(name.to_string())
}

/// The event new photos go into. Creates the first one on demand (adopting
/// photos from before events existed).
pub async fn active(st: &AppState) -> Result<Event, ApiError> {
    if let Some(ulid) = settings::get(&st.db, keys::ACTIVE_EVENT).await? {
        if let Ok(ev) = Event::by_ulid(&st.db, &ulid).await {
            return Ok(ev);
        }
    }
    let ev = match Event::newest(&st.db).await? {
        Some(ev) => ev,
        None => {
            let name = settings::get_or(&st.db, keys::EVENT_NAME, "").await?;
            let name = if name.trim().is_empty() {
                DEFAULT_NAME.to_string()
            } else {
                name
            };
            let ev = Event::create(&st.db, &name).await?;
            settings::adopt_global(&st.db, &ev.ulid).await?;
            ev
        }
    };
    Event::adopt_orphans(&st.db, ev.id).await?;
    make_active(st, &ev).await?;
    Ok(ev)
}

/// Switch everything to `ev`: its design and settings apply from the next
/// request on (see `snap_core::settings`); the WiFi card follows if needed.
async fn make_active(st: &AppState, ev: &Event) -> Result<(), ApiError> {
    let radio = || async {
        let mut v = Vec::new();
        for k in [
            keys::HOTSPOT_ENABLED,
            keys::HOTSPOT_SSID,
            keys::HOTSPOT_PASSWORD,
            keys::AIRDROP_ENABLED,
            keys::AIRDROP_NAME,
        ] {
            v.push(settings::get(&st.db, k).await?);
        }
        Ok::<_, ApiError>(v)
    };
    let before = radio().await?;
    settings::set(&st.db, keys::ACTIVE_EVENT, &ev.ulid).await?;
    settings::set(&st.db, keys::EVENT_NAME, &ev.name).await?;
    if radio().await? != before {
        crate::hotspot::push_helper_config(st).await?;
        crate::airdrop::settings_changed();
    }
    Ok(())
}

/// Admin pages send the event they were opened for (`X-Event`). If another
/// event became active meanwhile, a change must not land in the wrong one.
pub async fn guard_event(State(st): State<AppState>, req: Request, next: Next) -> Response {
    let wanted = req
        .headers()
        .get("x-event")
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);
    if let Some(wanted) = wanted {
        let safe = matches!(*req.method(), Method::GET | Method::HEAD);
        let active = settings::get(&st.db, keys::ACTIVE_EVENT)
            .await
            .ok()
            .flatten();
        if !safe && active.is_some_and(|a| a != wanted) {
            return ApiError::new(
                StatusCode::CONFLICT,
                "Inzwischen läuft ein anderes Event – bitte die Seite neu laden.",
            )
            .into_response();
        }
    }
    next.run(req).await
}

async fn confirm(st: &AppState) -> Result<(), ApiError> {
    settings::set(&st.db, keys::EVENT_CONFIRMED_BOOT, boot_id()).await?;
    Ok(())
}

async fn prompt_enabled(st: &AppState) -> Result<bool, ApiError> {
    Ok(settings::get_or(&st.db, keys::EVENT_PROMPT, "true").await? == "true")
}

/// First-run setup: the event typed into the wizard becomes the active one.
pub async fn start_first(st: &AppState, name: &str) -> Result<(), ApiError> {
    let name = valid_name(name).unwrap_or_else(|_| DEFAULT_NAME.to_string());
    let ev = match Event::newest(&st.db).await? {
        Some(ev) => {
            Event::rename(&st.db, ev.id, &name).await?;
            Event::by_ulid(&st.db, &ev.ulid).await?
        }
        None => {
            let ev = Event::create(&st.db, &name).await?;
            settings::adopt_global(&st.db, &ev.ulid).await?;
            ev
        }
    };
    Event::adopt_orphans(&st.db, ev.id).await?;
    make_active(st, &ev).await?;
    confirm(st).await
}

// ---- Public: what the kiosk needs ------------------------------------------

/// `GET /api/events/current`: the active event and whether the admin still
/// has to confirm it after this start.
pub async fn current(State(st): State<AppState>) -> Result<Json<Value>, ApiError> {
    let ev = active(&st).await?;
    let count = Photo::count_event(&st.db, ev.id).await?;
    let setup_done = settings::is_setup_complete(&st.db).await?;
    let confirmed = settings::get(&st.db, keys::EVENT_CONFIRMED_BOOT)
        .await?
        .is_some_and(|b| b == boot_id());
    let needed = setup_done && prompt_enabled(&st).await? && !confirmed;
    Ok(Json(json!({
        "event": { "ulid": ev.ulid, "name": ev.name, "created_at": ev.created_at },
        "photo_count": count,
        "confirm_needed": needed,
    })))
}

// ---- Admin ------------------------------------------------------------------

pub async fn list(_admin: AdminAuth, State(st): State<AppState>) -> Result<Json<Value>, ApiError> {
    let active = active(&st).await?;
    let mut events = Vec::new();
    for ev in Event::list(&st.db).await? {
        let (primary, background) = crate::branding::colours_of(&st, &ev.ulid).await;
        let mut v = serde_json::to_value(&ev).unwrap_or_default();
        v["primary"] = json!(primary);
        v["background"] = json!(background);
        events.push(v);
    }
    Ok(Json(json!({
        "active": active.ulid,
        "prompt": prompt_enabled(&st).await?,
        "events": events,
    })))
}

#[derive(Deserialize)]
pub struct NewEvent {
    name: String,
}

#[derive(Deserialize)]
pub struct CreateEvent {
    name: String,
    /// Take design and settings from this event (empty = start fresh).
    #[serde(default)]
    copy_from: String,
}

/// Create an event and switch to it.
pub async fn create(
    _admin: AdminAuth,
    State(st): State<AppState>,
    Json(req): Json<CreateEvent>,
) -> Result<Json<Value>, ApiError> {
    let name = valid_name(&req.name)?;
    let source = match req.copy_from.as_str() {
        "" => None,
        ulid => Some(Event::by_ulid(&st.db, ulid).await?),
    };
    let ev = Event::create(&st.db, &name).await?;
    if let Some(source) = source {
        settings::event_copy(&st.db, &source.ulid, &ev.ulid).await?;
        // The title on screen usually names the old party; start with the
        // new event's name (the default when no title is set).
        clear_title(&st, &ev.ulid).await?;
    }
    make_active(&st, &ev).await?;
    confirm(&st).await?;
    Ok(Json(json!({ "ok": true, "ulid": ev.ulid })))
}

async fn clear_title(st: &AppState, ulid: &str) -> Result<(), ApiError> {
    if let Some(raw) = settings::event_get(&st.db, ulid, keys::THEME).await? {
        if let Ok(mut theme) = serde_json::from_str::<Value>(&raw) {
            theme["title"] = json!("");
            theme["subtitle"] = json!("");
            settings::event_set(&st.db, ulid, keys::THEME, &theme.to_string()).await?;
        }
    }
    Ok(())
}

/// Switch to an existing event (also confirms it for this start).
pub async fn activate(
    _admin: AdminAuth,
    State(st): State<AppState>,
    Path(ulid): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let ev = Event::by_ulid(&st.db, &ulid).await?;
    make_active(&st, &ev).await?;
    confirm(&st).await?;
    Ok(Json(json!({ "ok": true })))
}

/// Keep the current event after a start.
pub async fn confirm_current(
    _admin: AdminAuth,
    State(st): State<AppState>,
) -> Result<Json<Value>, ApiError> {
    active(&st).await?;
    confirm(&st).await?;
    Ok(Json(json!({ "ok": true })))
}

pub async fn rename(
    _admin: AdminAuth,
    State(st): State<AppState>,
    Path(ulid): Path<String>,
    Json(req): Json<NewEvent>,
) -> Result<Json<Value>, ApiError> {
    let name = valid_name(&req.name)?;
    let ev = Event::by_ulid(&st.db, &ulid).await?;
    Event::rename(&st.db, ev.id, &name).await?;
    if active(&st).await?.ulid == ulid {
        settings::set(&st.db, keys::EVENT_NAME, &name).await?;
    }
    Ok(Json(json!({ "ok": true })))
}

/// Delete an event with all its photos (never the active one).
pub async fn delete(
    _admin: AdminAuth,
    State(st): State<AppState>,
    Path(ulid): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let ev = Event::by_ulid(&st.db, &ulid).await?;
    if active(&st).await?.ulid == ev.ulid {
        return Err(ApiError::bad_request(
            "Das laufende Event kann nicht gelöscht werden – erst ein anderes wählen.",
        ));
    }
    let design = crate::branding::files_of(&st, &ev.ulid).await;
    let photos = Event::delete(&st.db, ev.id).await?;
    crate::branding::clean_up(&st, design).await;
    for p in &photos {
        let _ = tokio::fs::remove_file(st.config.photos_dir.join(&p.original_path)).await;
        if let Some(t) = &p.thumb_path {
            let _ = tokio::fs::remove_file(st.config.photos_dir.join(t)).await;
        }
    }
    Ok(Json(json!({ "ok": true, "photos": photos.len() })))
}

#[derive(Deserialize)]
pub struct Prompt {
    prompt: bool,
}

pub async fn set_prompt(
    _admin: AdminAuth,
    State(st): State<AppState>,
    Json(req): Json<Prompt>,
) -> Result<Json<Value>, ApiError> {
    settings::set(
        &st.db,
        keys::EVENT_PROMPT,
        if req.prompt { "true" } else { "false" },
    )
    .await?;
    Ok(Json(json!({ "ok": true })))
}

// ---- Export -----------------------------------------------------------------

/// A file name part from the event name: ASCII letters, digits and dashes.
fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        let rep: &str = match c {
            'ä' => "ae",
            'ö' => "oe",
            'ü' => "ue",
            'Ä' => "Ae",
            'Ö' => "Oe",
            'Ü' => "Ue",
            'ß' => "ss",
            '&' => "und",
            c if c.is_ascii_alphanumeric() => {
                out.push(c);
                continue;
            }
            _ => "-",
        };
        out.push_str(rep);
    }
    let parts: Vec<&str> = out.split('-').filter(|p| !p.is_empty()).collect();
    let s = parts.join("-");
    if s.is_empty() {
        "Event".to_string()
    } else {
        s.chars().take(60).collect()
    }
}

/// Local time of a photo (`created_at` is UTC from SQLite).
fn taken_at(p: &Photo) -> chrono::DateTime<Local> {
    NaiveDateTime::parse_from_str(&p.created_at, "%Y-%m-%d %H:%M:%S")
        .map(|n| Utc.from_utc_datetime(&n).with_timezone(&Local))
        .unwrap_or_else(|_| Local::now())
}

struct Item {
    name: String,
    path: std::path::PathBuf,
    when: DosTime,
}

/// Which photos of an event go into a ZIP.
pub enum Zip {
    All,
    Only(std::collections::HashSet<String>),
}

/// Archive entries in the order the photos were taken.
async fn items(st: &AppState, ev: &Event, which: &Zip) -> Result<(String, Vec<Item>), ApiError> {
    let folder = slug(&ev.name);
    let photos = Photo::all_of_event(&st.db, ev.id).await?;
    let items = photos
        .iter()
        .enumerate()
        .filter(|(_, p)| match which {
            Zip::All => true,
            Zip::Only(tokens) => tokens.contains(&p.token),
        })
        .map(|(i, p)| {
            let t = taken_at(p);
            let kind = match p.kind.as_str() {
                "single" => String::new(),
                k => format!("_{k}"),
            };
            Item {
                name: format!(
                    "{folder}/{:04}_{}{kind}.jpg",
                    i + 1,
                    t.format("%Y-%m-%d_%H-%M-%S")
                ),
                path: st.config.photos_dir.join(&p.original_path),
                when: DosTime::new(
                    t.year(),
                    t.month(),
                    t.day(),
                    t.hour(),
                    t.minute(),
                    t.second(),
                ),
            }
        })
        .collect();
    Ok((folder, items))
}

/// Sends what the ZIP writer produces to the HTTP response in 256 KiB chunks.
struct ChannelWriter {
    tx: tokio::sync::mpsc::Sender<std::io::Result<Bytes>>,
    buf: Vec<u8>,
}

const CHUNK: usize = 256 * 1024;

impl Write for ChannelWriter {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        self.buf.extend_from_slice(data);
        if self.buf.len() >= CHUNK {
            self.flush()?;
        }
        Ok(data.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        if self.buf.is_empty() {
            return Ok(());
        }
        let chunk = Bytes::from(std::mem::take(&mut self.buf));
        self.tx.blocking_send(Ok(chunk)).map_err(|_| {
            std::io::Error::new(std::io::ErrorKind::BrokenPipe, "Download abgebrochen")
        })
    }
}

/// `GET /api/events/{ulid}/export.zip`: all photos of an event as one ZIP.
pub async fn download(
    _admin: AdminAuth,
    State(st): State<AppState>,
    Path(ulid): Path<String>,
) -> Result<Response, ApiError> {
    let ev = Event::by_ulid(&st.db, &ulid).await?;
    zip_response(&st, &ev, Zip::All).await
}

/// Exact size of the archive, so phones can show progress. `None` when a
/// photo is missing or the archive needs ZIP64 records.
async fn zip_size(items: &[Item]) -> Option<u64> {
    let mut total = 22;
    for it in items {
        let len = tokio::fs::metadata(&it.path).await.ok()?.len();
        total += len + 30 + 46 + 2 * it.name.len() as u64;
    }
    (total < u64::from(u32::MAX) && items.len() < 0xFFFF).then_some(total)
}

/// Stream photos as one ZIP while it is written (no temporary file, no
/// waiting).
pub async fn zip_response(st: &AppState, ev: &Event, which: Zip) -> Result<Response, ApiError> {
    let (folder, items) = items(st, ev, &which).await?;
    if items.is_empty() {
        return Err(ApiError::new(
            StatusCode::NOT_FOUND,
            "Keine Fotos gefunden.",
        ));
    }
    let size = zip_size(&items).await;
    let (tx, mut rx) = tokio::sync::mpsc::channel::<std::io::Result<Bytes>>(8);
    tokio::task::spawn_blocking(move || {
        let err_tx = tx.clone();
        let mut zip = ZipStore::new(ChannelWriter {
            tx,
            buf: Vec::with_capacity(CHUNK),
        });
        let result = (|| -> std::io::Result<()> {
            for it in &items {
                match std::fs::read(&it.path) {
                    Ok(data) => zip.add(&it.name, &data, it.when)?,
                    // A photo deleted meanwhile is left out – unless the size
                    // was already promised; then the download has to fail.
                    Err(e) if size.is_some() => return Err(e),
                    Err(_) => {}
                }
            }
            zip.finish()?.flush()
        })();
        if let Err(e) = result {
            let _ = err_tx.blocking_send(Err(e));
        }
    });
    let body = async_stream::stream! {
        while let Some(chunk) = rx.recv().await {
            yield chunk;
        }
    };
    let disposition = format!(
        "attachment; filename=\"{folder}_{}.zip\"",
        Local::now().format("%Y-%m-%d")
    );
    let mut res = (
        [
            (header::CONTENT_TYPE, "application/zip".to_string()),
            (header::CONTENT_DISPOSITION, disposition),
            (header::CACHE_CONTROL, "no-store".to_string()),
        ],
        Body::from_stream(body),
    )
        .into_response();
    if let Some(size) = size {
        res.headers_mut()
            .insert(header::CONTENT_LENGTH, size.into());
    }
    Ok(res)
}

/// Progress of the running / last export onto a drive.
#[derive(Clone, Default, serde::Serialize)]
pub struct ExportJob {
    running: bool,
    event: String,
    drive: String,
    done: usize,
    total: usize,
    bytes: u64,
    files: Vec<String>,
    error: Option<String>,
    skipped: usize,
}

static JOB: Mutex<Option<ExportJob>> = Mutex::new(None);

fn job() -> std::sync::MutexGuard<'static, Option<ExportJob>> {
    JOB.lock().unwrap_or_else(|e| e.into_inner())
}

fn update(f: impl FnOnce(&mut ExportJob)) {
    if let Some(j) = job().as_mut() {
        f(j);
    }
}

#[derive(Deserialize)]
pub struct ExportReq {
    /// A device from `GET /api/drives`.
    device: String,
}

/// `POST /api/events/{ulid}/export`: write the event's ZIP onto a USB drive
/// (mounted on demand). Runs in the background; progress via `export_status`.
pub async fn export_to_drive(
    _admin: AdminAuth,
    State(st): State<AppState>,
    Path(ulid): Path<String>,
    Json(req): Json<ExportReq>,
) -> Result<Json<Value>, ApiError> {
    if job().as_ref().is_some_and(|j| j.running) {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            "Es läuft schon ein Export.",
        ));
    }
    let ev = Event::by_ulid(&st.db, &ulid).await?;
    let drive = drives::find(&req.device)
        .await
        .map_err(ApiError::bad_request)?;
    let mount = drives::mount(&req.device)
        .await
        .map_err(ApiError::bad_request)?;
    let (folder, items) = items(&st, &ev, &Zip::All).await?;
    if items.is_empty() {
        return Err(ApiError::bad_request("Dieses Event hat noch keine Fotos."));
    }
    let dir = std::path::Path::new(&mount).join("SnapStation");
    let stamp = Local::now().format("%Y-%m-%d_%H-%M").to_string();
    let limit = drive.max_file_size();
    *job() = Some(ExportJob {
        running: true,
        event: ev.name.clone(),
        drive: drive.name.clone(),
        total: items.len(),
        ..Default::default()
    });

    tokio::task::spawn_blocking(move || {
        let result = write_archives(&dir, &format!("{folder}_{stamp}"), &items, limit);
        update(|j| {
            j.running = false;
            if let Err(e) = result {
                j.error = Some(match e.kind() {
                    std::io::ErrorKind::StorageFull => "Der Datenträger ist voll.".to_string(),
                    std::io::ErrorKind::PermissionDenied
                    | std::io::ErrorKind::ReadOnlyFilesystem => {
                        "Der Datenträger ist schreibgeschützt.".to_string()
                    }
                    _ => format!("Export fehlgeschlagen: {e}"),
                });
            }
        });
    });
    Ok(Json(json!({ "ok": true })))
}

/// Write one ZIP – or several parts when the drive cannot hold big files
/// (FAT32). Every part is fsynced before it counts as done.
fn write_archives(
    dir: &std::path::Path,
    base: &str,
    items: &[Item],
    limit: Option<u64>,
) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let mut part = 1;
    let mut zip: Option<(
        ZipStore<std::io::BufWriter<std::fs::File>>,
        std::path::PathBuf,
    )> = None;
    let open = |part: usize| -> std::io::Result<(
        ZipStore<std::io::BufWriter<std::fs::File>>,
        std::path::PathBuf,
    )> {
        let name = if limit.is_some() && part > 1 {
            format!("{base}_Teil{part}.zip")
        } else {
            format!("{base}.zip")
        };
        let path = dir.join(name);
        let file = std::fs::File::create(&path)?;
        Ok((
            ZipStore::new(std::io::BufWriter::with_capacity(1 << 20, file)),
            path,
        ))
    };
    let close = |z: ZipStore<std::io::BufWriter<std::fs::File>>,
                 path: std::path::PathBuf|
     -> std::io::Result<()> {
        let file = z.finish()?.into_inner().map_err(|e| e.into_error())?;
        file.sync_all()?;
        update(|j| {
            j.files.push(
                path.file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string(),
            )
        });
        Ok(())
    };
    for it in items {
        let data = match std::fs::read(&it.path) {
            Ok(d) => d,
            Err(_) => {
                update(|j| {
                    j.skipped += 1;
                    j.done += 1;
                });
                continue;
            }
        };
        // Start the next part before this photo would push the file past
        // the drive's limit (headers and directory need a little room).
        if let (Some(max), Some((z, _))) = (limit, zip.as_ref()) {
            let projected = z.written() + data.len() as u64 + 64 * 1024 * 1024;
            if projected > max {
                let (z, path) = zip.take().expect("open part");
                close(z, path)?;
                part += 1;
            }
        }
        if zip.is_none() {
            zip = Some(open(part)?);
        }
        let (z, _) = zip.as_mut().expect("open part");
        z.add(&it.name, &data, it.when)?;
        let len = data.len() as u64;
        update(|j| {
            j.done += 1;
            j.bytes += len;
        });
    }
    if let Some((z, path)) = zip {
        close(z, path)?;
    }
    Ok(())
}

pub async fn export_status(_admin: AdminAuth) -> Json<Value> {
    Json(json!({ "job": job().clone() }))
}

// ---- Drives -------------------------------------------------------------------

pub async fn list_drives(_admin: AdminAuth) -> Json<Value> {
    Json(json!({ "drives": drives::list().await }))
}

#[derive(Deserialize)]
pub struct DriveReq {
    device: String,
}

pub async fn eject_drive(
    _admin: AdminAuth,
    Json(req): Json<DriveReq>,
) -> Result<Json<Value>, ApiError> {
    if job().as_ref().is_some_and(|j| j.running) {
        return Err(ApiError::bad_request(
            "Bitte warten, bis der Export fertig ist.",
        ));
    }
    drives::eject(&req.device)
        .await
        .map_err(ApiError::bad_request)?;
    Ok(Json(json!({ "ok": true })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugs_are_file_name_safe() {
        assert_eq!(slug("Hochzeit Anna & Tom"), "Hochzeit-Anna-und-Tom");
        assert_eq!(slug("Geburtstag – Jürgen 60!"), "Geburtstag-Juergen-60");
        assert_eq!(slug("../../etc"), "etc");
        assert_eq!(slug("🎉"), "Event");
    }

    #[test]
    fn names_are_checked() {
        assert!(valid_name("  ").is_err());
        assert!(valid_name("a\nb").is_err());
        assert_eq!(
            valid_name(" Sommerfest ").ok().as_deref(),
            Some("Sommerfest")
        );
        assert!(valid_name(&"x".repeat(81)).is_err());
    }

    #[test]
    fn fat32_exports_are_split() {
        let dir = std::env::temp_dir().join(format!("snap-export-{}", snap_core::ids::new_token()));
        let src = dir.join("src");
        std::fs::create_dir_all(&src).unwrap();
        let mut items = Vec::new();
        for i in 0..5 {
            let p = src.join(format!("{i}.jpg"));
            std::fs::write(&p, vec![i as u8; 40 * 1024 * 1024]).unwrap();
            items.push(Item {
                name: format!("E/{i}.jpg"),
                path: p,
                when: DosTime::default(),
            });
        }
        *job() = Some(ExportJob::default());
        // 150 MB limit: 40 MB photos + 64 MB headroom → two photos per part.
        write_archives(&dir.join("out"), "E", &items, Some(150 * 1024 * 1024)).unwrap();
        let mut names: Vec<_> = std::fs::read_dir(dir.join("out"))
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
            .collect();
        names.sort();
        assert_eq!(names, ["E.zip", "E_Teil2.zip", "E_Teil3.zip"]);
        let total: usize = names
            .iter()
            .map(|n| {
                zip::ZipArchive::new(std::fs::File::open(dir.join("out").join(n)).unwrap())
                    .unwrap()
                    .len()
            })
            .sum();
        assert_eq!(total, 5);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
