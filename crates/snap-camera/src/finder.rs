//! Which camera to use, and noticing when that changes.
//!
//! The list of USB devices comes from sysfs ([`snap_core::usb`]), so looking
//! costs next to nothing; the driver is only asked when there is something new.

use crate::{
    webcam, CameraBackend, CameraError, CameraInfo, CaptureResult, MockCamera, Preference,
};
use snap_core::usb::{self, UsbDevice};
use std::time::{Duration, Instant};

/// Makers of cameras, by USB vendor id.
const CAMERA_VENDORS: [u16; 12] = [
    0x04b0, // Nikon
    0x04a9, // Canon
    0x054c, // Sony
    0x04cb, // Fujifilm
    0x04da, // Panasonic
    0x07b4, // Olympus
    0x33a2, // OM System
    0x0a17, // Pentax
    0x25fb, // Ricoh
    0x1a98, // Leica
    0x1003, // Sigma
    0x04e8, // Samsung
];

/// Look for a new webcam only every so many checks.
const WEBCAM_EVERY: u32 = 5;

/// No camera (yet): keeps the booth running and says so.
pub(crate) struct NoCamera;

impl CameraBackend for NoCamera {
    fn info(&self) -> CameraInfo {
        CameraInfo {
            model: "Keine Kamera".to_string(),
            port: String::new(),
            backend: "none",
            problem: None,
            hint: None,
            battery: None,
            manual_focus: false,
            manual: false,
            auto_iso: false,
        }
    }

    fn capture(&mut self) -> Result<CaptureResult, CameraError> {
        Err(CameraError::NotConnected)
    }

    fn preview_frame(&mut self) -> Result<Vec<u8>, CameraError> {
        Err(CameraError::NotConnected)
    }
}

/// A USB camera that could not be opened.
struct Failure {
    port: String,
    tries: u32,
    last: Instant,
    reason: String,
}

pub(crate) struct Finder {
    preference: Preference,
    /// `SNAP_CAMERA`, or empty.
    forced: String,
    failure: Option<Failure>,
    /// A real camera was in use: from then on no test picture any more, or
    /// guests would find it in their gallery.
    seen_real: bool,
    /// The camera in use was in the USB list when it was opened. Only then may
    /// its absence there count as "unplugged".
    listed: bool,
    checks: u32,
}

impl Finder {
    pub fn new(preference: Preference) -> Self {
        Self::with(
            preference,
            std::env::var("SNAP_CAMERA").unwrap_or_default().as_str(),
        )
    }

    pub fn mock() -> Self {
        Self::with(Preference::default(), "mock")
    }

    fn with(preference: Preference, forced: &str) -> Self {
        Self {
            preference,
            forced: forced.to_string(),
            failure: None,
            seen_real: false,
            listed: false,
            checks: 0,
        }
    }

    pub fn preference(&self) -> Preference {
        self.preference
    }

    pub fn set_preference(&mut self, p: Preference) {
        self.preference = p;
    }

    /// Forget earlier failures: the operator asked for a new attempt.
    pub fn start_over(&mut self) {
        self.failure = None;
    }

    /// The best camera right now.
    pub fn open(&mut self) -> Box<dyn CameraBackend> {
        let found = match (self.forced.as_str(), self.preference) {
            ("mock", _) => None,
            ("webcam", Preference::Auto { webcam } | Preference::Webcam(webcam)) => {
                open_webcam(webcam)
            }
            ("gphoto" | "dslr", _) => self.open_tethered(None),
            (_, Preference::Webcam(i)) => open_webcam(i).or_else(|| self.open_tethered(None)),
            (_, Preference::Auto { webcam }) => self
                .open_tethered(None)
                .or_else(|| open_webcam(webcam))
                .or_else(|| (webcam != 0).then(|| open_webcam(0)).flatten()),
        };
        match found {
            Some(cam) => {
                self.seen_real = true;
                cam
            }
            None if self.seen_real => Box::new(NoCamera),
            None => {
                tracing::warn!("camera: none found, showing the test picture");
                Box::new(MockCamera::new())
            }
        }
    }

