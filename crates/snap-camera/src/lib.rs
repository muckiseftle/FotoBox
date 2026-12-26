//! Camera abstraction for SnapStation.
//!
//! A single [`actor`] task owns the camera exclusively and serves commands over
//! a channel. Because only that one thread ever touches the camera, the
//! transition between live-view and capture is atomic — no "device busy" races.
//!
//! Backends implement [`CameraBackend`]. [`MockCamera`] runs on every platform
//! (so the whole web/UI stack is developable on Windows/macOS), while the real
//! gphoto2 DSLR backend is compiled only on Linux. [`finder`] decides which one
//! is used and notices cameras that come and go.

pub mod actor;
mod caution;
pub mod exposure;
mod finder;
pub mod mjpeg;
pub mod mock;
pub mod webcam;

#[cfg(target_os = "linux")]
pub mod gphoto;

use serde::Serialize;
use std::sync::Arc;

use actor::spawn;
pub use actor::{CameraHandle, PreviewGuard};
pub use exposure::{Exposure, Light, LightSettings};
pub use mock::MockCamera;
pub use webcam::WebcamCamera;

/// Which camera to use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preference {
    /// A camera on USB first (Linux), otherwise this webcam.
    Auto { webcam: u32 },
    /// Always this webcam.
    Webcam(u32),
}

impl Default for Preference {
    fn default() -> Self {
        Self::Auto { webcam: 0 }
    }
}

/// Whether cameras can be driven over USB on this system.
pub const TETHERING: bool = cfg!(target_os = "linux");

/// Find and spawn the best camera. The actor keeps looking afterwards: a camera
/// may be switched on, unplugged or swapped at any time.
///
/// Order: DSLR via gphoto2 (Linux) → webcam (all platforms) → test picture.
/// Force one with `SNAP_CAMERA=mock|webcam|gphoto`. `data_dir` is for the safety
/// net in [`caution`].
pub fn spawn_auto(
    preference: Preference,
    light: LightSettings,
    data_dir: &std::path::Path,
) -> CameraHandle {
    caution::keep_note_in(data_dir);
    spawn(light, move || finder::Finder::new(preference))
}

/// Only the test picture, whatever is connected (for tests).
pub fn spawn_mock() -> CameraHandle {
    spawn(LightSettings::default(), finder::Finder::mock)
}

/// Static description of a connected camera.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct CameraInfo {
    pub model: String,
    pub port: String,
    /// `"gphoto2"`, `"webcam"`, `"mock"` or `"none"`.
    pub backend: &'static str,
    /// Why a connected camera is not in use, in plain words.
    pub problem: Option<String>,
    /// What the operator should change on the camera for better pictures.
    pub hint: Option<String>,
    /// Charge of the camera's battery in percent, if it tells.
    pub battery: Option<u8>,
    /// The autofocus is switched off, on the body or the lens.
    pub manual_focus: bool,
    /// The mode dial stands on M: the operator's own values count, nothing is
    /// changed on the camera or in the photo.
    pub manual: bool,
    /// On M, but with automatic ISO.
    pub auto_iso: bool,
}

/// Coarse camera lifecycle state, broadcast to the UI for honest status.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(tag = "state", rename_all = "lowercase")]
pub enum CameraState {
    Disconnected,
    Idle,
    Previewing,
    Capturing,
    Error { message: String },
}

/// A full-resolution capture: JPEG bytes plus decoded dimensions.
#[derive(Debug, Clone)]
pub struct CaptureResult {
    pub jpeg: Vec<u8>,
    pub width: u32,
    pub height: u32,
    /// What the camera wrote into the file.
    pub exposure: Option<Exposure>,
}

/// When a camera stopped answering.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Silence {
    /// While it was asked something: switched off, a loose cable.
    Asking,
    /// Right after a setting was changed: maybe because of that.
    Changing,
}

/// The latest preview frame (JPEG), shared cheaply across all live-view clients.
pub type PreviewFrame = Option<Arc<Vec<u8>>>;

#[derive(Debug, thiserror::Error)]
pub enum CameraError {
    #[error("Keine Kamera angeschlossen")]
    NotConnected,
    #[error("Der Kamera-Dienst läuft nicht mehr. Bitte die Box neu starten.")]
    ActorGone,
    #[error("Die Kamera braucht zu lange. Bitte noch einmal versuchen.")]
    TooSlow,
    #[error("Die Kamera ist noch beschäftigt. Bitte noch einmal versuchen.")]
    Busy,
    #[error("Die Kamera konnte nicht scharfstellen")]
    NoFocus,
    #[error("{0}")]
    Backend(String),
}

/// A camera backend. Methods are synchronous and blocking — they run on the
/// dedicated actor thread, never on the async runtime. The backend is built on
/// that thread and never crosses threads, so it need not be `Send`.
pub trait CameraBackend {
    /// Static info about the connected camera.
    fn info(&self) -> CameraInfo;

    /// Trigger the shutter and return the captured full-resolution JPEG.
    fn capture(&mut self) -> Result<CaptureResult, CameraError>;

    /// Grab a single live-view preview frame as JPEG bytes.
    fn preview_frame(&mut self) -> Result<Vec<u8>, CameraError>;

    /// Set shutter speed and ISO for this kind of light.
    fn set_light(&mut self, _light: LightSettings) {}

    /// A finished photo was too dark (below zero: too bright) by so many stops:
    /// do better next time.
    fn learn(&mut self, _shot: &Exposure, _stops: f64) {}

    /// Set everything again if the operator turned the mode dial.
    fn recheck(&mut self) {}

    /// The camera stopped answering and has to be opened afresh.
    fn lost_contact(&self) -> Option<Silence> {
        None
    }

    /// Read what may change by itself: battery, focus switch, release mode.
    fn look_around(&mut self) {}

    /// Whether [`preview_frame`](Self::preview_frame) already waits for the
    /// camera's own frame clock (a streaming webcam). The actor then reads
    /// frames back to back instead of adding its own pause.
    fn paces_preview(&self) -> bool {
        false
    }
}
