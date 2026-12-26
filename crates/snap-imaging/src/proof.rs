//! A proof sheet: one photo several times on one sheet of photo paper, each field
//! with another brightness, so that a single print answers which one is right.

use image::{imageops, Rgb, RgbImage};

/// 10 × 15 cm at 300 dpi.
const SHEET: (u32, u32) = (1872, 1248);
const COLUMNS: u32 = 4;
const GAP: u32 = 12;

/// How a field is prepared: thirds of a stop and steps of warmth
/// (see [`crate::light::for_paper`]).
pub type Look = (i64, i64);

/// The middle of `photo` once per look, numbered from 1, row by row.
pub fn sheet(photo: &RgbImage, looks: &[Look]) -> RgbImage {
    let mut out = RgbImage::from_pixel(SHEET.0, SHEET.1, Rgb([255; 3]));
    let rows = (looks.len() as u32).div_ceil(COLUMNS).max(1);
    let (w, h) = (SHEET.0 / COLUMNS, SHEET.1 / rows);
    let (pw, ph) = (w - GAP, h - GAP);

    // The largest cut-out of the middle with the shape of a field.
    let (iw, ih) = photo.dimensions();
    let cw = iw
        .min((u64::from(ih) * u64::from(pw) / u64::from(ph)) as u32)
        .max(1);
    let ch = ih
        .min((u64::from(iw) * u64::from(ph) / u64::from(pw)) as u32)
        .max(1);
    let middle = imageops::crop_imm(photo, (iw - cw) / 2, (ih - ch) / 2, cw, ch).to_image();
    let small = imageops::resize(&middle, pw, ph, imageops::FilterType::Triangle);

    for (i, (thirds, warmth)) in looks.iter().enumerate() {
        let i = i as u32;
        let mut field = small.clone();
        crate::light::for_paper(&mut field, *thirds, *warmth);
        // Far enough inside for borderless printing to leave it whole.
        number(&mut field, i + 1, 64, 64);
        let (x, y) = (i % COLUMNS * w + GAP / 2, i / COLUMNS * h + GAP / 2);
        imageops::replace(&mut out, &field, i64::from(x), i64::from(y));
    }
    out
}

/// A digit made of seven bars, white on black.
fn number(img: &mut RgbImage, digit: u32, x: u32, y: u32) {
    const BAR: u32 = 10;
    const W: u32 = 40;
    const H: u32 = 70;
    // top, top left, top right, middle, bottom left, bottom right, bottom
    const LIT: [u8; 10] = [
        0b1110111, 0b0010010, 0b1011101, 0b1011011, 0b0111010, 0b1101011, 0b1101111, 0b1010010,
        0b1111111, 0b1111011,
    ];
    let half = H / 2;
    let bars = [
        (0, 0, W, BAR),
        (0, 0, BAR, half),
        (W - BAR, 0, BAR, half),
        (0, half - BAR / 2, W, BAR),
        (0, half, BAR, half),
        (W - BAR, half, BAR, half),
        (0, H - BAR, W, BAR),
    ];
    let mut fill = |x: u32, y: u32, w: u32, h: u32, c: u8| {
        for py in y..(y + h).min(img.height()) {
            for px in x..(x + w).min(img.width()) {
                img.put_pixel(px, py, Rgb([c; 3]));
            }
        }
    };
    fill(x - 20, y - 20, W + 40, H + 40, 0);
    let lit = LIT[(digit % 10) as usize];
    for (i, (bx, by, w, h)) in bars.into_iter().enumerate() {
        if lit & (0b100_0000 >> i) != 0 {
            fill(x + bx, y + by, w, h, 255);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_field_shows_its_look() {
        let photo = RgbImage::from_pixel(1500, 1000, Rgb([110; 3]));
        let out = sheet(
            &photo,
            &[
                (0, 0),
                (2, 0),
                (4, 0),
                (6, 0),
                (0, 2),
                (2, 2),
                (4, 2),
                (6, 2),
            ],
        );
        assert_eq!(out.dimensions(), SHEET);
        let at = |i: u32| out.get_pixel(i % 4 * 468 + 234, i / 4 * 624 + 400).0;
        assert_eq!(at(0), [110; 3]);
        assert!(at(1)[1] > at(0)[1] && at(2)[1] > at(1)[1] && at(3)[1] > at(2)[1]);
        assert!(at(6)[2] < at(2)[2]);
        // Upright photos and tiny ones work as well.
        sheet(&RgbImage::from_pixel(20, 90, Rgb([9; 3])), &[(1, 1)]);
    }
}
