//! Real DSLR / mirrorless backend via libgphoto2 (Linux only).
//!
//! All calls here are blocking (`Task::wait()`); they run on the dedicated
//! camera-actor thread, never on the async runtime.
//!
//! Tested against libgphoto2's virtual Nikon D750 (`--enable-vusb`), see
//! `docs/kamera-drucker.md`.

use crate::caution;
use crate::exposure::{
    self, best_aperture, nearest_bias, nearest_time, next_time, same_time, Dial, Exposure, Light,
    LightSettings, SHORTEST,
};
use crate::{CameraBackend, CameraError, CameraInfo, CaptureResult, Silence};
use gphoto2::error::ErrorKind;
use gphoto2::libgphoto2_sys;
use gphoto2::list::CameraDescriptor;
use gphoto2::widget::{RadioWidget, ToggleWidget, Widget};
use std::cell::Cell;
use std::ffi::{c_char, c_void, CStr};
use std::io::Cursor;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;

pub struct GPhotoCamera {
    context: gphoto2::Context,
    camera: gphoto2::Camera,
    model: String,
    port: String,
    nikon: bool,
    /// The mirror is up for the live view.
    live: bool,
    light: LightSettings,
    /// The shutter speed to set; [`Light::Auto`] adapts it to the light.
    seconds: f64,
    /// The shutter speed the next photo should have.
    expected: Option<f64>,
    dial: Dial,
    /// What the operator has to change on the camera.
    hint: Option<String>,
    /// What the last photo showed, on top of that.
    shot_hint: Option<String>,
    /// Photos in a row with another shutter speed than asked for.
    misses: u32,
    /// The booth chose M itself, whatever the dial says.
    chose_mode: bool,
    /// Control over the mode dial was asked for once already.
    asked_control: bool,
    battery: Option<u8>,
    manual_focus: bool,
    /// The release mode dial stands on something that waits.
    release_hint: Option<String>,
    /// How many stops brighter than the camera thinks the guests need it.
    /// Learned from finished photos; the operator's wish comes on top.
    learned: f64,
    /// The last photo that was too dark.
    dark: Option<Exposure>,
    /// Another shutter speed is due before the next photo.
    outdated: bool,
    /// The camera goes no further than this ISO value.
    ceiling: Option<u32>,
    /// It stopped answering while settings were read or written.
    lost: Cell<Option<Silence>>,
}

/// What became of a setting.
#[derive(Debug, PartialEq, Eq)]
enum Setting {
    /// It has the wanted value.
    Done,
    /// The camera has it, but refuses the value.
    Refused,
    /// The camera does not have it.
    Missing,
}

/// What was last logged: a live view that cannot start fails several times a
/// second.
static LAST_LOGGED: Mutex<String> = Mutex::new(String::new());

/// The driver's last own words ("Liveview cannot start: Battery exhausted").
/// The return code alone is mostly just "Unspecified error".
static LAST_WORDS: Mutex<Option<String>> = Mutex::new(None);

/// The driver reported that the camera did not answer. When changing a setting
/// this gets lost: it looks for another setting of that name, finds none and
/// returns "Bad parameters".
static SILENT: AtomicBool = AtomicBool::new(false);

/// No device, timeout, answer missing or cut off, I/O error (ptp2/ptp.h).
fn tells_of_silence(words: &str) -> bool {
    ["0x02f9", "0x02fa", "0x02fd", "0x02fe", "0x02ff"]
        .iter()
        .any(|code| words.contains(code))
}

unsafe extern "C" fn remember(
    _: *mut libgphoto2_sys::GPContext,
    text: *const c_char,
    _: *mut c_void,
) {
    if text.is_null() {
        return;
    }
    // SAFETY: libgphoto2 passes a NUL-terminated string that lives for the call.
    let text = unsafe { CStr::from_ptr(text) }.to_string_lossy();
    if tells_of_silence(&text) {
        SILENT.store(true, Ordering::Relaxed);
    }
    if let Ok(mut logged) = LAST_LOGGED.lock() {
        if *logged != text {
            tracing::warn!("camera driver: {text}");
            *logged = text.to_string();
        }
    }
    if let Ok(mut last) = LAST_WORDS.lock() {
        *last = Some(text.into_owned());
    }
}

fn new_context() -> Result<gphoto2::Context, CameraError> {
    let mut context = gphoto2::Context::new().map_err(explain)?;
    let raw: &mut libgphoto2_sys::GPContext = context.as_mut();
    // SAFETY: `raw` is the live context just created; `remember` is a plain
    // function without data, so it stays valid as long as the context does.
    unsafe {
        libgphoto2_sys::gp_context_set_error_func(raw, Some(remember), std::ptr::null_mut());
    }
    Ok(context)
}

