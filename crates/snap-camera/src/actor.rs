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
    Exposure, Light, LightSettings, Preference, PreviewFrame, Silence,
};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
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
/// How often to read the battery and the switches of the camera, while somebody
/// watches the live view and while nobody does.
const LOOK_AROUND: Duration = Duration::from_secs(60);
const LOOK_AROUND_IDLE: Duration = Duration::from_secs(10);
/// So long a guest waits for a photo. The driver would wait up to 1000 seconds.
const PATIENCE: Duration = Duration::from_secs(30);
/// … and so long everybody waits for the driver. It cannot be interrupted: past
/// this only a new start of the program helps.
const STUCK: Duration = Duration::from_secs(120);
/// Silences in a row until the settings are blamed after all.
const MAX_SILENCES: u32 = 3;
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
    /// How a photo with these values turned out.
    Learn(Exposure, f64),
    /// Time to look after the camera.
    Check,
    /// Somebody wants to see the live view: no need to wait for the next check.
    Wake,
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
    viewers: Arc<AtomicUsize>,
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

    /// Tell the camera that a photo was too dark by so many stops (below zero:
    /// too bright). It counts from the next photo on.
    pub fn learn(&self, shot: &Exposure, stops: f64) {
        let _ = self.cmd_tx.try_send(Command::Learn(shot.clone(), stops));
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
        tokio::time::timeout(PATIENCE, rx)
            .await
            .map_err(|_| CameraError::TooSlow)?
            .map_err(|_| CameraError::ActorGone)?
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
        self.viewers.fetch_add(1, Ordering::Relaxed);
        let guard = PreviewGuard {
            viewers: self.viewers.clone(),
        };
        let _ = self.cmd_tx.try_send(Command::Wake);
        guard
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
/// on drop it decrements the viewer count. A counter and not a message: one that
/// gets lost would keep the live view of the camera running for good.
pub struct PreviewGuard {
    viewers: Arc<AtomicUsize>,
}

impl Drop for PreviewGuard {
    fn drop(&mut self) {
        self.viewers.fetch_sub(1, Ordering::Relaxed);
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
        battery: None,
        manual_focus: false,
        manual: false,
        auto_iso: false,
    });

    let (exposure_tx, exposure_rx) = watch::channel(None);
    let viewers = Arc::new(AtomicUsize::new(0));
    let busy_since = Arc::new(Mutex::new(None));

    let (watching, working) = (viewers.clone(), busy_since.clone());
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
                silences: 0,
                viewers: watching,
                busy_since: working,
                looked_around: None,
                failures: 0,
                lost_at: None,
                reopened: Instant::now(),
                preview_tx,
                state_tx,
                info_tx,
                exposure_tx,
            };
            actor.publish();
            actor.working(|a| a.apply_light());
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
            start_over_if_stuck(&busy_since);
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
        viewers,
    }
}

/// Only where systemd starts the program again. A note in [`caution`] tells the
/// next run if it was a setting that got stuck.
fn start_over_if_stuck(busy_since: &Mutex<Option<Instant>>) {
    let since = busy_since.lock().ok().and_then(|b| *b);
    if since.is_some_and(|t| t.elapsed() > STUCK) && std::env::var_os("INVOCATION_ID").is_some() {
        tracing::error!("camera: the driver is stuck, starting the program again");
        std::process::abort();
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
    /// How often the camera stopped answering since the last photo.
    silences: u32,
    viewers: Arc<AtomicUsize>,
    /// Since when the driver has been at work, for [`start_over_if_stuck`].
    busy_since: Arc<Mutex<Option<Instant>>>,
    looked_around: Option<Instant>,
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
    fn watched(&self) -> bool {
        self.viewers.load(Ordering::Relaxed) > 0
    }

    fn working<T>(&mut self, work: impl FnOnce(&mut Self) -> T) -> T {
        let busy = self.busy_since.clone();
        let set = |t| {
            if let Ok(mut b) = busy.lock() {
                *b = t;
            }
        };
        set(Some(Instant::now()));
        let done = work(self);
        set(None);
        done
    }

    fn run(&mut self, mut cmd_rx: mpsc::Receiver<Command>) {
        loop {
            if !self.watched() {
                self.rest();
                match cmd_rx.blocking_recv() {
                    Some(cmd) => {
                        if self.working(|a| a.process(cmd)) {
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
                        if self.working(|a| a.process(cmd)) {
                            return;
                        }
                    }
                    Err(mpsc::error::TryRecvError::Empty) => break,
                    Err(mpsc::error::TryRecvError::Disconnected) => return,
                }
            }
            if self.watched() {
                self.preview();
            }
        }
    }

    /// Grab and publish one live-view frame.
    fn preview(&mut self) {
        let started = Instant::now();
        let pause = match self.working(|a| a.backend.preview_frame()) {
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
            // The guest has given up by now: no photo of an empty booth.
            Command::Capture(resp) if resp.is_closed() => {}
            Command::Capture(resp) => {
                self.set_state(CameraState::Capturing);
                let mut result = self.backend.capture();
                match &mut result {
                    Ok(shot) => {
                        self.failures = 0;
                        self.silences = 0;
                        let values = exposure::read(&shot.jpeg);
                        if let Some(v) = &values {
                            tracing::info!("camera: photo with {v:?}");
                        }
                        shot.exposure.clone_from(&values);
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
            Command::Learn(shot, stops) => {
                self.backend.learn(&shot, stops);
                self.publish();
            }
            Command::Check => self.look_after(),
            Command::Wake => {}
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
        } else {
            let every = if self.watched() {
                LOOK_AROUND
            } else {
                LOOK_AROUND_IDLE
            };
            if self.looked_around.map_or(true, |t| t.elapsed() >= every) {
                self.looked_around = Some(Instant::now());
                self.backend.look_around();
            }
            if !self.watched() && info.hint.is_some() {
                self.backend.recheck();
            }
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

    /// If the camera fell silent, open it again. If that was because of its
    /// settings, this time only take photos.
    fn calm_down(&mut self) {
        let Some(when) = self.backend.lost_contact().filter(|_| !self.hands_off) else {
            return;
        };
        self.silences += 1;
        self.hands_off = when == Silence::Changing || self.silences >= MAX_SILENCES;
        tracing::warn!(
            "camera: no answer ({when:?}), settings {}",
            if self.hands_off {
                "stay alone from now on"
            } else {
                "come next"
            }
        );
        self.backend = Box::new(NoCamera);
        let found = self.finder.open();
        if found.info().backend == "gphoto2" {
            self.replace(found);
        } else {
            // It was only switched off. Wait for it instead of taking a webcam.
            self.hands_off = false;
            self.lost_at = Some(Instant::now());
            self.replace(Box::new(NoCamera));
        }
    }

    fn try_settings_again(&mut self) {
        self.silences = 0;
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
        self.looked_around = None;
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
