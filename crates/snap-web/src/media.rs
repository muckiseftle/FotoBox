//! Pictures from a USB stick or hard drive: the booth has no file manager, and
//! the browser's own file dialog only ever sees the empty home of the kiosk.
//!
//! While the admin page shows its picture window it asks for the drives every
//! moment. New ones are mounted right away – read-only, so a drive may simply
//! be pulled again, and so NTFS drives that Windows did not shut down cleanly
//! open as well. When nobody looks any more, they are unmounted.

use crate::auth::AdminAuth;
use crate::drives::{self, Drive};
use crate::error::ApiError;
use crate::intake::{self, Target};
use crate::state::AppState;
use axum::extract::{Query, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// Nobody asked for this long: the window is closed.
const LOOKING: Duration = Duration::from_secs(40);
/// A drive that could not be mounted gets another chance after this time.
const RETRY: Duration = Duration::from_secs(12);
/// A disk just plugged in shows its partitions a moment later; only then is it
/// worth saying that there are none.
const SETTLE: Duration = Duration::from_secs(8);
/// Hard drives may have to spin up first.
const SLOW_DISK: Duration = Duration::from_secs(25);
const MAX_ENTRIES: usize = 3000;
const THUMB_SIDE: u32 = 360;
/// Pictures decoded at the same time for the overview.
static THUMBS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(3);

enum Mount {
    /// No file system found yet, first seen then.
    Settling(Instant),
    /// Under way.
    Pending,
    /// Mounted here for looking; to be unmounted again.
    Ours,
    Failed(String, Instant),
}

#[derive(Default)]
struct Shelf {
    asked: Option<Instant>,
    mounts: HashMap<String, Mount>,
    /// Device → where it is mounted, as of the last look.
    roots: HashMap<String, PathBuf>,
}

static SHELF: Mutex<Option<Shelf>> = Mutex::new(None);

fn shelf<T>(f: impl FnOnce(&mut Shelf) -> T) -> T {
    let mut s: MutexGuard<Option<Shelf>> = SHELF.lock().unwrap_or_else(|e| e.into_inner());
    f(s.get_or_insert_with(Shelf::default))
}

#[derive(Serialize)]
struct DriveView {
    #[serde(flatten)]
    drive: Drive,
    /// `ready`, `opening` or `error`.
    state: &'static str,
    message: String,
}

/// File systems that cannot be opened here at all, and why.
fn unreadable(fstype: &str) -> Option<&'static str> {
    match fstype {
        "BitLocker" | "crypto_LUKS" => {
            Some("Verschlüsselt. Bitte am Computer entsperren und die Bilder auf ein anderes Laufwerk kopieren.")
        }
        "apfs" => Some("Mac-Format (APFS), das kann die Fotobox nicht lesen. Bitte ein Laufwerk mit exFAT, NTFS oder FAT32."),
        "" => Some("Leer oder in einem Format, das die Fotobox nicht kennt. Bitte ein Laufwerk mit exFAT, NTFS oder FAT32."),
        _ => None,
    }
}

fn settling(s: &mut Shelf, drive: &Drive, now: Instant) -> bool {
    let seen = s
        .mounts
        .entry(drive.device.clone())
        .or_insert(Mount::Settling(now));
    matches!(seen, Mount::Settling(t) if now.duration_since(*t) < SETTLE)
}

/// `GET /api/media`: the drives plugged in right now.
pub async fn drives(_admin: AdminAuth) -> Json<Value> {
    let list = drives::plugged_in().await;
    let now = Instant::now();
    let mut to_mount = Vec::new();
    let views: Vec<DriveView> = shelf(|s| {
        s.asked = Some(now);
        s.mounts
            .retain(|dev, _| list.iter().any(|d| d.device == *dev));
        s.roots = list
            .iter()
            .filter_map(|d| Some((d.device.clone(), d.mountpoint.clone()?.into())))
            .collect();
        list.into_iter()
            .map(|drive| {
                let (state, message) = if drive.mountpoint.is_some() {
                    ("ready", String::new())
                } else if drive.managed && drive.fstype.is_empty() && settling(s, &drive, now) {
                    ("opening", String::new())
                } else if let Some(why) = unreadable(&drive.fstype).filter(|_| drive.managed) {
                    ("error", why.to_string())
                } else {
                    match s.mounts.get(&drive.device) {
                        Some(Mount::Failed(why, at)) if now.duration_since(*at) < RETRY => {
                            ("error", why.clone())
                        }
                        Some(Mount::Pending) => ("opening", String::new()),
                        _ => {
                            s.mounts.insert(drive.device.clone(), Mount::Pending);
                            to_mount.push(drive.device.clone());
                            ("opening", String::new())
                        }
                    }
                };
                DriveView {
                    drive,
                    state,
                    message,
                }
            })
            .collect()
    });
    for device in to_mount {
        tokio::spawn(async move {
            let result = drives::mount_to_look(&device).await;
            if let Err(why) = &result {
                tracing::warn!("USB drive {device}: {why}");
            }
            shelf(|s| {
                // Gone in the meantime?
                if let Some(m) = s.mounts.get_mut(&device) {
                    *m = match result {
                        Ok(()) => Mount::Ours,
                        Err(why) => Mount::Failed(why, Instant::now()),
                    };
                }
            });
        });
    }
    Json(json!({ "drives": views }))
}

