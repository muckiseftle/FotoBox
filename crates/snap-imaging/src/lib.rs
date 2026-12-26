//! Image pipeline for SnapStation.
//!
//! The centerpiece (Phase 4) is high-quality chroma keying; this Phase-0 module
//! provides the decode/encode and thumbnail helpers the capture path needs.
//! Optional ONNX-based background removal will live behind the `ai` feature
//! (64-bit only) and is added in Phase 4.

pub mod chroma;
pub mod light;
pub mod proof;
pub use chroma::{analyze, composite, matte, Calibration, ChromaKey};

use image::{DynamicImage, ImageEncoder};
use std::io::Cursor;

#[derive(Debug, thiserror::Error)]
pub enum ImagingError {
    #[error("decode error: {0}")]
    Decode(String),
    #[error("encode error: {0}")]
    Encode(String),
}

pub type Result<T> = std::result::Result<T, ImagingError>;

/// Upper bound on the dimensions of a decoded image, guarding against
/// decompression bombs (a tiny file that expands to gigabytes of pixels).
/// 64 MP comfortably covers any real DSLR/webcam frame while capping a single
/// decode to roughly 256 MB of RGBA.
const MAX_IMAGE_PIXELS: u64 = 64 * 1024 * 1024;
const MAX_IMAGE_SIDE: u32 = 16_384;

/// Decode image bytes (format auto-detected) into a [`DynamicImage`].
///
/// Dimension/allocation limits are enforced so a maliciously crafted upload
/// cannot exhaust memory (see [`MAX_IMAGE_PIXELS`]).
pub fn decode(bytes: &[u8]) -> Result<DynamicImage> {
    decode_with(bytes, false)
}

/// Like [`decode`], turned the way the camera was held (EXIF) and no larger
/// than `max_side`: for pictures people bring along from phones and drives.
pub fn decode_upload(bytes: &[u8], max_side: u32) -> Result<DynamicImage> {
    let img = decode_with(bytes, true)?;
    Ok(if img.width().max(img.height()) > max_side {
        img.resize(max_side, max_side, image::imageops::FilterType::Triangle)
    } else {
        img
    })
}

fn decode_with(bytes: &[u8], upright: bool) -> Result<DynamicImage> {
    let mut reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| ImagingError::Decode(e.to_string()))?;

    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_IMAGE_SIDE);
    limits.max_image_height = Some(MAX_IMAGE_SIDE);
    // Cap the decoder's intermediate allocations (~256 MB for 64 MP RGBA).
    limits.max_alloc = Some(MAX_IMAGE_PIXELS * 4);
    reader.limits(limits);

    let mut decoder = reader
        .into_decoder()
        .map_err(|e| ImagingError::Decode(e.to_string()))?;
    let turn = if upright {
        image::ImageDecoder::orientation(&mut decoder).ok()
    } else {
        None
    };
    let mut img =
        DynamicImage::from_decoder(decoder).map_err(|e| ImagingError::Decode(e.to_string()))?;
    if let Some(turn) = turn {
        img.apply_orientation(turn);
    }

    if u64::from(img.width()) * u64::from(img.height()) > MAX_IMAGE_PIXELS {
        return Err(ImagingError::Decode(format!(
            "Bild zu groß ({}×{} Pixel, Maximum {} MP)",
            img.width(),
            img.height(),
            MAX_IMAGE_PIXELS / (1024 * 1024)
        )));
    }
    Ok(img)
}

