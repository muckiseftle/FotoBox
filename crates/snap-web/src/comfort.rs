//! Comfort features: language and slideshow/screensaver settings.
//! (Photo export lives in `events.rs`, per event.)

use crate::auth::AdminAuth;
use crate::error::ApiError;
use crate::state::AppState;
use axum::extract::State;
use axum::Json;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use snap_core::settings::{self, keys};

#[derive(Serialize, Deserialize)]
pub struct Comfort {
    pub language: String,
    pub slideshow_enabled: bool,
    /// Idle seconds before the slideshow starts (0 = disabled).
    pub slideshow_idle: i64,
    pub slideshow_interval: i64,
}

pub async fn get_comfort(State(st): State<AppState>) -> Result<Json<Comfort>, ApiError> {
    Ok(Json(Comfort {
        language: settings::get_or(&st.db, keys::LANGUAGE, "de").await?,
        slideshow_enabled: settings::get_or(&st.db, keys::SLIDESHOW_ENABLED, "true").await?
            == "true",
        slideshow_idle: settings::get_or(&st.db, keys::SLIDESHOW_IDLE, "120")
            .await?
            .parse()
            .unwrap_or(120),
        slideshow_interval: settings::get_or(&st.db, keys::SLIDESHOW_INTERVAL, "5")
            .await?
            .parse()
            .unwrap_or(5),
    }))
}

pub async fn set_comfort(
    _admin: AdminAuth,
    State(st): State<AppState>,
    Json(c): Json<Comfort>,
) -> Result<Json<Value>, ApiError> {
    let lang = if c.language == "en" { "en" } else { "de" };
    settings::set(&st.db, keys::LANGUAGE, lang).await?;
    settings::set(
        &st.db,
        keys::SLIDESHOW_ENABLED,
        if c.slideshow_enabled { "true" } else { "false" },
    )
    .await?;
    settings::set(
        &st.db,
        keys::SLIDESHOW_IDLE,
        &c.slideshow_idle.max(0).to_string(),
    )
    .await?;
    settings::set(
        &st.db,
        keys::SLIDESHOW_INTERVAL,
        &c.slideshow_interval.clamp(1, 60).to_string(),
    )
    .await?;
    Ok(Json(json!({ "ok": true })))
}
