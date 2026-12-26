//! The camera actor: a dedicated OS thread that exclusively owns the camera
//! backend. libgphoto2 calls are blocking, so they must never run on the async
//! runtime — they run here instead, serialized one at a time.
//!
//! Live-view fan-out: the actor grabs preview frames only while at least one
//! viewer is registered (see [`PreviewGuard`]) and publishes the latest frame
//! into a `watch` channel. Every live-view client reads that same shared frame,
//! so there is exactly one camera read regardless of how many phones/kiosks are
//! watching.
//!
//! Every two seconds the actor also looks after the camera itself: one that was
//! just switched on is taken over, a lost one is replaced or awaited.

use crate::finder::{Finder, NoCamera};
use crate::{
    caution, exposure, CameraBackend, CameraError, CameraInfo, CameraState, CaptureResult,
    Exposure, Light, LightSettings, Preference, PreviewFrame,
};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, oneshot, watch};

/// Target preview pacing (~20 fps). The real camera may deliver fewer.
const PREVIEW_INTERVAL: Duration = Duration::from_millis(50);

/// Pause after a failed frame.
const RETRY_INTERVAL: Duration = Duration::from_millis(300);
/// How often to look for cameras that came or went.
const CHECK_INTERVAL: Duration = Duration::from_secs(2);
/// So long a lost camera may take to come back (battery, loose cable) before
/// the booth goes on with another one.
const REPLUG_GRACE: Duration = Duration::from_secs(8);
/// Failed frames or shots in a row until the camera is opened afresh …
const MAX_FAILURES: u32 = 10;
/// … at most this often.
const REOPEN_INTERVAL: Duration = Duration::from_secs(20);

/// Shown when the booth leaves the settings of the camera alone.
const HANDS_OFF: &str = "Die Kamera kam mit dem automatischen Einstellen nicht zurecht. Sie macht Fotos mit den Werten, die an ihr eingestellt sind. Für einen neuen Versuch unten eine Stufe antippen.";

enum Command {
    Detect(oneshot::Sender<Result<CameraInfo, CameraError>>),
    Capture(oneshot::Sender<Result<CaptureResult, CameraError>>),
    /// Use another camera from now on.
    Prefer(Preference, oneshot::Sender<Result<CameraInfo, CameraError>>),
    /// Which exposure to set from now on.
    Light(LightSettings, oneshot::Sender<()>),
    /// Time to look after the camera.
    Check,
    AddViewer,
    RemoveViewer,
    Shutdown,
}

/// Cheaply-clonable async handle to the camera actor.
#[derive(Clone)]
pub struct CameraHandle {
    cmd_tx: mpsc::Sender<Command>,
    preview_rx: watch::Receiver<PreviewFrame>,
    state_rx: watch::Receiver<CameraState>,
    info_rx: watch::Receiver<CameraInfo>,
    exposure_rx: watch::Receiver<Option<Exposure>>,
}

impl CameraHandle {
    /// Current info about the camera this actor owns (a snapshot).
    pub fn info(&self) -> CameraInfo {
        self.info_rx.borrow().clone()
    }

    /// The values of the last photo this camera took.
    pub fn last_exposure(&self) -> Option<Exposure> {
        self.exposure_rx.borrow().clone()
    }

    /// Set the exposure, now and on every camera to come. Returns once the
    /// camera has the values.
    pub async fn set_light(&self, light: LightSettings) -> Result<(), CameraError> {
        let (tx, rx) = oneshot::channel();
        self.cmd_tx
            .send(Command::Light(light, tx))
            .await
            .map_err(|_| CameraError::ActorGone)?;
        rx.await.map_err(|_| CameraError::ActorGone)
    }

    /// Trigger the shutter and return the captured JPEG. Any in-progress
    /// preview is paused for the duration and resumes afterwards.
    pub async fn capture(&self) -> Result<CaptureResult, CameraError> {
        let (tx, rx) = oneshot::channel();
        self.cmd_tx
            .send(Command::Capture(tx))
            .await
            .map_err(|_| CameraError::ActorGone)?;
        rx.await.map_err(|_| CameraError::ActorGone)?
    }

