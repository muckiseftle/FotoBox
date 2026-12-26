//! Is the photo bright enough? What counts are the faces: a camera measures the
//! whole scene, and a bright backdrop talks it into dark guests.

use image::RgbImage;
use rustface::{Detector, ImageData};
use std::cell::RefCell;

/// SeetaFace, BSD-2-Clause (models/LICENSE-SeetaFace).
const MODEL: &[u8] = include_bytes!("../models/seeta_fd_frontal_v1.0.bin");

/// Faces are searched in a picture of this size.
const SIDE: u32 = 720;
/// How bright skin should be (linear light, 1 = white).
const SKIN: f32 = 0.34;
/// Only this part of the difference is made up for: dark skin stays dark skin.
const SHARE: f32 = 0.75;
/// Without a face: brightness of the middle of the picture, and how far to go.
const SCENE: f32 = 0.18;
const SCENE_MOST: f32 = 0.7;
/// Nobody sees less than this.
const LEAST: f32 = 0.2;
/// More would show the noise.
const MOST_GAIN: f32 = 3.0;
/// However dark the guests, the picture as a whole must not turn white.
const BRIGHTEST_SCENE: f32 = 0.7;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Verdict {
    pub faces: usize,
    /// How many stops of light are missing. Negative: too bright.
    pub stops: f32,
    /// For [`brighten`]: makes up for it in this photo. 1 = leave it alone.
    pub gain: f32,
}

/// Judge a photo. `wish`: brighter or darker than usual, in stops.
pub fn judge(photo: &RgbImage, wish: f32) -> Verdict {
    let small = shrink(photo);
    let faces = find_faces(&small);
    weigh(&small, &faces, wish)
}

type Area = (u32, u32, u32, u32);

fn shrink(photo: &RgbImage) -> RgbImage {
    let (w, h) = photo.dimensions();
    let longest = w.max(h).max(1);
    if longest <= SIDE {
        return photo.clone();
    }
    let side = |n: u32| (n * SIDE / longest).max(1);
    image::imageops::thumbnail(photo, side(w), side(h))
}

/// The middle of every face: skin, hardly any hair or background.
fn find_faces(small: &RgbImage) -> Vec<Area> {
    thread_local! {
        static DETECTOR: RefCell<Option<Box<dyn Detector>>> = const { RefCell::new(None) };
    }
    let (w, h) = small.dimensions();
    if w < 40 || h < 40 {
        return Vec::new();
    }
    // Contrast matters to the detector: help it with dark photos.
    let mut gray = image::imageops::grayscale(small).into_raw();
    let mut sorted = gray.clone();
    sorted.sort_unstable();
    let top = f32::from(sorted[sorted.len() * 98 / 100]).max(40.0);
    for v in &mut gray {
        *v = (f32::from(*v) * 255.0 / top).min(255.0) as u8;
    }
    let found = DETECTOR.with_borrow_mut(|d| {
        if d.is_none() {
            let model = rustface::read_model(MODEL).ok()?;
            let mut new = rustface::create_detector_with_model(model);
            new.set_min_face_size(28);
            new.set_score_thresh(3.0);
            new.set_pyramid_scale_factor(0.8);
            new.set_slide_window_step(4, 4);
            *d = Some(new);
        }
        Some(d.as_mut()?.detect(&ImageData::new(&gray, w, h)))
    });
    found
        .unwrap_or_default()
        .iter()
        .filter_map(|f| {
            let b = f.bbox();
            let (fw, fh) = (b.width() as i32, b.height() as i32);
            let x0 = (b.x() + fw / 4).clamp(0, w as i32) as u32;
            let y0 = (b.y() + fh / 4).clamp(0, h as i32) as u32;
            let x1 = (b.x() + fw * 3 / 4).clamp(0, w as i32) as u32;
            let y1 = (b.y() + fh * 3 / 4).clamp(0, h as i32) as u32;
            (x1 > x0 && y1 > y0).then_some((x0, y0, x1, y1))
        })
        .collect()
}

fn weigh(small: &RgbImage, faces: &[Area], wish: f32) -> Verdict {
    let (w, h) = small.dimensions();
    let wish = 2f32.powf(wish);
    let scene = median(small, (0, 0, w, h));
    let (now, goal) = if faces.is_empty() {
        let now = median(small, (w / 4, h / 4, w - w / 4, h - h / 4));
        let most = 2f32.powf(SCENE_MOST);
        // Too bright cannot be told without a face: it may be a white wall.
        (now, (SCENE * wish).clamp(now, now * most))
    } else {
        let mut all: Vec<f32> = faces.iter().map(|f| median(small, *f)).collect();
        all.sort_by(f32::total_cmp);
        let now = all[all.len() / 2];
        let skin = (SKIN * wish).min(0.8);
        (now, now.powf(1.0 - SHARE) * skin.powf(SHARE))
    };
    let stops = (goal / now).log2();
    let gain = if stops < LEAST {
        1.0
    } else {
        gain(now, goal)
            .min(gain(scene, BRIGHTEST_SCENE))
            .clamp(1.0, MOST_GAIN)
    };
    Verdict {
        faces: faces.len(),
        stops,
        gain,
    }
}

/// Which gain turns `from` into `to`.
fn gain(from: f32, to: f32) -> f32 {
    to * (1.0 - from) / (from * (1.0 - to))
}