impl GPhotoCamera {
    /// Open the first camera that can take pictures; with `port`, only that one.
    pub fn detect(port: Option<&str>) -> Result<Self, CameraError> {
        let context = new_context()?;
        let found: Vec<CameraDescriptor> = context
            .list_cameras()
            .wait()
            .map_err(explain)?
            .filter(|c| c.port.starts_with("usb:"))
            .filter(|c| port.map_or(true, |p| c.port == p))
            .collect();

        let mut failed = CameraError::NotConnected;
        for desc in found {
            match Self::open(&context, &desc) {
                Ok(cam) => return Ok(cam),
                Err(e) => {
                    tracing::warn!("camera: {} ({}): {e}", desc.model, desc.port);
                    failed = e;
                }
            }
        }
        Err(failed)
    }

    fn open(context: &gphoto2::Context, desc: &CameraDescriptor) -> Result<Self, CameraError> {
        let camera = context.get_camera(desc).wait().map_err(explain)?;
        // Phones and players speak the same protocol but have no shutter.
        if !camera.abilities().camera_operations().capture_image() {
            return Err(CameraError::NotConnected);
        }
        // Until here nothing was sent: this is the first real contact.
        camera.about().map_err(explain)?;

        let model = friendly_model(&desc.model);
        let cam = Self {
            context: context.clone(),
            camera,
            nikon: model.starts_with("Nikon"),
            model,
            port: desc.port.clone(),
            live: false,
            light: LightSettings::default(),
            seconds: 0.0,
            expected: None,
            dial: Dial::Unknown,
            hint: None,
            shot_hint: None,
            misses: 0,
            chose_mode: false,
            asked_control: false,
            battery: None,
            manual_focus: false,
            release_hint: None,
            learned: 0.0,
            dark: None,
            outdated: false,
            ceiling: None,
            lost: Cell::new(None),
        };
        cam.prepare();
        Ok(cam)
    }

    /// Settings the photo booth depends on. A camera without them is fine.
    fn prepare(&self) {
        for key in ["imagequality", "imageformat"] {
            let Some((w, current)) = self.setting(key) else {
                continue;
            };
            let choices: Vec<String> = w.choices_iter().collect();
            if let Some(jpeg) = jpeg_choice(&current, &choices) {
                tracing::info!("camera: {key} {current} -> {jpeg}");
                let set = w
                    .set_choice(jpeg)
                    .and_then(|()| self.camera.set_config(&w).wait());
                if let Err(e) = set {
                    tracing::warn!("camera: {key} not changed: {e}");
                }
            }
        }
        self.autofocus(true);
    }

    /// libgphoto2 leaves the autofocus of a Nikon off unless told otherwise.
    fn autofocus(&self, on: bool) {
        if !self.nikon {
            return;
        }
        let done = self
            .camera
            .config_key::<RadioWidget>("autofocus")
            .wait()
            .and_then(|w| {
                w.set_choice(if on { "On" } else { "Off" })?;
                self.camera.set_config(&w).wait()
            });
        if let Err(e) = done {
            tracing::debug!("camera: autofocus {on}: {e}");
        }
    }

    /// A setting with a list of values, and its current one. `None` if the
    /// camera does not have it, or no longer answers.
    fn setting(&self, key: &str) -> Option<(RadioWidget, String)> {
        if self.lost.get().is_some() {
            return None;
        }
        SILENT.store(false, Ordering::Relaxed);
        // As `Widget`: asking for a `RadioWidget` right away prints the value
        // when it turns out to be something else, see `text_of`.
        match self.camera.config_key::<Widget>(key).wait() {
            Ok(Widget::Radio(w)) => {
                let now = unsafe { text_of(&w) };
                Some((w, now))
            }
            Ok(_) => None,
            Err(e) => {
                self.note_silence(&e, Silence::Asking);
                None
            }
        }
    }

    /// Every further question would take its 20 seconds to fail.
    fn note_silence(&self, e: &gphoto2::Error, when: Silence) {
        if is_silence(&e.kind()) || SILENT.load(Ordering::Relaxed) {
            self.lost.set(Some(when));
        }
    }

