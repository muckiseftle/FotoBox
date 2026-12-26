//! The design of an event: colours, title, logo, start-screen background and
//! photo frame. Everything here belongs to the active event – switching the
//! event switches the design (see `snap_core::settings`).
//!
//! Image files live in `branding/` under unique names, so events that were
//! copied from each other can share a file and browsers may cache them forever.

use crate::auth::AdminAuth;
use crate::error::ApiError;
use crate::state::AppState;
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::Json;
use serde::{Deserialize, Serialize};
use snap_core::settings::{self, keys};
use std::path::PathBuf;

/// House colours (docs/brand): "Blitz" on "Dunkelkammer".
pub(crate) const DEFAULT_PRIMARY: &str = "#ffd447";
pub(crate) const DEFAULT_BACKGROUND: &str = "#17131f";

#[derive(Serialize, Deserialize)]
pub struct Theme {
    #[serde(default = "default_primary")]
    pub primary: String,
    /// App background colour.
    #[serde(default = "default_background")]
    pub background: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub subtitle: String,
    #[serde(default)]
    pub logo_url: String,
    /// Kiosk background image shown when the live preview is off/on-demand.
    #[serde(default)]
    pub kiosk_bg_url: String,
    /// Transparent PNG laid over the photos.
    #[serde(default)]
    pub frame_url: String,
}

fn default_primary() -> String {
    DEFAULT_PRIMARY.to_string()
}
fn default_background() -> String {
    DEFAULT_BACKGROUND.to_string()
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            primary: default_primary(),
            background: default_background(),
            title: String::new(),
            subtitle: String::new(),
            logo_url: String::new(),
            kiosk_bg_url: String::new(),
            frame_url: String::new(),
        }
    }
}

pub(crate) fn valid_hex(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit())
}

/// `#rrggbb` → bytes (already validated colours only; anything else is black).
pub(crate) fn rgb(hex: &str) -> [u8; 3] {
    let ch = |i: usize| {
        hex.get(i..i + 2)
            .and_then(|s| u8::from_str_radix(s, 16).ok())
            .unwrap_or(0)
    };
    [ch(1), ch(3), ch(5)]
}

/// An image that belongs to the design.
#[derive(Clone, Copy)]
enum Slot {
    Logo,
    KioskBackground,
    Frame,
}

impl Slot {
    fn parse(name: &str) -> Result<Self, ApiError> {
        match name {
            "logo" => Ok(Self::Logo),
            "kiosk-bg" => Ok(Self::KioskBackground),
            "frame" => Ok(Self::Frame),
            _ => Err(ApiError::new(StatusCode::NOT_FOUND, "unbekanntes Bild")),
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::Logo => keys::LOGO_FILE,
            Self::KioskBackground => keys::KIOSK_BG_FILE,
            Self::Frame => keys::FRAME_FILE,
        }
    }
}

fn file_url(name: &str) -> String {
    if name.is_empty() {
        String::new()
    } else {
        format!("/branding/{name}")
    }
}

/// Current file of a slot; empty = none. Designs from before 0.7 only carry a
/// URL in the theme and use the fixed names of that time.
async fn slot_file(st: &AppState, slot: Slot, legacy: bool) -> Result<String, ApiError> {
    Ok(match settings::get(&st.db, slot.key()).await? {
        Some(name) => name,
        None if legacy => match slot {
            Slot::Logo => "logo.png".to_string(),
            Slot::KioskBackground => "kiosk-bg.jpg".to_string(),
            Slot::Frame => String::new(),
        },
        None => String::new(),
    })
}

