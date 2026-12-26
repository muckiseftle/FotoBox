//! Cross-platform webcam backend via nokhwa.
//!
//! Windows → Media Foundation, macOS → AVFoundation, Linux → v4l2. This gives a
//! real camera (capture + live view) on every desktop OS, which is what makes
//! SnapStation a fully working photo booth on Windows and macOS, not just Linux.
//!
//! macOS note: camera access requires the TCC permission (and the .app bundle's
//! `NSCameraUsageDescription`); the user grants it on first run.

use crate::{CameraBackend, CameraError, CameraInfo, CaptureResult};
use image::{ImageEncoder, RgbImage};
use nokhwa::pixel_format::RgbFormat;
use nokhwa::utils::{CameraIndex, FrameFormat, RequestedFormat, RequestedFormatType};
use nokhwa::{Buffer, Camera};
use std::time::{Duration, Instant};

/// Live-view frames wider than this are scaled down before sending.
const PREVIEW_MAX_WIDTH: u32 = 1280;
/// MJPEG frames up to this width go to the browser untouched.
const PASSTHROUGH_MAX_WIDTH: u32 = 1920;
/// A read that returns faster than this was already waiting in the driver's
/// queue, i.e. it is an old frame.
const QUEUED_FRAME: Duration = Duration::from_millis(4);

pub struct WebcamCamera {
    cam: Camera,
    model: String,
}

impl WebcamCamera {
    /// Open the default webcam (index 0).
    pub fn open() -> Result<Self, CameraError> {
        Self::open_index(0)
    }

    /// Open a specific webcam by index at its highest resolution.
    pub fn open_index(index: u32) -> Result<Self, CameraError> {
        #[cfg(target_os = "macos")]
        {
            // Trigger the AVFoundation/TCC permission flow once.
            nokhwa::nokhwa_initialize(|_granted| {});
            std::thread::sleep(std::time::Duration::from_millis(300));
        }

        // The highest resolution that still runs at 30 fps (usually MJPEG):
        // the absolute maximum is often an uncompressed mode at 5 fps or less,
        // which makes the live view lag by a fraction of a second.
        let mut last_err = String::new();
        for kind in [
            RequestedFormatType::HighestFrameRate(30),
            RequestedFormatType::AbsoluteHighestResolution,
        ] {
            let format = RequestedFormat::new::<RgbFormat>(kind);
            let opened = Camera::new(CameraIndex::Index(index), format).and_then(|mut cam| {
                cam.open_stream()?;
                Ok(cam)
            });
            match opened {
                Ok(cam) => {
                    let model = cam.info().human_name();
                    tracing::info!("Webcam {model}: {}", cam.camera_format());
                    return Ok(Self { cam, model });
                }
                Err(e) => last_err = e.to_string(),
            }
        }
        Err(CameraError::Backend(format!("Webcam öffnen: {last_err}")))
    }

    /// The newest frame: frames that were queued while we were busy are
    /// skipped, so the live view never shows the past.
    fn latest(&mut self) -> Result<Buffer, CameraError> {
        let mut frame = None;
        for _ in 0..6 {
            let started = Instant::now();
            let f = self
                .cam
                .frame()
                .map_err(|e| CameraError::Backend(format!("Frame: {e}")))?;
            let waited = started.elapsed() >= QUEUED_FRAME;
            frame = Some(f);
            if waited {
                break;
            }
        }
        Ok(frame.expect("at least one frame read"))
    }
}

/// List available webcams as `(index, name)`.
pub fn list_cameras() -> Vec<(u32, String)> {
    match nokhwa::query(nokhwa::utils::ApiBackend::Auto) {
        Ok(list) => list
            .iter()
            .enumerate()
            .map(|(i, info)| {
                let idx = match info.index() {
                    CameraIndex::Index(n) => *n,
                    CameraIndex::String(_) => i as u32,
                };
                (idx, info.human_name())
            })
            .collect(),
        Err(_) => Vec::new(),
    }
}

impl CameraBackend for WebcamCamera {
    fn info(&self) -> CameraInfo {
        CameraInfo {
            model: if self.model.is_empty() {
                "Webcam".to_string()
            } else {
                self.model.clone()
            },
            port: "webcam".to_string(),
            backend: "webcam",
            problem: None,
            hint: None,
            battery: None,
            manual_focus: false,
            manual: false,
            auto_iso: false,
        }
    }

    fn paces_preview(&self) -> bool {
        true
    }

    fn capture(&mut self) -> Result<CaptureResult, CameraError> {
        let img = self
            .latest()?
            .decode_image::<RgbFormat>()
            .map_err(|e| CameraError::Backend(format!("Decode: {e}")))?;
        let (width, height) = (img.width(), img.height());
        Ok(CaptureResult {
            jpeg: encode(&img, 90)?,
            width,
            height,
            exposure: None,
        })
    }

    fn preview_frame(&mut self) -> Result<Vec<u8>, CameraError> {
        let frame = self.latest()?;
        if frame.source_frame_format() == FrameFormat::MJPEG
            && frame.resolution().width() <= PASSTHROUGH_MAX_WIDTH
        {
            if let Some(jpeg) = crate::mjpeg::complete_frame(frame.buffer()) {
                return Ok(jpeg.into_owned());
            }
        }
        let img = frame
            .decode_image::<RgbFormat>()
            .map_err(|e| CameraError::Backend(format!("Decode: {e}")))?;
        // Downscale wide frames to keep the live stream light.
        let img = if img.width() > PREVIEW_MAX_WIDTH {
            let h = img.height() * PREVIEW_MAX_WIDTH / img.width().max(1);
            image::imageops::resize(
                &img,
                PREVIEW_MAX_WIDTH,
                h.max(1),
                image::imageops::FilterType::Triangle,
            )
        } else {
            img
        };
        encode(&img, 75)
    }
}

fn encode(img: &RgbImage, quality: u8) -> Result<Vec<u8>, CameraError> {
    let mut buf = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, quality)
        .write_image(
            img.as_raw(),
            img.width(),
            img.height(),
            image::ExtendedColorType::Rgb8,
        )
        .map_err(|e| CameraError::Backend(format!("JPEG: {e}")))?;
    Ok(buf)
}