    /// Set a choice. `pick` gets the current value and everything on offer and
    /// answers with the wanted one, or `None` to leave it.
    fn choose(&self, key: &str, pick: impl Fn(&str, &[String]) -> Option<String>) -> Setting {
        let Some((w, current)) = self.setting(key) else {
            return Setting::Missing;
        };
        let choices: Vec<String> = w.choices_iter().collect();
        let Some(wanted) = pick(&current, &choices) else {
            return Setting::Missing;
        };
        if wanted == current {
            return Setting::Done;
        }
        if w.readonly() {
            return Setting::Refused;
        }
        let set = w
            .set_choice(&wanted)
            .and_then(|()| self.camera.set_config(&w).wait());
        match set {
            Ok(()) => {
                tracing::info!("camera: {key} {current} -> {wanted}");
                Setting::Done
            }
            Err(e) => {
                tracing::info!("camera: {key} stays at {current}: {e}");
                self.note_silence(&e, Silence::Changing);
                Setting::Refused
            }
        }
    }

    fn read_dial(&self) -> Dial {
        ["expprogram", "autoexposuremodedial", "autoexposuremode"]
            .into_iter()
            .find_map(|key| self.setting(key))
            .map_or(Dial::Unknown, |(_, now)| Dial::parse(&now))
    }

    /// Give the camera the values for `self.light`, as far as the mode dial
    /// allows. The metering stays with the camera: it chooses the ISO value.
    fn tune(&mut self) {
        caution::watched(|| self.set_everything());
    }

    fn set_everything(&mut self) {
        self.hint = None;
        self.expected = None;
        if self.light.light == Light::Camera {
            return;
        }
        let seconds = self.seconds;
        self.dial = self.read_dial();
        self.choose_mode();
        self.hint = dial_hint(self.dial);
        if self.dial == Dial::Automatic {
            return;
        }

        self.put_in_order();

        if matches!(self.dial, Dial::Shutter | Dial::Manual | Dial::Unknown) {
            let time =
                |_: &str, all: &[String]| nearest_time(all, seconds).map(|(c, _)| c.to_string());
            self.choose("shutterspeed", time);
            // Nikons have the shutter speed twice. The second one is only
            // needed when photos showed that the first is ignored.
            if self.misses > 0 {
                self.choose("shutterspeed2", time);
            }
            // Even if refused: the photo is what counts, and it is checked.
            self.expected = Some(seconds);
        }
        // With S and P the camera opens the aperture itself, before it touches
        // the ISO value.
        if matches!(self.dial, Dial::Aperture | Dial::Manual) {
            let least = f64::from(self.light.aperture) / 10.0;
            for key in ["f-number", "aperture"] {
                let set = self.choose(key, |_, all| best_aperture(all, least).map(String::from));
                if set != Setting::Missing {
                    break;
                }
            }
        }

        self.set_bias();

        // Nikon: one of two switches, depending on the model. Canon: an ISO
        // value called "Auto".
        let switch = |key| self.choose(key, |_, _| Some("On".into()));
        let automatic = [switch("isoauto"), switch("autoiso")].contains(&Setting::Done)
            || self.choose("iso", |_, all| all.iter().find(|c| *c == "Auto").cloned())
                == Setting::Done;
        if !automatic && self.hint.is_none() && self.lost.get().is_none() {
            self.hint = Some(
                "Die ISO-Automatik lässt sich nicht per USB einschalten. Bitte im Menü der Kamera einschalten (Nikon: Fotoaufnahme → ISO-Empfindlichkeits-Einst. → ISO-Automatik)."
                    .into(),
            );
        }

        let strong = self.light.light == Light::Quiet;
        self.choose("highisonr", |now, all| {
            let wanted = noise_reduction(now, strong);
            all.iter().find(|c| *c == wanted).cloned()
        });
    }

    /// The exposure compensation to set, in stops.
    fn bias(&self) -> f64 {
        let thirds = f64::from(self.light.brightness) + self.learned * 3.0;
        thirds.round() / 3.0
    }

    fn set_bias(&self) {
        let stops = self.bias();
        self.choose("exposurecompensation", |_, all| {
            nearest_bias(all, stops).map(String::from)
        });
    }

    /// Take M, wherever the mode dial stands: with S the camera moves the aperture
    /// from photo to photo. If it refuses, S is good enough. A Nikon allows the
    /// change during the live view and while the computer has control (measured on
    /// a D7500: github.com/deniswsrosa/nikon-remote, docs/d7500-ptp-notes.md).
    fn choose_mode(&mut self) {
        if matches!(self.dial, Dial::Manual | Dial::Unknown) {
            return;
        }
        let locked = |cam: &Self| {
            cam.setting("expprogram")
                .map_or(true, |(w, _)| w.readonly())
        };
        if locked(self) {
            // S works, too: not worth taking the camera out of the hands of people.
            let good_enough = self.dial == Dial::Shutter;
            if good_enough || !self.nikon || self.asked_control || !self.take_control(true) {
                return;
            }
            self.asked_control = true;
            // The driver remembers for two seconds what may be changed.
            std::thread::sleep(Duration::from_secs(3));
        }
        let m = |_: &str, all: &[String]| all.iter().find(|c| *c == "M").cloned();
        if self.choose("expprogram", m) == Setting::Done {
            self.dial = self.read_dial();
            self.chose_mode = self.dial == Dial::Manual;
        }
    }