    /// The camera in use was unplugged or switched off.
    pub fn is_gone(&self, current: &CameraInfo) -> bool {
        current.backend == "gphoto2" && self.listed && !on_usb(&current.port)
    }

    /// Something better than `current` that has turned up since.
    pub fn open_better(&mut self, current: &CameraInfo) -> Option<Box<dyn CameraBackend>> {
        self.checks = self.checks.wrapping_add(1);
        if current.backend == "gphoto2" || self.forced == "mock" {
            return None;
        }
        let tether = self.forced != "webcam"
            && (matches!(self.preference, Preference::Auto { .. }) || !self.forced.is_empty());
        if tether {
            for dev in still_cameras(&usb::devices()) {
                if !self.may_try(&dev.port()) {
                    continue;
                }
                if let Some(cam) = self.open_tethered(Some(&dev.port())) {
                    self.seen_real = true;
                    return Some(cam);
                }
            }
        }
        // Nothing at all so far: a webcam may have been plugged in.
        let empty = matches!(current.backend, "mock" | "none");
        if empty
            && !matches!(self.forced.as_str(), "gphoto" | "dslr")
            && self.checks % WEBCAM_EVERY == 0
            && !webcam::list_cameras().is_empty()
        {
            let (Preference::Auto { webcam } | Preference::Webcam(webcam)) = self.preference;
            let cam = open_webcam(webcam).or_else(|| open_webcam(0));
            self.seen_real |= cam.is_some();
            return cam;
        }
        None
    }

    /// Right after plugging in, the first attempt often comes too early; later
    /// ones only disturb the live view.
    fn may_try(&self, port: &str) -> bool {
        match &self.failure {
            Some(f) if f.port == port => {
                let wait = if f.tries < 4 { 3 } else { 30 };
                f.last.elapsed() >= Duration::from_secs(wait)
            }
            _ => true,
        }
    }

    #[cfg(target_os = "linux")]
    fn open_tethered(&mut self, port: Option<&str>) -> Option<Box<dyn CameraBackend>> {
        match crate::gphoto::GPhotoCamera::detect(port) {
            Ok(cam) => {
                self.failure = None;
                self.listed = on_usb(&cam.info().port);
                Some(Box::new(cam))
            }
            Err(e) => {
                let devices = usb::devices();
                let dev = still_cameras(&devices)
                    .into_iter()
                    .find(|d| port.map_or(true, |p| d.port() == p));
                if let Some(dev) = dev {
                    let port = dev.port();
                    let tries = match &self.failure {
                        Some(f) if f.port == port => f.tries + 1,
                        _ => 1,
                    };
                    let reason = why(dev, &e);
                    tracing::warn!("camera: {} not usable: {reason}", dev.name());
                    self.failure = Some(Failure {
                        port,
                        tries,
                        last: Instant::now(),
                        reason,
                    });
                }
                None
            }
        }
    }

    #[cfg(not(target_os = "linux"))]
    fn open_tethered(&mut self, _port: Option<&str>) -> Option<Box<dyn CameraBackend>> {
        None
    }

    /// Why a connected camera is not in use, for "Kamera & Drucker".
    pub fn problem(&self, current: &CameraInfo) -> Option<String> {
        if current.backend == "gphoto2" || self.forced == "mock" {
            return None;
        }
        describe(
            &usb::devices(),
            self.failure
                .as_ref()
                .map(|f| (f.port.as_str(), f.reason.as_str())),
            matches!(self.preference, Preference::Webcam(_)) || self.forced == "webcam",
        )
    }
}