/// Unmount a drive that was only opened for looking, e.g. because an export
/// needs to write to it.
pub(crate) async fn release(device: &str) {
    let ours = shelf(|s| {
        s.roots.remove(device);
        matches!(s.mounts.remove(device), Some(Mount::Ours))
    });
    if ours {
        if let Err(e) = drives::unmount(device).await {
            tracing::info!("USB drive {device} not unmounted: {e}");
        }
    }
}

/// Runs for the life of the server: lets go of the drives once nobody looks.
pub async fn tidy_up() {
    loop {
        tokio::time::sleep(Duration::from_secs(10)).await;
        let done: Vec<String> = shelf(|s| {
            if s.asked.is_some_and(|t| t.elapsed() < LOOKING) {
                return Vec::new();
            }
            s.mounts
                .iter()
                .filter(|(_, m)| matches!(m, Mount::Ours))
                .map(|(d, _)| d.clone())
                .collect()
        });
        for device in done {
            release(&device).await;
        }
    }
}

// ---- Folders and files ------------------------------------------------------------

#[derive(Deserialize)]
pub struct Place {
    device: String,
    /// Below the drive, with `/`; empty = the drive itself.
    #[serde(default)]
    path: String,
}

fn gone() -> ApiError {
    ApiError::new(
        StatusCode::NOT_FOUND,
        "Das Laufwerk ist nicht mehr angesteckt.",
    )
}

/// Resolve a path on a drive; never leads anywhere outside of it.
fn inside(root: &Path, relative: &str) -> Option<PathBuf> {
    let root = std::fs::canonicalize(root).ok()?;
    let p = std::fs::canonicalize(root.join(relative.trim_start_matches('/'))).ok()?;
    p.starts_with(&root).then_some(p)
}

/// Run file work on a drive off the async threads, and not forever.
async fn on_drive<T: Send + 'static>(
    place: &Place,
    f: impl FnOnce(PathBuf) -> Result<T, ApiError> + Send + 'static,
) -> Result<T, ApiError> {
    let root = shelf(|s| {
        s.asked = Some(Instant::now());
        s.roots.get(&place.device).cloned()
    })
    .ok_or_else(gone)?;
    let relative = place.path.clone();
    let work = tokio::task::spawn_blocking(move || f(inside(&root, &relative).ok_or_else(gone)?));
    tokio::time::timeout(SLOW_DISK, work)
        .await
        .map_err(|_| {
            ApiError::new(
                StatusCode::GATEWAY_TIMEOUT,
                "Das Laufwerk antwortet nicht. Bitte neu anstecken.",
            )
        })?
        .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
}

fn is_picture(name: &str) -> bool {
    let ext = name.rsplit_once('.').map_or("", |(_, e)| e);
    ["jpg", "jpeg", "png", "webp"]
        .iter()
        .any(|x| ext.eq_ignore_ascii_case(x))
}

fn is_hidden(name: &str) -> bool {
    name.starts_with('.')
        || name.starts_with('$')
        || matches!(
            name,
            "System Volume Information" | "RECYCLER" | "lost+found"
        )
}

#[derive(Serialize, Debug, PartialEq)]
struct Entry {
    name: String,
    folder: bool,
    size: u64,
    /// Seconds since 1970, so a changed picture gets a new thumbnail.
    changed: u64,
}

fn read_folder(dir: &Path) -> std::io::Result<(Vec<Entry>, bool)> {
    let mut out = Vec::new();
    let mut more = false;
    for e in std::fs::read_dir(dir)?.flatten() {
        let Ok(name) = e.file_name().into_string() else {
            continue;
        };
        if is_hidden(&name) {
            continue;
        }
        let Ok(meta) = e.metadata() else { continue };
        if !meta.is_dir() && !(meta.is_file() && is_picture(&name)) {
            continue;
        }
        if out.len() >= MAX_ENTRIES {
            more = true;
            break;
        }
        out.push(Entry {
            name,
            folder: meta.is_dir(),
            size: if meta.is_dir() { 0 } else { meta.len() },
            changed: meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_secs()),
        });
    }
    out.sort_by_cached_key(|e| (!e.folder, e.name.to_lowercase()));
    Ok((out, more))
}

/// `GET /api/media/folder`: sub-folders and pictures.
pub async fn folder(
    _admin: AdminAuth,
    Query(place): Query<Place>,
) -> Result<Json<Value>, ApiError> {
    let (entries, more) = on_drive(&place, |dir| {
        read_folder(&dir).map_err(|e| match e.kind() {
            std::io::ErrorKind::PermissionDenied => ApiError::new(
                StatusCode::FORBIDDEN,
                "Für diesen Ordner fehlt die Berechtigung.",
            ),
            _ => ApiError::new(
                StatusCode::NOT_FOUND,
                "Dieser Ordner lässt sich nicht öffnen.",
            ),
        })
    })
    .await?;
    Ok(Json(json!({ "entries": entries, "more": more })))
}