    /// Whether the computer decides about the mode, or the dial.
    fn take_control(&self, on: bool) -> bool {
        let Ok(Widget::Text(w)) = self.camera.config_key::<Widget>("controlmode").wait() else {
            return false;
        };
        w.set_value(if on { "1" } else { "0" })
            .and_then(|()| self.camera.set_config(&w).wait())
            .is_ok()
    }

    /// Settings left over from other work that spoil photos in a booth.
    fn put_in_order(&self) {
        // One photo too dark, one too bright; several blended into one; up to
        // three seconds between "smile" and the photo.
        for key in ["bracketing", "hdrmode", "exposuredelaymode"] {
            self.choose(key, |_, _| Some("Off".into()));
        }
        // Everything else takes the colours for sRGB: Adobe RGB looks pale.
        self.choose("colorspace", |_, _| Some("sRGB".into()));
        // Measuring a single spot: with luck it is a face, often a white shirt.
        self.choose("exposuremetermode", |now, all| {
            let matrix = all.iter().find(|c| *c == "Multi Spot");
            (now == "Center Spot").then(|| matrix.cloned()).flatten()
        });
        // One fixed point in the middle hits the wall between two people. When
        // the camera chooses, it looks for faces and for what is in front.
        if self.nikon {
            self.choose("focusmetermode", |_, all| {
                let auto = ["Auto-area AF", "Closest Subject"];
                all.iter().find(|c| auto.contains(&c.as_str())).cloned()
            });
        }
    }

    /// Compare a finished photo with what was asked for.
    fn check_shot(&mut self, jpeg: &[u8]) {
        self.shot_hint = None;
        // Nothing was set.
        if self.light.light == Light::Camera || self.hint.is_some() && self.expected.is_none() {
            return;
        }
        let Some(shot) = exposure::read(jpeg) else {
            return;
        };
        if let Some(complaint) = not_taken(&shot, self.expected, self.bias()) {
            self.misses += 1;
            // Maybe someone touched the camera: set everything again. Only a
            // second time is it worth bothering the operator.
            self.tune();
            self.shot_hint = (self.misses >= 2).then_some(complaint);
            return;
        }
        self.misses = 0;
        if self.light.light == Light::Auto && self.expected.is_some() {
            let next = next_time(&shot, self.seconds, self.ceiling);
            if !same_time(next, self.seconds) {
                self.seconds = next;
                self.tune();
            }
        }
        self.shot_hint = self.ceiling.map(ceiling_hint);
        let shortest = self.light.light != Light::Auto || self.seconds <= SHORTEST;
        if self.dial == Dial::Manual && shortest && shot.iso.is_some_and(|i| i <= 100) {
            self.shot_hint = Some("Hier ist es sehr hell, die Fotos können überbelichtet sein. Bitte weniger Licht auf die Gäste richten.".into());
        }
    }

    /// Mirror down: a Nikon only focuses for a shot outside the live view.
    fn end_live_view(&mut self) {
        if !(self.nikon && self.live) {
            return;
        }
        self.live = false;
        let done = self
            .camera
            .config_key::<ToggleWidget>("viewfinder")
            .wait()
            .and_then(|w| {
                w.set_toggled(false);
                self.camera.set_config(&w).wait()
            });
        if let Err(e) = done {
            tracing::debug!("camera: live view stays on: {e}");
        }
    }

    fn release(&self) -> Result<gphoto2::file::CameraFilePath, CameraError> {
        forget();
        self.camera.capture_image().wait().map_err(explain)
    }
}

impl CameraBackend for GPhotoCamera {
    fn info(&self) -> CameraInfo {
        CameraInfo {
            model: self.model.clone(),
            port: self.port.clone(),
            backend: "gphoto2",
            problem: None,
            hint: [&self.hint, &self.release_hint, &self.shot_hint]
                .into_iter()
                .find_map(Clone::clone),
            battery: self.battery,
            manual_focus: self.manual_focus,
        }
    }