fn describe(devices: &[UsbDevice], failure: Option<(&str, &str)>, webcam: bool) -> Option<String> {
    let camera = still_cameras(devices)
        .into_iter()
        .find(|d| CAMERA_VENDORS.contains(&d.vendor));
    if let Some(dev) = camera {
        if webcam {
            return Some(format!(
                "{} ist angeschlossen, eingestellt ist aber eine Webcam. Unten „Automatisch“ wählen.",
                dev.name()
            ));
        }
        return failure
            .filter(|(port, _)| *port == dev.port())
            .map(|(_, reason)| format!("{} ist angeschlossen, aber: {reason}", dev.name()));
    }
    // A camera that only shows its memory card. Printers have a card slot too.
    let as_drive = devices.iter().find(|d| {
        CAMERA_VENDORS.contains(&d.vendor)
            && d.vendor != 0x04e8 // Samsung: rather a stick or a drive
            && d.has_class(usb::CLASS_MASS_STORAGE)
            && !d.has_class(usb::CLASS_PRINTER)
    })?;
    Some(format!(
        "{} meldet sich nur als Speicherkarte. In der Kamera die USB-Verbindung auf „PC-Fernbedienung“ oder „MTP/PTP“ stellen.",
        as_drive.name()
    ))
}

fn on_usb(port: &str) -> bool {
    usb::devices().iter().any(|d| d.port() == port)
}

/// Devices with the USB class of cameras (phones have it as well).
fn still_cameras(devices: &[UsbDevice]) -> Vec<&UsbDevice> {
    devices
        .iter()
        .filter(|d| d.has_class(usb::CLASS_STILL_IMAGE))
        .collect()
}

#[cfg(target_os = "linux")]
fn why(dev: &UsbDevice, e: &CameraError) -> String {
    let denied = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(dev.node())
        .is_err_and(|e| e.kind() == std::io::ErrorKind::PermissionDenied);
    if denied {
        return "SnapStation darf nicht darauf zugreifen. Kabel kurz abziehen und wieder anstecken."
            .to_string();
    }
    match e {
        CameraError::NotConnected => "Der Treiber kennt dieses Gerät nicht als Kamera.".to_string(),
        e => e.to_string(),
    }
}

fn open_webcam(index: u32) -> Option<Box<dyn CameraBackend>> {
    match webcam::WebcamCamera::open_index(index) {
        Ok(cam) => Some(Box::new(cam)),
        Err(e) => {
            tracing::warn!("camera: webcam {index} unavailable ({e})");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dev(vendor: u16, maker: &str, product: &str, classes: &[u8]) -> UsbDevice {
        UsbDevice {
            vendor,
            product_id: 1,
            maker: maker.into(),
            product: product.into(),
            serial: String::new(),
            bus: 1,
            dev: 7,
            classes: classes.to_vec(),
        }
    }

    #[test]
    fn says_why_the_camera_is_not_used() {
        let nikon = [dev(0x04b0, "NIKON", "NIKON DSC D7500", &[6])];
        let text = describe(&nikon, Some(("usb:001,007", "Der Akku ist leer.")), false).unwrap();
        assert_eq!(
            text,
            "Nikon D7500 ist angeschlossen, aber: Der Akku ist leer."
        );
        // A failure of a camera that is long gone does not count.
        assert_eq!(describe(&nikon, Some(("usb:001,002", "x")), false), None);
        assert!(describe(&nikon, None, true)
            .unwrap()
            .contains("Automatisch"));
    }

    #[test]
    fn phones_and_printers_are_not_cameras() {
        // A guest's iPhone charging at the box.
        let iphone = [dev(0x05ac, "Apple Inc.", "iPhone", &[6, 0xff])];
        assert_eq!(describe(&iphone, Some(("usb:001,007", "x")), false), None);
        let printer = [dev(0x04a9, "Canon", "SELPHY CP1300", &[7, 8])];
        assert_eq!(describe(&printer, None, false), None);
        let card = [dev(0x054c, "Sony", "ILCE-6000", &[8])];
        assert!(describe(&card, None, false)
            .unwrap()
            .contains("Speicherkarte"));
    }

    #[test]
    fn a_broken_camera_is_not_asked_all_the_time() {
        let mut f = Finder::with(Preference::default(), "");
        assert!(f.may_try("usb:001,007"));
        f.failure = Some(Failure {
            port: "usb:001,007".into(),
            tries: 1,
            last: Instant::now(),
            reason: String::new(),
        });
        assert!(!f.may_try("usb:001,007"));
        // Plugged in again it has a new number.
        assert!(f.may_try("usb:001,008"));
    }
}