pub(crate) async fn load_theme(st: &AppState) -> Result<Theme, ApiError> {
    let mut theme: Theme = match settings::get(&st.db, keys::THEME).await? {
        Some(s) => serde_json::from_str(&s).unwrap_or_default(),
        None => Theme::default(),
    };
    if !valid_hex(&theme.primary) {
        theme.primary = default_primary();
    }
    if !valid_hex(&theme.background) {
        theme.background = default_background();
    }
    let legacy_logo = !theme.logo_url.is_empty();
    let legacy_bg = !theme.kiosk_bg_url.is_empty();
    theme.logo_url = file_url(&slot_file(st, Slot::Logo, legacy_logo).await?);
    theme.kiosk_bg_url = file_url(&slot_file(st, Slot::KioskBackground, legacy_bg).await?);
    theme.frame_url = file_url(&slot_file(st, Slot::Frame, false).await?);
    Ok(theme)
}

/// Accent and background colour of any event, for the event list.
pub(crate) async fn colours_of(st: &AppState, event_ulid: &str) -> (String, String) {
    let theme: Theme = settings::event_get(&st.db, event_ulid, keys::THEME)
        .await
        .ok()
        .flatten()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    let or = |c: String, d: &str| if valid_hex(&c) { c } else { d.to_string() };
    (
        or(theme.primary, DEFAULT_PRIMARY),
        or(theme.background, DEFAULT_BACKGROUND),
    )
}

fn disk_path(st: &AppState, url: &str) -> Option<PathBuf> {
    let name = url.strip_prefix("/branding/")?;
    Some(st.config.data_dir.join("branding").join(name))
}

/// The event's logo, for QR codes.
pub(crate) async fn logo_bytes(st: &AppState) -> Option<Vec<u8>> {
    let path = disk_path(st, &load_theme(st).await.ok()?.logo_url)?;
    tokio::fs::read(path).await.ok()
}

/// The event's photo frame, when switched on.
pub(crate) async fn frame_bytes(st: &AppState) -> Result<Option<Vec<u8>>, ApiError> {
    if !crate::options::flag(st, keys::FRAME_ENABLED).await? {
        return Ok(None);
    }
    let Some(path) = disk_path(st, &load_theme(st).await?.frame_url) else {
        return Ok(None);
    };
    Ok(tokio::fs::read(path).await.ok())
}

pub async fn get_theme(State(st): State<AppState>) -> Result<Json<Theme>, ApiError> {
    Ok(Json(load_theme(&st).await?))
}

#[derive(Deserialize)]
pub struct ThemeIn {
    primary: String,
    background: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    subtitle: String,
}

/// Save colours and texts (images have their own endpoints).
pub async fn put_theme(
    _admin: AdminAuth,
    State(st): State<AppState>,
    Json(req): Json<ThemeIn>,
) -> Result<Json<Theme>, ApiError> {
    if !valid_hex(&req.primary) || !valid_hex(&req.background) {
        return Err(ApiError::bad_request("Farben bitte als #rrggbb angeben."));
    }
    let short = |s: &str| -> String {
        s.trim()
            .chars()
            .filter(|c| !c.is_control())
            .take(120)
            .collect()
    };
    let mut theme = load_theme(&st).await?;
    theme.primary = req.primary.to_ascii_lowercase();
    theme.background = req.background.to_ascii_lowercase();
    theme.title = short(&req.title);
    theme.subtitle = short(&req.subtitle);
    let serialized = serde_json::to_string(&theme)
        .map_err(|e| ApiError::new(StatusCode::BAD_REQUEST, e.to_string()))?;
    settings::set(&st.db, keys::THEME, &serialized).await?;
    Ok(Json(theme))
}

/// Remove a design file once no event uses it any more.
async fn drop_unused(st: &AppState, slot: Slot, name: &str) -> Result<(), ApiError> {
    // The fixed names from before 0.7 may be shared by all older events.
    if name.is_empty() || matches!(name, "logo.png" | "kiosk-bg.jpg") {
        return Ok(());
    }
    if !settings::event_uses(&st.db, slot.key(), name).await? {
        let _ = tokio::fs::remove_file(st.config.data_dir.join("branding").join(name)).await;
    }
    Ok(())
}