    fn set_light(&mut self, light: LightSettings) {
        if self.light.light == Light::Camera && light.light == Light::Camera {
            self.light = light;
            return;
        }
        // Another brightness does not change what is known about the light.
        if self.light.light != light.light {
            self.seconds = light.light.seconds().unwrap_or_default();
        }
        self.light = light;
        if light.light == Light::Camera && self.chose_mode {
            self.take_control(false);
            self.chose_mode = false;
            self.asked_control = false;
        }
        self.misses = 0;
        self.shot_hint = None;
        self.end_live_view();
        self.tune();
    }

    fn lost_contact(&self) -> Option<Silence> {
        self.lost.get()
    }

    fn learn(&mut self, shot: &Exposure, stops: f64) {
        // Nothing was set, or a flash made the light.
        if self.light.light == Light::Camera || self.expected.is_none() || shot.flash {
            return;
        }
        let wish = f64::from(self.light.brightness) / 3.0;
        let had = shot.bias.unwrap_or_else(|| self.bias());
        // Not all at once: the next guests may look different.
        let learned = (had - wish + LEARN * stops).clamp(LEARN_LEAST, LEARN_MOST);
        if (learned - self.learned).abs() > 0.15 {
            tracing::info!("camera: photo off by {stops:+.1} stops, from now on {learned:+.1}");
            self.learned = learned;
        }

        if self.ceiling.zip(shot.iso).is_some_and(|(c, iso)| iso > c) {
            self.ceiling = None;
        }
        // More was asked for, nothing came: the ISO value is at its end.
        if let Some(iso) = same_light(self.dark.as_ref(), shot).filter(|_| stops > DARK) {
            tracing::warn!("camera: ISO ends at {iso}");
            self.ceiling = Some(iso);
            self.shot_hint = Some(ceiling_hint(iso));
            if self.light.light == Light::Auto {
                self.seconds = next_time(shot, self.seconds, self.ceiling);
                self.outdated = true;
            }
        }
        self.dark = (stops > DARK).then(|| shot.clone());
    }

    fn recheck(&mut self) {
        if self.light.light == Light::Camera {
            return;
        }
        if self.outdated || self.hint.is_some() || self.read_dial() != self.dial {
            self.outdated = false;
            self.tune();
        }
    }

    fn look_around(&mut self) {
        if let Ok(Widget::Text(w)) = self.camera.config_key::<Widget>("batterylevel").wait() {
            let level = unsafe { text_of(&w) };
            self.battery = level.trim_end_matches('%').parse().ok();
        }
        self.manual_focus = self
            .setting("focusmode")
            .is_some_and(|(_, now)| now == "Manual");
        self.release_hint = self
            .setting("capturemode")
            .and_then(|(_, now)| release_hint(&now));
    }

    fn capture(&mut self) -> Result<CaptureResult, CameraError> {
        self.end_live_view();
        self.recheck();
        if self.expected.is_some() {
            self.set_bias();
        }
        let path = match self.release() {
            Ok(p) => p,
            // Too dark or nothing to focus on: rather a photo with the last
            // focus than none at all.
            // Still writing the last photo, or on the way out of the live view.
            Err(CameraError::Busy) => {
                std::thread::sleep(Duration::from_millis(700));
                self.release()?
            }
            Err(CameraError::NoFocus) => {
                self.autofocus(false);
                let again = self.release();
                self.autofocus(true);
                again?
            }
            Err(e) => return Err(e),
        };
        let bytes = self
            .camera
            .fs()
            .download(path.folder().as_ref(), path.name().as_ref())
            .wait()
            .map_err(explain)?
            .get_data(&self.context)
            .wait()
            .map_err(explain)?
            .to_vec();
        let Some((width, height)) = jpeg_dimensions(&bytes) else {
            return Err(CameraError::Backend(
                "Die Kamera liefert kein JPEG. Bitte die Bildqualität an der Kamera auf JPEG stellen."
                    .into(),
            ));
        };
        self.check_shot(&bytes);
        Ok(CaptureResult {
            jpeg: bytes,
            width,
            height,
            exposure: None,
        })
    }

    fn preview_frame(&mut self) -> Result<Vec<u8>, CameraError> {
        forget();
        let file = self.camera.capture_preview().wait().map_err(explain)?;
        self.live = true;
        let bytes = file
            .get_data(&self.context)
            .wait()
            .map_err(explain)?
            .to_vec();
        Ok(bytes)
    }
}

/// The camera did not refuse, it did not answer at all.
fn is_silence(kind: &ErrorKind) -> bool {
    matches!(
        kind,
        ErrorKind::Io
            | ErrorKind::IoRead
            | ErrorKind::IoWrite
            | ErrorKind::IoUsbFind
            | ErrorKind::Timeout
    )
}