    /// Search again from scratch and return what is used now.
    pub async fn detect(&self) -> Result<CameraInfo, CameraError> {
        let (tx, rx) = oneshot::channel();
        self.cmd_tx
            .send(Command::Detect(tx))
            .await
            .map_err(|_| CameraError::ActorGone)?;
        rx.await.map_err(|_| CameraError::ActorGone)?
    }

    /// Choose the camera, live. On an error the previous choice stays.
    pub async fn prefer(&self, preference: Preference) -> Result<CameraInfo, CameraError> {
        let (tx, rx) = oneshot::channel();
        self.cmd_tx
            .send(Command::Prefer(preference, tx))
            .await
            .map_err(|_| CameraError::ActorGone)?;
        rx.await.map_err(|_| CameraError::ActorGone)?
    }

    /// Subscribe to the shared live-view frame stream.
    pub fn subscribe_preview(&self) -> watch::Receiver<PreviewFrame> {
        self.preview_rx.clone()
    }

    /// Subscribe to camera state changes (for honest UI status).
    pub fn subscribe_state(&self) -> watch::Receiver<CameraState> {
        self.state_rx.clone()
    }

    /// Register as a live-view viewer; preview grabbing runs while ≥1 guard is
    /// alive. Dropping the guard releases the viewer (best-effort).
    pub async fn preview_guard(&self) -> PreviewGuard {
        let _ = self.cmd_tx.send(Command::AddViewer).await;
        PreviewGuard {
            cmd_tx: self.cmd_tx.clone(),
        }
    }

    /// Let go of the camera and end the actor. Returns once that is done.
    pub async fn shutdown(&self) {
        let _ = self.cmd_tx.send(Command::Shutdown).await;
        // The actor drops the sender after the camera.
        let mut info = self.info_rx.clone();
        while info.changed().await.is_ok() {}
    }
}

/// RAII viewer registration. While held, the actor produces preview frames;
/// on drop it decrements the viewer count (best-effort, non-blocking).
pub struct PreviewGuard {
    cmd_tx: mpsc::Sender<Command>,
}

impl Drop for PreviewGuard {
    fn drop(&mut self) {
        let _ = self.cmd_tx.try_send(Command::RemoveViewer);
    }
}

/// Spawn the camera actor on a dedicated thread, returning an async handle.
///
/// The finder and its cameras are **constructed on the actor thread**: webcam
/// SDK handles are not `Send`.
pub(crate) fn spawn(
    light: LightSettings,
    finder: impl FnOnce() -> Finder + Send + 'static,
) -> CameraHandle {
    let (cmd_tx, cmd_rx) = mpsc::channel::<Command>(32);
    let (preview_tx, preview_rx) = watch::channel::<PreviewFrame>(None);
    let (state_tx, state_rx) = watch::channel(CameraState::Idle);
    let (info_tx, info_rx) = watch::channel(CameraInfo {
        model: "Verbinde …".to_string(),
        port: String::new(),
        backend: "none",
        problem: None,
        hint: None,
    });

    let (exposure_tx, exposure_rx) = watch::channel(None);

    std::thread::Builder::new()
        .name("camera-actor".to_string())
        .spawn(move || {
            let mut finder = finder();
            let backend = finder.open();
            let mut actor = Actor {
                finder,
                backend,
                light,
                hands_off: caution::went_wrong(),
                viewers: 0,
                failures: 0,
                lost_at: None,
                reopened: Instant::now(),
                preview_tx,
                state_tx,
                info_tx,
                exposure_tx,
            };
            actor.publish();
            actor.apply_light();
            actor.publish();
            actor.run(cmd_rx);
        })
        .expect("failed to spawn camera-actor thread");

    // Weak: the clock alone must not keep the actor alive.
    let clock = cmd_tx.downgrade();
    std::thread::Builder::new()
        .name("camera-check".to_string())
        .spawn(move || loop {
            std::thread::sleep(CHECK_INTERVAL);
            let Some(tx) = clock.upgrade() else { return };
            if let Err(mpsc::error::TrySendError::Closed(_)) = tx.try_send(Command::Check) {
                return;
            }
        })
        .expect("failed to spawn camera-check thread");

    CameraHandle {
        cmd_tx,
        preview_rx,
        state_rx,
        info_rx,
        exposure_rx,
    }
}

