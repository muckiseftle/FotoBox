//! Simple settings (switches, numbers, choices) behind one endpoint.
//!
//! `GET /api/options` returns all values with their defaults filled in,
//! `PUT /api/options` changes any subset. The table below is the single place
//! that knows defaults and limits, so every page – and the "Zeiten" overview –
//! reads and writes the same values. Whether a value belongs to the active
//! event or to the box is decided in `snap_core::settings`.

use crate::auth::{is_authed, AdminAuth};
use crate::error::ApiError;
use crate::state::AppState;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::Json;
use serde_json::{json, Map, Value};
use snap_core::settings::{self, keys};

enum Kind {
    Bool(bool),
    /// default, minimum, maximum
    Int(i64, i64, i64),
    /// The first entry is the default.
    Choice(&'static [&'static str]),
    /// Maximum length; default empty.
    Text(usize),
}
use Kind::{Bool, Choice, Int, Text};

/// Only visible for a logged-in admin.
const PRIVATE: &[&str] = &[keys::PRINTER, keys::PRINT_MEDIA];

const OPTIONS: &[(&str, Kind)] = &[
    // Taking photos
    (keys::COUNTDOWN_SECONDS, Int(3, 0, 10)),
    (keys::COUNTDOWN_SOUND, Bool(true)),
    (keys::SHUTTER_SOUND, Bool(true)),
    (keys::SCREEN_FLASH, Bool(true)),
    (keys::TIMER_CHOICE, Bool(false)),
    (keys::FILTER_CHOICE, Bool(false)),
    (
        keys::PHOTO_FILTER,
        Choice(&["none", "bw", "sepia", "warm", "cool"]),
    ),
    (keys::FRAME_ENABLED, Bool(false)),
    (keys::START_TEXT, Text(60)),
    (keys::MIRROR_PREVIEW, Bool(false)),
    (keys::PREVIEW_MODE, Choice(&["live", "on_demand", "off"])),
    // Collage
    (keys::COLLAGE_ENABLED, Bool(false)),
    (
        keys::COLLAGE_LAYOUT,
        Choice(&["grid2x2", "strip1x3", "strip1x4", "duo1x2", "grid2x3"]),
    ),
    (keys::COLLAGE_COUNTDOWN, Int(3, 1, 10)),
    (keys::COLLAGE_REVIEW, Int(2, 0, 10)),
    (keys::COLLAGE_PAPER, Choice(&["white", "black", "brand"])),
    // Guest screen
    (keys::LANGUAGE, Choice(&["de", "en"])),
    (keys::KIOSK_SHOW_GALLERY, Bool(true)),
    (keys::KIOSK_SHOW_PRINT, Bool(true)),
    (keys::KIOSK_SHOW_QR, Bool(true)),
    (keys::QR_LOGO, Bool(false)),
    (keys::ALLOW_DELETE_GALLERY, Bool(false)),
    (keys::ALLOW_DELETE_AFTER_CAPTURE, Bool(false)),
    (keys::KIOSK_RESULT_SECONDS, Int(30, 0, 120)),
    (keys::GALLERY_IDLE_SECONDS, Int(60, 0, 600)),
    (keys::AIRDROP_SECONDS, Int(90, 20, 300)),
    // Slideshow
    (keys::SLIDESHOW_ENABLED, Bool(true)),
    (keys::SLIDESHOW_IDLE, Int(120, 10, 1800)),
    (keys::SLIDESHOW_INTERVAL, Int(5, 2, 60)),
    (keys::SLIDESHOW_RANDOM, Bool(false)),
    (keys::SLIDESHOW_TITLE, Bool(true)),
    // Printing and mail
    (keys::AUTO_PRINT, Bool(false)),
    (keys::PRINT_COPIES, Int(1, 1, 10)),
    (keys::PRINT_LIMIT, Int(0, 0, 50)),
    (keys::PRINT_MAX_COPIES, Int(1, 1, 5)),
    (keys::EMAIL_ENABLED, Bool(false)),
    // The box itself
    (keys::PRINTER, Text(200)),
    (keys::PRINT_MEDIA, Text(100)),
    // Paper does not glow: the same picture looks darker than on a screen.
    (keys::PRINT_BRIGHTNESS, Int(4, -3, 9)),
    (keys::PRINT_WARMTH, Int(2, 0, 4)),
    (
        keys::CAMERA_LIGHT,
        Choice(&["auto", "camera", "quiet", "motion"]),
    ),
    (keys::CAMERA_BRIGHTNESS, Int(0, -3, 6)),
    (keys::CAMERA_APERTURE, Choice(&["28", "open", "40"])),
    (keys::BRIGHT_FACES, Bool(true)),
    (keys::KEYBOARD_MODE, Choice(&["auto", "on", "off"])),
    (keys::UI_SCALE, Choice(&["normal", "large", "xlarge"])),
    (keys::POINTER_HIDE_SECONDS, Int(3, 0, 60)),
    (keys::ADMIN_LOCK_MINUTES, Int(10, 0, 120)),
];

fn kind_of(key: &str) -> Option<&'static Kind> {
    OPTIONS
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, kind)| kind)
}

