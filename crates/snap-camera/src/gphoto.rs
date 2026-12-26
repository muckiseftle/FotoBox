//! Real DSLR / mirrorless backend via libgphoto2 (Linux only).
//!
//! All calls here are blocking (`Task::wait()`); they run on the dedicated
//! camera-actor thread, never on the async runtime.
//!
//! Tested against libgphoto2's virtual Nikon D750 (`--enable-vusb`), see
//! `docs/kamera-drucker.md`.

use crate::{CameraBackend, CameraError, CameraInfo, CaptureResult};
use gphoto2::error::ErrorKind;
use gphoto2::libgphoto2_sys;
use gphoto2::list::CameraDescriptor;
use gphoto2::widget::{RadioWidget, ToggleWidget};
use std::ffi::{c_char, c_void, CStr};
use std::io::Cursor;
use std::sync::Mutex;

pub struct GPhotoCamera {
    context: gphoto2::Context,
    camera: gphoto2::Camera,
    model: String,
    port: String,
    nikon: bool,
    /// The mirror is up for the live view.
    live: bool,
}

/// What was last logged: a live view that cannot start fails several times a
/// second.
static LAST_LOGGED: Mutex<String> = Mutex::new(String::new());

/// The driver's last own words ("Liveview cannot start: Battery exhausted").
/// The return code alone is mostly just "Unspecified error".
static LAST_WORDS: Mutex<Option<String>> = Mutex::new(None);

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
        };
        cam.prepare();
        Ok(cam)
    }

    /// Settings the photo booth depends on. A camera without them is fine.
    fn prepare(&self) {
        for key in ["imagequality", "imageformat"] {
            let Ok(w) = self.camera.config_key::<RadioWidget>(key).wait() else {
                continue;
            };
            let choices: Vec<String> = w.choices_iter().collect();
            if let Some(jpeg) = jpeg_choice(&w.choice(), &choices) {
                tracing::info!("camera: {key} {} -> {jpeg}", w.choice());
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
        }
    }

    fn capture(&mut self) -> Result<CaptureResult, CameraError> {
        self.end_live_view();
        let path = match self.release() {
            Ok(p) => p,
            // Too dark or nothing to focus on: rather a photo with the last
            // focus than none at all.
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
        Ok(CaptureResult {
            jpeg: bytes,
            width,
            height,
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
        ErrorKind::CameraBusy => "Die Kamera ist noch beschäftigt.".to_string(),
        ErrorKind::NotSupported => "Diese Kamera kann das über USB nicht.".to_string(),
        _ if words.is_empty() => format!("Die Kamera meldet einen Fehler ({code})."),
        _ => format!("Die Kamera meldet: {words}"),
    };
    CameraError::Backend(text)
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