struct Actor {
    finder: Finder,
    // Before the senders: see `CameraHandle::shutdown`.
    backend: Box<dyn CameraBackend>,
    light: LightSettings,
    /// Changing settings upset the camera: leave them alone until the operator
    /// asks for another attempt.
    hands_off: bool,
    viewers: usize,
    /// Failed frames or shots in a row.
    failures: u32,
    /// Since when the camera in use is gone.
    lost_at: Option<Instant>,
    reopened: Instant,
    preview_tx: watch::Sender<PreviewFrame>,
    state_tx: watch::Sender<CameraState>,
    info_tx: watch::Sender<CameraInfo>,
    exposure_tx: watch::Sender<Option<Exposure>>,
}

impl Actor {
    fn run(&mut self, mut cmd_rx: mpsc::Receiver<Command>) {
        loop {
            if self.viewers == 0 {
                self.rest();
                match cmd_rx.blocking_recv() {
                    Some(cmd) => {
                        if self.process(cmd) {
                            return;
                        }
                    }
                    None => return,
                }
                continue;
            }
            // Drain any pending commands without blocking the preview loop.
            loop {
                match cmd_rx.try_recv() {
                    Ok(cmd) => {
                        if self.process(cmd) {
                            return;
                        }
                    }
                    Err(mpsc::error::TryRecvError::Empty) => break,
                    Err(mpsc::error::TryRecvError::Disconnected) => return,
                }
            }
            if self.viewers > 0 {
                self.preview();
            }
        }
    }

    /// Grab and publish one live-view frame.
    fn preview(&mut self) {
        let started = Instant::now();
        let pause = match self.backend.preview_frame() {
            Ok(jpeg) => {
                self.failures = 0;
                self.set_state(CameraState::Previewing);
                let _ = self.preview_tx.send(Some(Arc::new(jpeg)));
                // Only wait for what is left of the frame interval: the time
                // spent grabbing already counts. A webcam paces itself.
                if self.backend.paces_preview() {
                    Duration::ZERO
                } else {
                    PREVIEW_INTERVAL
                }
            }
            Err(e) => {
                self.failed(&e);
                RETRY_INTERVAL
            }
        };
        std::thread::sleep(pause.saturating_sub(started.elapsed()));
    }

    /// Handle one command. Returns `true` if the actor should shut down.
    fn process(&mut self, cmd: Command) -> bool {
        match cmd {
            Command::Detect(resp) => {
                self.finder.start_over();
                self.try_settings_again();
                self.reopen();
                let _ = resp.send(Ok(self.info_tx.borrow().clone()));
            }
            Command::Capture(resp) => {
                self.set_state(CameraState::Capturing);
                let result = self.backend.capture();
                match &result {
                    Ok(shot) => {
                        self.failures = 0;
                        let values = exposure::read(&shot.jpeg);
                        if let Some(v) = &values {
                            tracing::info!("camera: photo with {v:?}");
                        }
                        let _ = self.exposure_tx.send(values);
                        // The photo may have shown that the dial was turned.
                        self.publish();
                    }
                    Err(e) => self.failed(e),
                }
                let _ = resp.send(result);
                self.calm_down();
            }
            Command::Prefer(wanted, resp) => {
                let before = self.finder.preference();
                self.finder.start_over();
                self.finder.set_preference(wanted);
                self.reopen();
                let result = match wanted {
                    Preference::Webcam(_) if self.backend.info().backend != "webcam" => {
                        self.finder.set_preference(before);
                        self.reopen();
                        Err(CameraError::Backend(
                            "Diese Webcam lässt sich nicht öffnen".to_string(),
                        ))
                    }
                    _ => Ok(self.info_tx.borrow().clone()),
                };
                let _ = resp.send(result);
            }
            Command::Light(light, resp) => {
                self.light = light;
                self.try_settings_again();
                self.apply_light();
                self.publish();
                let _ = resp.send(());
            }
            Command::Check => self.look_after(),
            Command::AddViewer => self.viewers += 1,
            Command::RemoveViewer => self.viewers = self.viewers.saturating_sub(1),
            Command::Shutdown => return true,
        }
        false
    }