/// Compose several shots into a single collage on coloured photo paper.
///
/// Images fill `cols`×`rows` cells (cropped to each cell's 4:3 aspect). Extra
/// shots beyond `cols*rows` are ignored; missing cells stay empty. The cells
/// keep the shots' resolution (within print-sensible bounds).
pub fn compose_collage(
    shots: &[DynamicImage],
    cols: u32,
    rows: u32,
    paper: [u8; 3],
) -> DynamicImage {
    use image::{imageops, Rgb, RgbImage};
    let native = shots.iter().map(|s| s.width()).min().unwrap_or(640);
    let cell_w = native.clamp(640, 1280);
    let cell_h = cell_w * 3 / 4;
    let gap = cell_w * 3 / 80;
    let w = cols * cell_w + gap * (cols + 1);
    let h = rows * cell_h + gap * (rows + 1);
    let mut canvas = RgbImage::from_pixel(w, h, Rgb(paper));
    for (i, shot) in shots.iter().enumerate().take((cols * rows) as usize) {
        let i = i as u32;
        let (cx, cy) = (i % cols, i / cols);
        let x = (gap + cx * (cell_w + gap)) as i64;
        let y = (gap + cy * (cell_h + gap)) as i64;
        let cell = shot
            .resize_to_fill(cell_w, cell_h, imageops::FilterType::Lanczos3)
            .to_rgb8();
        imageops::overlay(&mut canvas, &cell, x, y);
    }
    DynamicImage::ImageRgb8(canvas)
}

/// A look applied to the finished photo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    BlackWhite,
    Sepia,
    Warm,
    Cool,
}

impl Look {
    /// From the settings value; `None` for "none" and unknown names.
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "bw" => Some(Self::BlackWhite),
            "sepia" => Some(Self::Sepia),
            "warm" => Some(Self::Warm),
            "cool" => Some(Self::Cool),
            _ => None,
        }
    }
}

/// Apply a look in place. The kiosk previews the same looks with an SVG colour
/// matrix (`frontend/src/looks.ts`) – keep both in step.
pub fn apply_look(img: &mut image::RgbImage, look: Look) {
    use rayon::prelude::*;
    let m: [[f32; 3]; 3] = match look {
        Look::BlackWhite => [[0.33, 0.6, 0.12]; 3],
        Look::Sepia => [
            [0.393, 0.769, 0.189],
            [0.349, 0.686, 0.168],
            [0.272, 0.534, 0.131],
        ],
        Look::Warm => [[1.08, 0.04, 0.0], [0.02, 1.0, 0.0], [0.0, 0.04, 0.84]],
        Look::Cool => [[0.88, 0.04, 0.0], [0.0, 1.0, 0.03], [0.0, 0.06, 1.06]],
    };
    let raw: &mut [u8] = img;
    raw.par_chunks_mut(3).for_each(|p| {
        let v = [f32::from(p[0]), f32::from(p[1]), f32::from(p[2])];
        for (c, row) in m.iter().enumerate() {
            let x = row[0] * v[0] + row[1] * v[1] + row[2] * v[2];
            p[c] = x.round().clamp(0.0, 255.0) as u8;
        }
    });
}

/// Lay a transparent frame over a photo. The photo is cropped to the frame's
/// aspect ratio, so neither photo nor frame is ever distorted.
pub fn apply_frame(photo: &DynamicImage, frame: &DynamicImage) -> DynamicImage {
    use image::imageops::{self, FilterType};
    let (pw, ph) = (photo.width().max(1), photo.height().max(1));
    let (fw, fh) = (frame.width().max(1), frame.height().max(1));
    let aspect = f64::from(fw) / f64::from(fh);
    let (w, h) = if f64::from(pw) / f64::from(ph) > aspect {
        (((f64::from(ph) * aspect).round() as u32).clamp(1, pw), ph)
    } else {
        (pw, ((f64::from(pw) / aspect).round() as u32).clamp(1, ph))
    };
    let mut out = photo.crop_imm((pw - w) / 2, (ph - h) / 2, w, h).to_rgba8();
    let over = frame.resize_exact(w, h, FilterType::Triangle).to_rgba8();
    imageops::overlay(&mut out, &over, 0, 0);
    DynamicImage::ImageRgb8(DynamicImage::ImageRgba8(out).to_rgb8())
}