/// Median brightness of an area (linear light), never quite 0 or 1.
fn median(img: &RgbImage, (x0, y0, x1, y1): Area) -> f32 {
    let mut all: Vec<f32> = (y0..y1)
        .flat_map(|y| (x0..x1).map(move |x| (x, y)))
        .map(|(x, y)| {
            let p = img.get_pixel(x, y).0.map(linear);
            0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2]
        })
        .collect();
    if all.is_empty() {
        return SCENE;
    }
    let middle = all.len() / 2;
    let (_, m, _) = all.select_nth_unstable_by(middle, f32::total_cmp);
    m.clamp(0.004, 0.98)
}

fn linear(v: u8) -> f32 {
    let v = f32::from(v) / 255.0;
    if v <= 0.040_45 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

/// Let more light into a finished photo (or less, below 1). Dark areas change by
/// `gain`, bright ones less and less: white stays white, nothing burns out.
pub fn brighten(img: &mut RgbImage, gain: f32) {
    apply(img, [gain; 3]);
}

/// Prepare a photo for a photo printer: `thirds` of a stop more light, and
/// `warmth` steps against the blue tint of the paper. White stays white.
///
/// The printers put the picture on paper as dark as their dyes make it, nobody
/// in between corrects that. Measured on a SELPHY CP1300 (print next to the
/// screen): about four thirds are missing from shadows to highlights, and blue
/// comes out about a sixth stronger than red and green.
pub fn for_paper(img: &mut RgbImage, thirds: i64, warmth: i64) {
    let gain = 2f32.powf(thirds as f32 / 3.0);
    let warm = warmth as f32;
    apply(
        img,
        [gain * 1.025f32.powf(warm), gain, gain * 0.91f32.powf(warm)],
    );
}

fn apply(img: &mut RgbImage, gains: [f32; 3]) {
    use rayon::prelude::*;
    let tables = gains.map(table);
    let raw: &mut [u8] = img;
    raw.par_chunks_mut(3 * 16 * 1024).for_each(|part| {
        for px in part.chunks_exact_mut(3) {
            for (v, table) in px.iter_mut().zip(&tables) {
                *v = table[usize::from(*v)];
            }
        }
    });
}

fn table(gain: f32) -> Vec<u8> {
    (0..=255u8)
        .map(|v| {
            let y = linear(v);
            let y = gain * y / (1.0 + (gain - 1.0) * y);
            let v = if y <= 0.003_130_8 {
                y * 12.92
            } else {
                1.055 * y.powf(1.0 / 2.4) - 0.055
            };
            (v * 255.0).round().clamp(0.0, 255.0) as u8
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgb;

    #[test]
    fn paper_gets_more_light_and_less_blue() {
        let mut img = RgbImage::from_fn(2, 1, |x, _| Rgb([if x == 0 { 128 } else { 255 }; 3]));
        for_paper(&mut img, 4, 2);
        let grey = img.get_pixel(0, 0).0;
        assert!(grey[1] > 170 && grey[0] > grey[1] && grey[1] > grey[2] + 4);
        assert_eq!(img.get_pixel(1, 0).0, [255; 3]);

        let mut same = RgbImage::from_pixel(1, 1, Rgb([90, 120, 30]));
        for_paper(&mut same, 0, 0);
        assert_eq!(same.get_pixel(0, 0).0, [90, 120, 30]);
    }

    /// A guest in front of a wall, both plain areas.
    fn booth(wall: u8, face: u8) -> (RgbImage, Vec<Area>) {
        let img = RgbImage::from_fn(300, 200, |x, y| {
            let inside = (130..170).contains(&x) && (60..110).contains(&y);
            Rgb([if inside { face } else { wall }; 3])
        });
        (img, vec![(132, 62, 168, 108)])
    }

    #[test]
    fn dark_faces_get_light_although_the_wall_is_bright() {
        let (mut img, faces) = booth(180, 100);
        let v = weigh(&img, &faces, 0.0);
        assert!(v.stops > 0.8 && v.gain > 1.5, "{v:?}");
        brighten(&mut img, v.gain);
        let after = weigh(&img, &faces, 0.0);
        assert!(after.stops < 0.4, "{after:?}");
        assert!(img.get_pixel(0, 0).0[0] < 235);
    }

    #[test]
    fn good_photos_stay_as_they_are() {
        let (img, faces) = booth(180, 165);
        let v = weigh(&img, &faces, 0.0);
        assert!(v.gain == 1.0 && v.stops.abs() < LEAST, "{v:?}");
        // Unless the operator wants them brighter.
        assert!(weigh(&img, &faces, 1.0).gain > 1.3);
        let (img, faces) = booth(180, 235);
        assert!(weigh(&img, &faces, 0.0).stops < -0.5);
    }

    #[test]
    fn without_a_face_it_is_careful() {
        let (img, _) = booth(40, 40);
        let v = judge(&img, 0.0);
        assert_eq!(v.faces, 0);
        assert!(v.stops > 0.6 && v.stops <= 0.71, "{v:?}");
        let (img, _) = booth(240, 240);
        assert!(judge(&img, 0.0).stops.abs() < 0.01);
    }

    #[test]
    fn black_and_white_stay_put() {
        let mut img = RgbImage::from_fn(3, 1, |x, _| Rgb([[0, 100, 255][x as usize]; 3]));
        brighten(&mut img, 2.0);
        assert_eq!(
            (img.get_pixel(0, 0).0[0], img.get_pixel(2, 0).0[0]),
            (0, 255)
        );
        assert!(img.get_pixel(1, 0).0[0] > 125);
        let before = img.clone();
        brighten(&mut img, 1.0);
        assert_eq!(img, before);
    }
}