/// `w.choice()` and `w.value()`, but empty instead of a crash when the driver has
/// no value: it leaves the pointer at NULL if the camera reports a value that is
/// missing from its own list, and the gphoto2 crate reads it unchecked.
///
/// # Safety
/// `W` must be a widget with a text value: [`RadioWidget`] or a `TextWidget`.
unsafe fn text_of<W>(w: &W) -> String {
    // The crate keeps the pointer private. A widget is nothing but that pointer;
    // Cargo.toml pins the exact version, and the size is checked here.
    const { assert!(size_of::<W>() == size_of::<*mut libgphoto2_sys::CameraWidget>()) };
    let mut value: *const c_char = std::ptr::null();
    unsafe {
        let widget: *mut libgphoto2_sys::CameraWidget = std::mem::transmute_copy(w);
        libgphoto2_sys::gp_widget_get_value(widget, std::ptr::addr_of_mut!(value).cast::<c_void>());
        if value.is_null() {
            return String::new();
        }
        CStr::from_ptr(value).to_string_lossy().into_owned()
    }
}

fn forget() {
    if let Ok(mut last) = LAST_WORDS.lock() {
        *last = None;
    }
}

/// Turn a driver error into something the operator can act on.
fn explain(e: gphoto2::Error) -> CameraError {
    let words = LAST_WORDS
        .lock()
        .ok()
        .and_then(|mut w| w.take())
        .unwrap_or_default();
    explain_kind(e.kind(), &words, &e.to_string())
}

fn explain_kind(kind: ErrorKind, words: &str, code: &str) -> CameraError {
    if words.contains("Out of Focus") {
        return CameraError::NoFocus;
    }
    let known = [
        (
            "Mirror Up",
            "Den Ring unter dem Moduswahlrad auf S stellen (steht auf Mup).",
        ),
        (
            "In Mirror-up",
            "Den Ring unter dem Moduswahlrad auf S stellen (steht auf Mup).",
        ),
        (
            "2nd Release",
            "Den Ring unter dem Moduswahlrad auf S stellen (steht auf Mup).",
        ),
        (
            "Shutter Speed Time",
            "Die Belichtungszeit steht auf „Time“. Bitte eine feste Zeit wählen.",
        ),
        (
            "TTL error",
            "Die Kamera hat ein Problem mit dem Objektiv. Objektiv abnehmen und wieder ansetzen.",
        ),
        (
            "Lens is retracting",
            "Das Objektiv ist eingefahren. Am Zoomring herausdrehen.",
        ),
        (
            "Pending unretrieved",
            "Die Kamera hängt am letzten Foto fest. Aus- und wieder einschalten.",
        ),
        (
            "Hardware Error",
            "Die Kamera meldet einen Defekt. Aus- und wieder einschalten.",
        ),
        ("ran full", "Die Speicherkarte in der Kamera ist voll."),
        ("Store Full", "Die Speicherkarte in der Kamera ist voll."),
        ("Unformatted", "Die Speicherkarte ist nicht formatiert."),
        ("Battery exhausted", "Der Akku der Kamera ist leer."),
        (
            "Temperature too high",
            "Die Kamera ist zu heiß. Kurz ausschalten und abkühlen lassen.",
        ),
        (
            "not P/A/S/M",
            "Das Moduswahlrad der Kamera auf P, S, A oder M stellen.",
        ),
        (
            "Minimum aperture",
            "Den Blendenring am Objektiv auf den höchsten Wert drehen und verriegeln.",
        ),
        (
            "Bulb",
            "Die Belichtungszeit steht auf „Bulb“. Bitte eine feste Zeit wählen.",
        ),
        (
            "Card unformatted",
            "Die Speicherkarte ist nicht formatiert.",
        ),
        ("Card error", "Die Speicherkarte in der Kamera ist defekt."),
        (
            "Card protected",
            "Die Speicherkarte ist schreibgeschützt (kleiner Schieber).",
        ),
        (
            "Recording destination card",
            "In der Kamera fehlt eine beschreibbare Speicherkarte.",
        ),
        (
            "Fully pressed button",
            "Der Auslöser an der Kamera ist gedrückt.",
        ),
    ];
    if let Some((_, text)) = known.iter().find(|(key, _)| words.contains(key)) {
        return CameraError::Backend((*text).into());
    }
    let text = match kind {
        ErrorKind::IoUsbClaim | ErrorKind::IoLock => {
            "Ein anderes Programm hält die Kamera fest.".to_string()
        }
        ErrorKind::IoUsbFind
        | ErrorKind::Io
        | ErrorKind::IoRead
        | ErrorKind::IoWrite
        | ErrorKind::Timeout => {
            "Die Kamera antwortet nicht. Aus- und wieder einschalten, Kabel prüfen.".to_string()
        }
        ErrorKind::CameraBusy => return CameraError::Busy,
        ErrorKind::NotSupported => "Diese Kamera kann das über USB nicht.".to_string(),
        _ if words.is_empty() => format!("Die Kamera meldet einen Fehler ({code})."),
        _ => format!("Die Kamera meldet: {words}"),
    };
    CameraError::Backend(text)
}