/// The stored text as a valid value of its kind (default if missing/invalid).
fn decode(kind: &Kind, raw: Option<&str>) -> Value {
    match kind {
        Bool(default) => json!(raw.map_or(*default, |r| r == "true")),
        Int(default, min, max) => {
            json!(raw
                .and_then(|r| r.parse::<i64>().ok())
                .unwrap_or(*default)
                .clamp(*min, *max))
        }
        Choice(all) => json!(raw
            .and_then(|r| all.iter().find(|c| **c == r))
            .unwrap_or(&all[0])),
        Text(_) => json!(raw.unwrap_or("")),
    }
}

/// Check a value from the client and turn it into its stored text.
fn encode(key: &str, kind: &Kind, value: &Value) -> Result<String, ApiError> {
    let bad = || ApiError::bad_request(format!("Ungültiger Wert für „{key}“."));
    Ok(match kind {
        Bool(_) => value.as_bool().ok_or_else(bad)?.to_string(),
        Int(_, min, max) => value
            .as_i64()
            .ok_or_else(bad)?
            .clamp(*min, *max)
            .to_string(),
        Choice(all) => {
            let v = value.as_str().ok_or_else(bad)?;
            all.iter().find(|c| **c == v).ok_or_else(bad)?.to_string()
        }
        Text(max) => {
            let v = value.as_str().ok_or_else(bad)?.trim();
            if v.chars().count() > *max || v.chars().any(char::is_control) {
                return Err(bad());
            }
            v.to_string()
        }
    })
}

async fn read(st: &AppState, key: &str) -> Result<Value, ApiError> {
    let kind = kind_of(key).unwrap_or(&Text(0));
    Ok(decode(kind, settings::get(&st.db, key).await?.as_deref()))
}

/// A switch from the table above.
pub(crate) async fn flag(st: &AppState, key: &str) -> Result<bool, ApiError> {
    Ok(read(st, key).await?.as_bool().unwrap_or(false))
}

pub(crate) async fn int(st: &AppState, key: &str) -> Result<i64, ApiError> {
    Ok(read(st, key).await?.as_i64().unwrap_or(0))
}

pub(crate) async fn text(st: &AppState, key: &str) -> Result<String, ApiError> {
    Ok(read(st, key).await?.as_str().unwrap_or("").to_string())
}

async fn all(st: &AppState, admin: bool) -> Result<Map<String, Value>, ApiError> {
    let mut out = Map::new();
    for (key, _) in OPTIONS {
        if admin || !PRIVATE.contains(key) {
            out.insert((*key).to_string(), read(st, key).await?);
        }
    }
    // Not a setting: whether offering e-mail makes sense right now.
    out.insert(
        "email_ready".into(),
        json!(crate::share::email_configured(st).await?),
    );
    Ok(out)
}

/// Public: the kiosk and the phones need these.
pub async fn get_options(
    State(st): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let admin = is_authed(&st, &headers);
    Ok(Json(Value::Object(all(&st, admin).await?)))
}

/// Admin: change any subset; answers with all current values.
pub async fn put_options(
    _admin: AdminAuth,
    State(st): State<AppState>,
    Json(patch): Json<Map<String, Value>>,
) -> Result<Json<Value>, ApiError> {
    // Check everything first so a bad value changes nothing.
    let mut changes = Vec::with_capacity(patch.len());
    for (key, value) in &patch {
        let kind = kind_of(key)
            .ok_or_else(|| ApiError::bad_request(format!("Unbekannte Einstellung „{key}“.")))?;
        changes.push((key, encode(key, kind, value)?));
    }
    for (key, value) in changes {
        settings::set(&st.db, key, &value).await?;
    }
    let camera = [
        keys::CAMERA_LIGHT,
        keys::CAMERA_BRIGHTNESS,
        keys::CAMERA_APERTURE,
    ];
    if camera.iter().any(|key| patch.contains_key(*key)) {
        st.camera
            .set_light(crate::camera::light(&st.db).await)
            .await?;
    }
    Ok(Json(Value::Object(all(&st, true).await?)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stored_values_are_cleaned_up() {
        let k = kind_of(keys::COUNTDOWN_SECONDS).unwrap();
        assert_eq!(decode(k, None), json!(3));
        assert_eq!(decode(k, Some("99")), json!(10));
        assert_eq!(decode(k, Some("x")), json!(3));
        let k = kind_of(keys::PREVIEW_MODE).unwrap();
        assert_eq!(decode(k, Some("weird")), json!("live"));
        assert_eq!(decode(k, Some("off")), json!("off"));
    }

    #[test]
    fn client_values_are_checked() {
        let k = kind_of(keys::KEYBOARD_MODE).unwrap();
        assert!(encode("k", k, &json!("maybe")).is_err());
        assert!(encode("k", k, &json!("off")).is_ok());
        let k = kind_of(keys::START_TEXT).unwrap();
        assert!(encode("k", k, &json!("a\nb")).is_err());
        let k = kind_of(keys::AIRDROP_SECONDS).unwrap();
        assert_eq!(encode("k", k, &json!(5)).ok().as_deref(), Some("20"));
        assert!(encode("k", k, &json!("5")).is_err());
    }
}