/// Encode an image as JPEG at the given quality (0–100).
pub fn encode_jpeg(img: &DynamicImage, quality: u8) -> Result<Vec<u8>> {
    let rgb = img.to_rgb8();
    let mut buf = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, quality)
        .write_image(
            rgb.as_raw(),
            rgb.width(),
            rgb.height(),
            image::ExtendedColorType::Rgb8,
        )
        .map_err(|e| ImagingError::Encode(e.to_string()))?;
    Ok(buf)
}

/// Produce a JPEG thumbnail that fits within `max_dim` on its longest side,
/// preserving aspect ratio. Intended to run on a blocking thread pool.
pub fn thumbnail_jpeg(original_jpeg: &[u8], max_dim: u32, quality: u8) -> Result<Vec<u8>> {
    let img = decode(original_jpeg)?;
    let thumb = img.thumbnail(max_dim, max_dim);
    encode_jpeg(&thumb, quality)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageEncoder, RgbImage};

    fn sample_jpeg(w: u32, h: u32) -> Vec<u8> {
        let img = RgbImage::from_fn(w, h, |x, y| {
            image::Rgb([(x % 256) as u8, (y % 256) as u8, 120])
        });
        let mut buf = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, 90)
            .write_image(img.as_raw(), w, h, image::ExtendedColorType::Rgb8)
            .unwrap();
        buf
    }

    #[test]
    fn uploads_are_turned_upright_and_shrunk() {
        // "Rotate 90° clockwise" in the EXIF data, as phones write it.
        let exif = b"Exif\0\0MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0";
        let plain = sample_jpeg(400, 200);
        let mut turned = plain[..2].to_vec();
        turned.extend([0xff, 0xe1]);
        turned.extend((exif.len() as u16 + 2).to_be_bytes());
        turned.extend(exif);
        turned.extend(&plain[2..]);
        let size = |b: &[u8], max| {
            let i = decode_upload(b, max).unwrap();
            (i.width(), i.height())
        };
        assert_eq!(size(&plain, 1000), (400, 200));
        assert_eq!(size(&turned, 1000), (200, 400));
        assert_eq!(size(&turned, 100), (50, 100));
    }

    #[test]
    fn thumbnail_fits_within_bounds() {
        let src = sample_jpeg(1600, 1200);
        let thumb = thumbnail_jpeg(&src, 480, 80).unwrap();
        let dims = decode(&thumb).unwrap();
        assert!(dims.width() <= 480 && dims.height() <= 480);
        assert!(dims.width() > 0 && dims.height() > 0);
    }

    #[test]
    fn frame_crops_the_photo_instead_of_stretching() {
        let photo = DynamicImage::ImageRgb8(RgbImage::from_pixel(1600, 900, image::Rgb([9, 9, 9])));
        // 4:3 frame: opaque bar at the bottom, transparent above.
        let frame = DynamicImage::ImageRgba8(image::RgbaImage::from_fn(400, 300, |_, y| {
            if y >= 250 {
                image::Rgba([200, 0, 0, 255])
            } else {
                image::Rgba([0, 0, 0, 0])
            }
        }));
        let out = apply_frame(&photo, &frame).to_rgb8();
        assert_eq!(out.dimensions(), (1200, 900));
        assert_eq!(out.get_pixel(600, 100).0, [9, 9, 9]);
        assert_eq!(out.get_pixel(600, 880).0, [200, 0, 0]);
    }

    #[test]
    fn looks_change_colours() {
        let mut img = RgbImage::from_pixel(2, 2, image::Rgb([200, 100, 50]));
        apply_look(&mut img, Look::BlackWhite);
        let p = img.get_pixel(0, 0).0;
        assert!(p[0] == p[1] && p[1] == p[2] && p[0] > 0);
        assert_eq!(Look::parse("none"), None);
    }

    #[test]
    fn collage_keeps_resolution() {
        let shot = DynamicImage::ImageRgb8(RgbImage::new(1920, 1080));
        let c = compose_collage(&[shot.clone(), shot], 1, 2, [255, 255, 255]);
        assert_eq!(c.width(), 1280 + 2 * 48);
    }
}