    /// The regular look at the camera (see [`CHECK_INTERVAL`]).
    fn look_after(&mut self) {
        let info = self.backend.info();
        if self.finder.is_gone(&info) {
            tracing::warn!("camera: {} is gone", info.model);
            self.lost_at = Some(Instant::now());
            self.replace(Box::new(NoCamera));
        } else if let Some(better) = self.finder.open_better(&info) {
            self.replace(better);
        } else if self.lost_at.is_some_and(|t| t.elapsed() >= REPLUG_GRACE)
            || (self.failures >= MAX_FAILURES && self.reopened.elapsed() >= REOPEN_INTERVAL)
        {
            self.reopen();
        } else if self.viewers == 0 && info.hint.is_some() {
            self.backend.recheck();
            self.calm_down();
        }
        self.publish();
    }

    /// Hand the wanted exposure to the camera. That comes after the camera was
    /// announced: whatever goes wrong here must not cost the camera.
    fn apply_light(&mut self) {
        let mut light = self.light;
        if self.hands_off {
            light.light = Light::Camera;
        }
        self.backend.set_light(light);
        self.calm_down();
    }

    /// If the camera fell silent over its settings: open it again, and this
    /// time only take photos.
    fn calm_down(&mut self) {
        if self.hands_off || !self.backend.lost_contact() {
            return;
        }
        tracing::warn!("camera: no answer while changing settings, leaving them alone from now on");
        self.hands_off = true;
        self.reopen();
    }

    fn try_settings_again(&mut self) {
        self.hands_off = false;
        caution::clear();
    }

    /// Let go of the camera, then search. In this order: the same camera cannot
    /// be opened twice.
    fn reopen(&mut self) {
        self.backend = Box::new(NoCamera);
        let found = self.finder.open();
        self.replace(found);
    }

    fn replace(&mut self, backend: Box<dyn CameraBackend>) {
        self.backend = backend;
        let _ = self.exposure_tx.send(None);
        self.failures = 0;
        self.reopened = Instant::now();
        let info = self.backend.info();
        if info.backend != "none" {
            self.lost_at = None;
            tracing::info!("camera: using {} ({})", info.model, info.backend);
        }
        self.rest();
        self.publish();
        self.apply_light();
        self.publish();
    }

    fn failed(&mut self, e: &CameraError) {
        self.failures = self.failures.saturating_add(1);
        self.set_state(match e {
            CameraError::NotConnected => CameraState::Disconnected,
            e => CameraState::Error {
                message: e.to_string(),
            },
        });
    }

    /// The state while nobody is looking. An error stays visible until the
    /// camera works again.
    fn rest(&self) {
        if self.backend.info().backend == "none" {
            self.set_state(CameraState::Disconnected);
        } else if self.failures == 0 {
            self.set_state(CameraState::Idle);
        }
    }

    fn set_state(&self, s: CameraState) {
        self.state_tx.send_if_modified(|cur| {
            let changed = *cur != s;
            if changed {
                *cur = s;
            }
            changed
        });
    }

    fn publish(&self) {
        let mut info = self.backend.info();
        info.problem = self.finder.problem(&info);
        if self.hands_off && info.backend == "gphoto2" && self.light.light != Light::Camera {
            info.hint = Some(HANDS_OFF.to_string());
        }
        self.info_tx.send_if_modified(|cur| {
            let changed = *cur != info;
            if changed {
                *cur = info;
            }
            changed
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// "Search again" must really search – it used to report the old camera.
    #[tokio::test]
    async fn searching_again_opens_the_camera_afresh() {
        let camera = spawn(LightSettings::default(), Finder::mock);
        assert_eq!(camera.detect().await.unwrap().backend, "mock");
        let shot = camera.capture().await.unwrap();
        assert_eq!((shot.width, shot.height), (1920, 1280));
        // A webcam that does not exist: an error, and the old choice stays.
        assert!(camera.prefer(Preference::Webcam(63)).await.is_err());
        assert_eq!(camera.info().backend, "mock");
    }
}
