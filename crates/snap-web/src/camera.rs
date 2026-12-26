//! Camera status and which webcam to use. How photos are taken (countdown,
//! preview mode, …) belongs to the event and lives in `options.rs`.
//! `GET /api/camera` is public; re-detect and switching require an admin.

use crate::auth::AdminAuth;
use crate::error::ApiError;
use crate::state::AppState;
use axum::extract::State;
use axum::http::StatusCode;
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};
use snap_camera::Preference;
use snap_core::settings::{self, keys};
use snap_core::Db;

/// The stored choice. Boxes from before 0.7.2 only know an index: there it is
/// the webcam to fall back to, never a reason to ignore a real camera.
pub async fn preference(db: &Db) -> Preference {
    let get = |key| settings::get_or(db, key, "");
    let webcam = get(keys::CAMERA_INDEX)
        .await
        .ok()
        .and_then(|i| i.parse().ok())
        .unwrap_or(0);
    match get(keys::CAMERA_SOURCE).await.as_deref() {
        Ok("webcam") => Preference::Webcam(webcam),
        _ => Preference::Auto { webcam },
    }
}

/// Public: live status and the list of available cameras.
pub async fn get_camera(State(st): State<AppState>) -> Result<Json<Value>, ApiError> {
    let state = st.camera.subscribe_state().borrow().clone();
    let cams = tokio::task::spawn_blocking(snap_camera::webcam::list_cameras)
        .await
        .unwrap_or_default();
    let available: Vec<Value> = cams
        .into_iter()
        .map(|(index, name)| json!({ "index": index, "name": name }))
        .collect();
    let camera_index = match preference(&st.db).await {
        Preference::Auto { .. } => None,
        Preference::Webcam(i) => Some(i),
    };
    Ok(Json(json!({
        "info": st.camera.info(),
        "state": state,
        "camera_index": camera_index,
        "available": available,
        "tethering": snap_camera::TETHERING,
    })))
}

#[derive(Deserialize)]
pub struct CameraChoice {
    /// A webcam, or nothing for "automatic".
    camera_index: Option<u32>,
}

/// Admin: use a certain webcam, or let the box choose.
pub async fn set_camera(
    _admin: AdminAuth,
    State(st): State<AppState>,
    Json(req): Json<CameraChoice>,
) -> Result<Json<Value>, ApiError> {
    let wanted = match req.camera_index {
        Some(i) => Preference::Webcam(i.min(64)),
        None => Preference::default(),
    };
    let info = st.camera.prefer(wanted).await.map_err(unavailable)?;
    // Stored only once it works.
    let (source, index) = match wanted {
        Preference::Auto { webcam } => ("auto", webcam),
        Preference::Webcam(i) => ("webcam", i),
    };
    settings::set(&st.db, keys::CAMERA_SOURCE, source).await?;
    settings::set(&st.db, keys::CAMERA_INDEX, &index.to_string()).await?;
    Ok(Json(json!({ "ok": true, "info": info })))
}

/// Admin: search again and return what is used now.
pub async fn detect_camera(
    _admin: AdminAuth,
    State(st): State<AppState>,
) -> Result<Json<Value>, ApiError> {
    let info = st.camera.detect().await.map_err(unavailable)?;
    Ok(Json(json!({ "info": info })))
}

fn unavailable(e: snap_camera::CameraError) -> ApiError {
    ApiError::new(StatusCode::SERVICE_UNAVAILABLE, e.to_string())
}