fn read_picture(file: &Path) -> Result<Vec<u8>, ApiError> {
    let unreadable = |_| {
        ApiError::new(
            StatusCode::NOT_FOUND,
            "Dieses Bild lässt sich nicht öffnen.",
        )
    };
    let meta = std::fs::metadata(file).map_err(unreadable)?;
    if !meta.is_file() || !is_picture(&file.to_string_lossy()) {
        return Err(ApiError::bad_request("Das ist kein Bild."));
    }
    if meta.len() > intake::MAX_BYTES as u64 {
        return Err(ApiError::new(
            StatusCode::PAYLOAD_TOO_LARGE,
            "Dieses Bild ist zu groß (höchstens 40 MB).",
        ));
    }
    std::fs::read(file).map_err(unreadable)
}

/// `GET /api/media/thumb`: a small version for the overview.
pub async fn thumb(_admin: AdminAuth, Query(place): Query<Place>) -> Result<Response, ApiError> {
    let _turn = THUMBS.acquire().await;
    let (kind, bytes) = on_drive(&place, |file| small(&read_picture(&file)?)).await?;
    Ok((
        [
            (header::CONTENT_TYPE, kind),
            (header::CACHE_CONTROL, "private, max-age=600"),
        ],
        bytes,
    )
        .into_response())
}

/// A small copy of a picture, still transparent where the original is.
pub(crate) fn small(raw: &[u8]) -> Result<(&'static str, Vec<u8>), ApiError> {
    let img = snap_imaging::decode_upload(raw, THUMB_SIDE).map_err(intake::not_an_image)?;
    if !img.color().has_alpha() {
        let jpeg = snap_imaging::encode_jpeg(&img, 80).map_err(intake::not_an_image)?;
        return Ok(("image/jpeg", jpeg));
    }
    let mut png = std::io::Cursor::new(Vec::new());
    img.write_to(&mut png, image::ImageFormat::Png)
        .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok(("image/png", png.into_inner()))
}

#[derive(Deserialize)]
pub struct TakeReq {
    #[serde(flatten)]
    place: Place,
    target: Target,
}

/// `POST /api/media/take`: use a picture from the drive in the design.
pub async fn take(
    _admin: AdminAuth,
    State(st): State<AppState>,
    Json(req): Json<TakeReq>,
) -> Result<Json<Value>, ApiError> {
    let raw = on_drive(&req.place, |file| read_picture(&file)).await?;
    let name = req.place.path.rsplit('/').next().unwrap_or("Hintergrund");
    intake::apply(&st, req.target, name, raw).await?;
    Ok(Json(json!({ "ok": true })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shows_folders_and_pictures_only() {
        let dir = std::env::temp_dir().join(format!("snap-media-{}", snap_core::ids::new_token()));
        for d in ["Zoo", "apfel", "$RECYCLE.BIN", "System Volume Information"] {
            std::fs::create_dir_all(dir.join(d)).unwrap();
        }
        for f in ["b.JPG", "A.png", "notiz.txt", ".versteckt.jpg", "film.mp4"] {
            std::fs::write(dir.join(f), b"x").unwrap();
        }
        let (entries, more) = read_folder(&dir).unwrap();
        let names: Vec<_> = entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["apfel", "Zoo", "A.png", "b.JPG"]);
        assert!(!more);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_new_disk_gets_time_to_show_its_partitions() {
        let mut s = Shelf::default();
        let disk = Drive {
            device: "/dev/sdx".into(),
            name: "Elements".into(),
            size: 1,
            fstype: String::new(),
            mountpoint: None,
            managed: true,
        };
        let now = Instant::now();
        assert!(settling(&mut s, &disk, now));
        assert!(settling(&mut s, &disk, now + SETTLE / 2));
        assert!(!settling(&mut s, &disk, now + SETTLE));
    }

    #[test]
    fn never_leaves_the_drive() {
        let base = std::env::temp_dir().join(format!("snap-media-{}", snap_core::ids::new_token()));
        let drive = base.join("drive");
        std::fs::create_dir_all(drive.join("Bilder")).unwrap();
        std::fs::write(base.join("geheim.jpg"), b"x").unwrap();
        assert!(inside(&drive, "").is_some());
        assert!(inside(&drive, "Bilder").is_some());
        assert!(inside(&drive, "../geheim.jpg").is_none());
        assert!(inside(&drive, "Bilder/../../geheim.jpg").is_none());
        assert!(inside(&drive, "/etc/passwd").is_none());
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink("/etc", drive.join("link")).unwrap();
            assert!(inside(&drive, "link/passwd").is_none());
        }
        std::fs::remove_dir_all(&base).unwrap();
    }
}
