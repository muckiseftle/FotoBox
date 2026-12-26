//! The box itself: free disk space, restart and shutdown (Admin → System).

use crate::auth::AdminAuth;
use crate::error::ApiError;
use crate::state::AppState;
use axum::extract::State;
use axum::http::StatusCode;
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::Path;
use std::time::Duration;
use tokio::process::Command;

/// Below this the dashboard and the kiosk admin warn (about 500 photos).
const LOW_SPACE: u64 = 2 * 1024 * 1024 * 1024;

/// Restart/shutdown only where the machine is a dedicated photo booth.
fn can_power() -> bool {
    cfg!(target_os = "linux")
        && std::env::var_os("SNAP_UPDATE_REQUEST").is_some_and(|v| !v.is_empty())
}

/// Parse `df -Pk`: (total, available) in bytes.
fn parse_df(text: &str) -> Option<(u64, u64)> {
    let mut cols = text.lines().nth(1)?.split_whitespace().rev();
    // … 1024-blocks Used Available Capacity Mounted-on (counted from the end,
    // the device name may contain spaces).
    let _mount = cols.next()?;
    let _capacity = cols.next()?;
    let avail: u64 = cols.next()?.parse().ok()?;
    let _used = cols.next()?;
    let total: u64 = cols.next()?.parse().ok()?;
    Some((total * 1024, avail * 1024))
}

/// Total and free bytes of the disk that holds the photos (Unix only).
async fn disk(dir: &Path) -> Option<(u64, u64)> {
    if cfg!(windows) {
        return None;
    }
    let out = tokio::time::timeout(
        Duration::from_secs(3),
        Command::new("df").arg("-Pk").arg(dir).output(),
    )
    .await
    .ok()?
    .ok()?;
    parse_df(&String::from_utf8_lossy(&out.stdout))
}

pub async fn get_system(_admin: AdminAuth, State(st): State<AppState>) -> Json<Value> {
    let disk = disk(&st.config.photos_dir).await;
    Json(json!({
        "version": snap_core::VERSION,
        "disk_total": disk.map(|d| d.0),
        "disk_free": disk.map(|d| d.1),
        "disk_low": disk.is_some_and(|d| d.1 < LOW_SPACE),
        "can_power": can_power(),
    }))
}

#[derive(Deserialize)]
pub struct PowerReq {
    /// `reboot` or `poweroff`
    action: String,
}

pub async fn power(_admin: AdminAuth, Json(req): Json<PowerReq>) -> Result<Json<Value>, ApiError> {
    if !can_power() {
        return Err(ApiError::new(
            StatusCode::NOT_IMPLEMENTED,
            "Neu starten und Ausschalten gibt es nur auf dem SnapStation-OS.",
        ));
    }
    let action = match req.action.as_str() {
        a @ ("reboot" | "poweroff") => a,
        _ => return Err(ApiError::bad_request("unbekannte Aktion")),
    };
    tracing::info!("system: {action} requested from the admin");
    let out = Command::new("systemctl")
        .args(["--no-ask-password", action])
        .output()
        .await
        .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    if !out.status.success() {
        let msg = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(ApiError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Das hat nicht geklappt: {msg}"),
        ));
    }
    Ok(Json(json!({ "ok": true })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn df_output() {
        let out = "Filesystem 1024-blocks Used Available Capacity Mounted on\n\
                   /dev/my disk 1000 400 600 40% /var\n";
        assert_eq!(parse_df(out), Some((1_024_000, 614_400)));
        assert_eq!(parse_df("nothing"), None);
    }
}