/// How much of what a photo lacked is asked for the next time.
const LEARN: f64 = 0.7;
const LEARN_LEAST: f64 = -1.0;
const LEARN_MOST: f64 = 2.0;
/// A photo is too dark from here on, in stops.
const DARK: f64 = 0.4;

/// The ISO value at which the camera gave up: it was told to take a brighter
/// photo than `before` and took the same one.
fn same_light(before: Option<&Exposure>, now: &Exposure) -> Option<u32> {
    let before = before?;
    let more = now.bias? - before.bias? > 0.3;
    let same = before.iso? == now.iso? && same_time(before.seconds?, now.seconds?);
    (more && same).then_some(now.iso?)
}

fn ceiling_hint(iso: u32) -> String {
    format!(
        "Die ISO-Automatik der Kamera endet bei ISO {iso}, deshalb werden die Fotos zu dunkel. Im Menü der Kamera erhöhen (Nikon: Fotoaufnahme → ISO-Empfindlichkeits-Einst. → Maximale Empfindlichkeit auf 12800)."
    )
}

/// What a photo says about settings the camera did not take over.
fn not_taken(shot: &Exposure, seconds: Option<f64>, stops: f64) -> Option<String> {
    if let (Some(wanted), Some(got)) = (seconds, shot.seconds) {
        // With a flash the camera has limits of its own.
        if !shot.flash && !same_time(got, wanted) {
            return Some(format!(
                "Die Kamera übernimmt die Belichtungszeit nicht. Bitte am hinteren Einstellrad 1/{:.0} s einstellen.",
                1.0 / wanted
            ));
        }
    }
    // Cameras with half stops are up to a quarter off.
    if shot.bias.is_some_and(|b| (b - stops).abs() > 0.3) {
        return Some(format!(
            "Die Kamera übernimmt die Belichtungskorrektur nicht. Bitte die Taste ± halten und am Einstellrad {} einstellen.",
            format!("{stops:+.1}").replace('.', ",").replace("+0,0", "0,0")
        ));
    }
    None
}

/// What to change when the dial leaves the shutter speed to the camera.
fn dial_hint(dial: Dial) -> Option<String> {
    let at = match dial {
        Dial::Shutter | Dial::Manual | Dial::Unknown => return None,
        Dial::Program => "P",
        Dial::Aperture => "A",
        Dial::Automatic => "Automatik",
    };
    Some(format!(
        "Das Moduswahlrad der Kamera steht auf {at}. Bitte auf M stellen, dann kann die Fotobox die Belichtung selbst einstellen."
    ))
}

/// Release modes that do not take the photo when told to.
fn release_hint(mode: &str) -> Option<String> {
    let at = match mode {
        "Timer" => "Selbstauslöser",
        "Mirror Up" => "Mup (Spiegelvorauslösung)",
        "Remote" | "Quick Response Remote" | "Delayed Remote" => "Fernauslöser",
        _ => return None,
    };
    Some(format!(
        "Der Ring unter dem Moduswahlrad steht auf {at}. Bitte auf S (Einzelbild) stellen, sonst kommen die Fotos verspätet oder gar nicht."
    ))
}

/// The camera's own noise reduction: never less than the operator chose.
fn noise_reduction(now: &str, strong: bool) -> &str {
    match now {
        _ if strong => "High",
        "Off" | "Low" => "Normal",
        other => other,
    }
}

/// "Nikon DSC D7500" → "Nikon D7500", "… (PTP mode)" → without.
fn friendly_model(model: &str) -> String {
    model
        .trim_end_matches("(PTP mode)")
        .split_whitespace()
        .filter(|w| *w != "DSC")
        .collect::<Vec<_>>()
        .join(" ")
}

