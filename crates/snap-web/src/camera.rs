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
use snap_core::settings::{self, keys};

async fn selected_index(st: &AppState) -> Result<i64, ApiError> {
    Ok(settings::get_or(&st.db, keys::CAMERA_INDEX, "0")
        .await?
        .parse()
        .unwrap_or(0))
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
    Ok(Json(json!({
        "info": st.camera.info(),
        "state": state,
        "camera_index": selected_index(&st).await?,
        "available": available,
    })))
}

#[derive(Deserialize)]
pub struct CameraChoice {
    camera_index: i64,
}

/// Admin: use another webcam.
pub async fn set_camera(
    _admin: AdminAuth,
    State(st): State<AppState>,
    Json(req): Json<CameraChoice>,
) -> Result<Json<Value>, ApiError> {
    let prev = selected_index(&st).await?;
    let idx = req.camera_index.clamp(0, 64);
    settings::set(&st.db, keys::CAMERA_INDEX, &idx.to_string()).await?;
    if idx != prev {
        st.camera.use_webcam(idx as u32).await.map_err(|e| {
            ApiError::new(
                StatusCode::SERVICE_UNAVAILABLE,
                format!("Kamera-Wechsel fehlgeschlagen: {e}"),
            )
        })?;
    }
    Ok(Json(json!({ "ok": true })))
}

/// Admin: re-probe the camera and return its info.
pub async fn detect_camera(
    _admin: AdminAuth,
    State(st): State<AppState>,
) -> Result<Json<Value>, ApiError> {
    let info = st
        .camera
        .detect()
        .await
        .map_err(|e| ApiError::new(StatusCode::SERVICE_UNAVAILABLE, e.to_string()))?;
    Ok(Json(json!({ "info": info })))
}