/// Design files of an event, to be cleaned up after it was deleted.
pub(crate) async fn files_of(st: &AppState, event_ulid: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for slot in ["logo", "kiosk-bg", "frame"] {
        if let Ok(s) = Slot::parse(slot) {
            if let Ok(Some(f)) = settings::event_get(&st.db, event_ulid, s.key()).await {
                out.push((slot.to_string(), f));
            }
        }
    }
    out
}

pub(crate) async fn clean_up(st: &AppState, files: Vec<(String, String)>) {
    for (slot, name) in files {
        if let Ok(slot) = Slot::parse(&slot) {
            let _ = drop_unused(st, slot, &name).await;
        }
    }
}

pub async fn upload(
    _admin: AdminAuth,
    State(st): State<AppState>,
    Path(slot): Path<String>,
    body: Bytes,
) -> Result<Json<Theme>, ApiError> {
    store(&st, &slot, body.to_vec()).await?;
    Ok(Json(load_theme(&st).await?))
}

/// Put an image into a slot of the active event's design.
pub(crate) async fn store(st: &AppState, slot: &str, raw: Vec<u8>) -> Result<(), ApiError> {
    let slot = Slot::parse(slot)?;
    let max_side = match slot {
        Slot::Logo => 1600,
        Slot::KioskBackground => 2560,
        // Laid over the photos of a DSLR.
        Slot::Frame => 6000,
    };
    let encoded =
        tokio::task::spawn_blocking(move || -> Result<Vec<u8>, snap_imaging::ImagingError> {
            let img = snap_imaging::decode_upload(&raw, max_side)?;
            if matches!(slot, Slot::KioskBackground) {
                return snap_imaging::encode_jpeg(&img, 88);
            }
            let mut buf = std::io::Cursor::new(Vec::new());
            img.to_rgba8()
                .write_to(&mut buf, image::ImageFormat::Png)
                .map_err(|e| snap_imaging::ImagingError::Encode(e.to_string()))?;
            Ok(buf.into_inner())
        })
        .await
        .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
        .map_err(crate::intake::not_an_image)?;

    let dir = st.config.data_dir.join("branding");
    tokio::fs::create_dir_all(&dir).await?;
    let (prefix, ext) = match slot {
        Slot::Logo => ("logo", "png"),
        Slot::KioskBackground => ("start", "jpg"),
        Slot::Frame => ("rahmen", "png"),
    };
    let name = format!("{prefix}-{}.{ext}", snap_core::ids::new_ulid());
    tokio::fs::write(dir.join(&name), &encoded).await?;

    let old = settings::get_or(&st.db, slot.key(), "").await?;
    settings::set(&st.db, slot.key(), &name).await?;
    if matches!(slot, Slot::Frame) {
        settings::set(&st.db, keys::FRAME_ENABLED, "true").await?;
    }
    drop_unused(st, slot, &old).await
}

pub async fn remove(
    _admin: AdminAuth,
    State(st): State<AppState>,
    Path(slot): Path<String>,
) -> Result<Json<Theme>, ApiError> {
    let slot = Slot::parse(&slot)?;
    let old = settings::get_or(&st.db, slot.key(), "").await?;
    settings::set(&st.db, slot.key(), "").await?;
    if matches!(slot, Slot::Frame) {
        settings::set(&st.db, keys::FRAME_ENABLED, "false").await?;
    }
    drop_unused(&st, slot, &old).await?;
    Ok(Json(load_theme(&st).await?))
}

/// `GET /branding/{file}`
pub async fn file(
    State(st): State<AppState>,
    Path(name): Path<String>,
) -> Result<Response, ApiError> {
    let safe = !name.starts_with('.')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.'));
    if !safe {
        return Err(ApiError::new(StatusCode::NOT_FOUND, "unbekanntes Bild"));
    }
    crate::api::serve_image(st.config.data_dir.join("branding").join(name)).await
}