/// Which quality to choose when the camera would (also) deliver raw files.
/// `None` when it already takes JPEGs only.
fn jpeg_choice<'a>(current: &str, choices: &'a [String]) -> Option<&'a str> {
    let raw = |c: &str| {
        let c = c.to_ascii_lowercase();
        c.contains("nef") || c.contains("raw") || c.contains("tif")
    };
    if !raw(current) {
        return None;
    }
    let fine = |c: &&String| c.to_ascii_lowercase().contains("fine");
    let jpegs = || {
        choices
            .iter()
            .filter(|c| !raw(c) && !c.starts_with("Unknown"))
    };
    jpegs()
        .find(fine)
        .or_else(|| jpegs().next())
        .map(String::as_str)
}

/// Read JPEG dimensions from the header without fully decoding the image.
fn jpeg_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    image::ImageReader::with_format(Cursor::new(bytes), image::ImageFormat::Jpeg)
        .into_dimensions()
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_silent_camera_is_not_a_refusal() {
        assert!(tells_of_silence(
            "The property 'Shutter Speed' / 0x500d was not set (0x02ff: PTP I/O Error)"
        ));
        assert!(!tells_of_silence(
            "The property 'Shutter Speed' / 0x500d was not set (0x2019: PTP Device Busy)"
        ));
        assert!(is_silence(&ErrorKind::Timeout));
        assert!(!is_silence(&ErrorKind::BadParameters));
    }

    #[test]
    fn nikon_quality_goes_to_jpeg_fine() {
        // The list libgphoto2 offers for the D7500.
        let d7500: Vec<String> = [
            "JPEG Basic",
            "JPEG Basic*",
            "JPEG Normal",
            "JPEG Normal*",
            "JPEG Fine",
            "JPEG Fine*",
            "NEF (Raw)",
            "NEF+Basic",
            "NEF+Fine",
        ]
        .map(String::from)
        .to_vec();
        assert_eq!(jpeg_choice("NEF (Raw)", &d7500), Some("JPEG Fine"));
        assert_eq!(jpeg_choice("NEF+Fine", &d7500), Some("JPEG Fine"));
        // The operator's own JPEG quality stays.
        assert_eq!(jpeg_choice("JPEG Normal", &d7500), None);
        let eos: Vec<String> = ["Large Fine JPEG", "RAW", "RAW + Large Fine JPEG"]
            .map(String::from)
            .to_vec();
        assert_eq!(jpeg_choice("RAW", &eos), Some("Large Fine JPEG"));
    }

    #[test]
    fn the_photo_tells_what_the_camera_ignored() {
        // The values of the first noisy photo from a real booth.
        let mut shot = Exposure {
            iso: Some(5000),
            seconds: Some(0.001),
            aperture: Some(5.0),
            bias: Some(-1.0),
            flash: false,
        };
        let wanted = Some(1.0 / 50.0);
        assert!(not_taken(&shot, wanted, 0.0).unwrap().contains("1/50 s"));
        shot.seconds = wanted;
        assert!(not_taken(&shot, wanted, 0.0).unwrap().contains(" 0,0 "));
        assert!(not_taken(&shot, wanted, 2.0 / 3.0)
            .unwrap()
            .contains(" +0,7 "));
        shot.bias = Some(0.5);
        assert_eq!(not_taken(&shot, wanted, 1.0 / 3.0), None);
    }

    #[test]
    fn dial_and_noise_reduction() {
        assert_eq!(dial_hint(Dial::Shutter), None);
        assert!(dial_hint(Dial::Automatic).unwrap().contains("Automatik"));
        assert_eq!(noise_reduction("Off", false), "Normal");
        assert_eq!(noise_reduction("High", false), "High");
        assert_eq!(noise_reduction("Normal", true), "High");
    }

    #[test]
    fn model_names_read_well() {
        assert_eq!(friendly_model("Nikon DSC D7500"), "Nikon D7500");
        assert_eq!(friendly_model("Nikon DSC D7000 (PTP mode)"), "Nikon D7000");
        assert_eq!(friendly_model("Canon EOS 2000D"), "Canon EOS 2000D");
    }

    #[test]
    fn errors_say_what_to_do() {
        let text = |kind, words: &str| explain_kind(kind, words, "Unspecified error").to_string();
        assert!(text(
            ErrorKind::Other,
            "Liveview cannot start: Exposure Program Mode is not P/A/S/M"
        )
        .contains("Moduswahlrad"));
        assert!(text(ErrorKind::IoUsbClaim, "").contains("anderes Programm"));
        assert!(matches!(
            explain_kind(ErrorKind::Other, "Out of Focus", ""),
            CameraError::NoFocus
        ));
    }
}
