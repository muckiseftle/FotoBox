//! How much light a photo got: what the camera wrote into the file, and which
//! values the booth asks for.
//!
//! Noise comes from a high ISO value, and the camera only needs one because
//! the shutter is open for a short time or the aperture is small. So the booth
//! sets a calm shutter speed and an open aperture and leaves only the ISO value
//! to the camera: nothing else changes from photo to photo.

use serde::Serialize;
use std::io::Cursor;

/// The values of a finished photo.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Exposure {
    pub iso: Option<u32>,
    /// Shutter speed in seconds.
    pub seconds: Option<f64>,
    /// The f-number.
    pub aperture: Option<f64>,
    /// Exposure compensation in stops.
    pub bias: Option<f64>,
    pub flash: bool,
}

/// Read them from the EXIF block. `None` for pictures without one (webcams).
pub fn read(jpeg: &[u8]) -> Option<Exposure> {
    use exif::{In, Tag, Value};
    let data = exif::Reader::new()
        .read_from_container(&mut Cursor::new(jpeg))
        .ok()?;
    let number = |tag| match &data.get_field(tag, In::PRIMARY)?.value {
        Value::Rational(v) => v.first().map(|r| r.to_f64()),
        Value::SRational(v) => v.first().map(|r| r.to_f64()),
        other => other.get_uint(0).map(f64::from),
    };
    let positive = |tag| number(tag).filter(|n| n.is_finite() && *n > 0.0);
    let shot = Exposure {
        iso: positive(Tag::PhotographicSensitivity).map(|n| n as u32),
        seconds: positive(Tag::ExposureTime),
        aperture: positive(Tag::FNumber),
        bias: number(Tag::ExposureBiasValue).filter(|n| n.is_finite()),
        flash: number(Tag::Flash).is_some_and(|n| n as u32 & 1 == 1),
    };
    (shot.iso.is_some() || shot.seconds.is_some()).then_some(shot)
}

/// What the booth sets on the camera.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LightSettings {
    pub light: Light,
    /// Brighter or darker than the camera thinks, in thirds of a stop.
    pub brightness: i32,
    /// Do not open the aperture further than this f-number, in tenths. 0: open it
    /// all the way. A fast lens then has only a hand's breadth in focus.
    pub aperture: u32,
}

/// How long the shutter may stay open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Light {
    /// Nothing: the operator's own values count (flash units, professionals).
    #[default]
    Camera,
    /// As short as the light allows without visible noise (see [`next_time`]).
    Auto,
    /// As little noise as possible, for guests who stand still.
    Quiet,
    /// Children, dancing.
    Motion,
}

const SLOW: f64 = 1.0 / 50.0;
const MEDIUM: f64 = 1.0 / 100.0;
/// Freezes guests who cannot stand still. Much shorter makes lamps flicker.
const FAST: f64 = 1.0 / 200.0;
const VERY_FAST: f64 = 1.0 / 400.0;
/// Only against too much light.
pub(crate) const SHORTEST: f64 = 1.0 / 1600.0;

/// The shutter speed for the next photo, judging by the light in the last one:
/// party guests move, so blur is worse than a little noise. Only when it gets
/// really dark does the shutter stay open longer.
/// The limits are wider for the speed in use, so it does not jump about.
/// `ceiling`: the camera goes no further than this ISO value, photos get dark.
pub(crate) fn next_time(last: &Exposure, current: f64, ceiling: Option<u32>) -> f64 {
    let (Some(iso), Some(seconds), false) = (last.iso, last.seconds, last.flash) else {
        return current;
    };
    let iso_at = |t: f64| f64::from(iso) * seconds / t;
    let limit = |t: f64, iso: f64| {
        let limit = if same_time(t, current) {
            iso * 1.5
        } else {
            iso
        };
        ceiling.map_or(limit, |c| limit.min(f64::from(c) * 0.95))
    };
    // So bright that the ISO value cannot go down any further.
    if iso <= 100 {
        return (current / 2.0).max(SHORTEST);
    }
    if current < FAST && iso_at(FAST) <= 150.0 {
        return current;
    }
    if iso_at(FAST) <= limit(FAST, 3200.0) {
        FAST
    } else if iso_at(MEDIUM) <= limit(MEDIUM, 8000.0) {
        MEDIUM
    } else {
        SLOW
    }
}

impl Light {
    pub fn parse(name: &str) -> Self {
        match name {
            "camera" => Self::Camera,
            "quiet" => Self::Quiet,
            "motion" => Self::Motion,
            _ => Self::Auto,
        }
    }

    /// The shutter speed to ask for, at first. 1/50 and 1/100 last as long as lamps on
    /// 50 Hz mains flicker: every photo gets the same brightness and colour.
    pub(crate) fn seconds(self) -> Option<f64> {
        match self {
            Self::Camera => None,
            Self::Quiet => Some(SLOW),
            Self::Auto => Some(FAST),
            Self::Motion => Some(VERY_FAST),
        }
    }
}

/// Where the mode dial stands, as far as it matters here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Dial {
    Manual,
    Program,
    Aperture,
    Shutter,
    /// Full automatic, scenes, effects: the camera takes no orders.
    Automatic,
    /// User settings (U1, U2) or a name we do not know.
    Unknown,
}

impl Dial {
    pub(crate) fn parse(name: &str) -> Self {
        match name {
            "M" | "Manual" => Self::Manual,
            "P" => Self::Program,
            "A" | "AV" | "Av" => Self::Aperture,
            "S" | "TV" | "Tv" => Self::Shutter,
            n if n.contains("Auto") || SCENES.contains(&n) => Self::Automatic,
            _ => Self::Unknown,
        }
    }
}

const SCENES: &[&str] = &[
    "Creative",
    "Action",
    "Portrait",
    "Landscape",
    "Macro",
    "Sports",
    "Night Portrait",
    "Night Landscape",
    "Children",
];

/// "1/60", "0.0166s", "0.0166", "1/60s" → seconds. Not "Bulb" or "Time".
pub(crate) fn parse_seconds(text: &str) -> Option<f64> {
    let text = text.trim_end_matches('s').trim();
    let value = match text.split_once('/') {
        Some((a, b)) => a.trim().parse::<f64>().ok()? / b.trim().parse::<f64>().ok()?,
        None => text.parse().ok()?,
    };
    (value.is_finite() && value > 0.0).then_some(value)
}

/// The offered shutter speed closest to `wanted`, with its value.
pub(crate) fn nearest_time(choices: &[String], wanted: f64) -> Option<(&str, f64)> {
    let off = |t: f64| (t / wanted).ln().abs();
    choices
        .iter()
        .filter_map(|c| Some((c.as_str(), parse_seconds(c)?)))
        .min_by(|a, b| off(a.1).total_cmp(&off(b.1)))
}

/// The widest offered aperture that is not wider than `least` (an f-number).
pub(crate) fn best_aperture(choices: &[String], least: f64) -> Option<&str> {
    let value = |c: &str| c.trim_start_matches("f/").parse::<f64>().ok();
    let all = || {
        choices
            .iter()
            .filter_map(|c| Some((c.as_str(), value(c).filter(|n| *n > 0.0)?)))
    };
    all()
        .filter(|(_, n)| *n >= least - 0.05)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .or_else(|| all().max_by(|a, b| a.1.total_cmp(&b.1)))
        .map(|(c, _)| c)
}

/// The offered exposure compensation closest to `stops`.
pub(crate) fn nearest_bias(choices: &[String], stops: f64) -> Option<&str> {
    choices
        .iter()
        .filter_map(|c| Some((c.as_str(), (c.parse::<f64>().ok()? - stops).abs())))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(c, _)| c)
}

/// Whether a photo was taken with (about) this shutter speed. Cameras round:
/// "1/60" is written as 1/60, 10/600 or 166/10000.
pub(crate) fn same_time(a: f64, b: f64) -> bool {
    (a / b).ln().abs() < 0.2
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(all: &[&str]) -> Vec<String> {
        all.iter().map(|s| (*s).to_string()).collect()
    }

    /// A JPEG whose EXIF block says ISO 12800, 1/250 s, f/8, flash fired.
    fn noisy_jpeg() -> Vec<u8> {
        let mut tiff = b"MM\0*\0\0\0\x08".to_vec();
        // IFD0: only the pointer to the EXIF directory at 26.
        tiff.extend([0, 1, 0x87, 0x69, 0, 4, 0, 0, 0, 1, 0, 0, 0, 26, 0, 0, 0, 0]);
        tiff.extend([0, 4]);
        tiff.extend([0x82, 0x9a, 0, 5, 0, 0, 0, 1, 0, 0, 0, 80]);
        tiff.extend([0x82, 0x9d, 0, 5, 0, 0, 0, 1, 0, 0, 0, 88]);
        tiff.extend([0x88, 0x27, 0, 3, 0, 0, 0, 1, 0x32, 0x00, 0, 0]);
        tiff.extend([0x92, 0x09, 0, 3, 0, 0, 0, 1, 0, 0x0f, 0, 0]);
        tiff.extend([0, 0, 0, 0]);
        assert_eq!(tiff.len(), 80);
        for n in [10u32, 2500, 80, 10] {
            tiff.extend(n.to_be_bytes());
        }
        let mut plain = Vec::new();
        image::codecs::jpeg::JpegEncoder::new(&mut plain)
            .encode_image(&image::RgbImage::new(8, 8))
            .unwrap();
        let mut jpeg = plain[..2].to_vec();
        jpeg.extend([0xff, 0xe1]);
        jpeg.extend((tiff.len() as u16 + 8).to_be_bytes());
        jpeg.extend(b"Exif\0\0");
        jpeg.extend(&tiff);
        jpeg.extend(&plain[2..]);
        jpeg
    }

    #[test]
    fn values_come_from_the_file() {
        let shot = read(&noisy_jpeg()).unwrap();
        assert_eq!(shot.iso, Some(12_800));
        assert!(same_time(shot.seconds.unwrap(), 1.0 / 250.0));
        assert_eq!(shot.aperture, Some(8.0));
        assert!(shot.flash);
        assert_eq!(read(b"no picture"), None);
    }

    #[test]
    fn shutter_speeds_in_every_notation() {
        assert_eq!(parse_seconds("1/50"), Some(0.02));
        assert_eq!(parse_seconds("0.0200s"), Some(0.02));
        assert_eq!(parse_seconds("Bulb"), None);
        assert_eq!(parse_seconds("Time"), None);
        let nikon = list(&[
            "0.0025s", "0.0050s", "0.0100s", "0.0125s", "0.0166s", "0.0200s", "Bulb",
        ]);
        let at = |light: Light| nearest_time(&nikon, light.seconds().unwrap()).unwrap().0;
        assert_eq!(at(Light::Quiet), "0.0200s");
        assert_eq!(at(Light::Auto), "0.0050s");
        assert_eq!(at(Light::Motion), "0.0025s");
        assert_eq!(nearest_time(&list(&["Bulb"]), 0.01), None);
    }

    #[test]
    fn aperture_is_open_but_not_too_open() {
        let fast = list(&["f/1.8", "f/2.8", "f/4", "f/5.6", "f/8"]);
        assert_eq!(best_aperture(&fast, 0.0), Some("f/1.8"));
        assert_eq!(best_aperture(&fast, 2.8), Some("f/2.8"));
        assert_eq!(best_aperture(&fast, 4.0), Some("f/4"));
        let zoomed_in = list(&["f/5.6", "f/6.3", "f/8"]);
        assert_eq!(best_aperture(&zoomed_in, 2.8), Some("f/5.6"));
        assert_eq!(best_aperture(&list(&["2.0", "1.4"]), 2.8), Some("2.0"));
        // No electronic contact to the lens.
        assert_eq!(best_aperture(&list(&["f/0"]), 2.8), None);
    }

    #[test]
    fn brightness_in_the_steps_of_the_camera() {
        let thirds = list(&["-0.333", "0", "0.333", "0.666", "1"]);
        assert_eq!(nearest_bias(&thirds, 2.0 / 3.0), Some("0.666"));
        assert_eq!(nearest_bias(&thirds, 0.0), Some("0"));
        assert_eq!(
            nearest_bias(&list(&["0", "0.5", "1"]), 1.0 / 3.0),
            Some("0.5")
        );
    }

    #[test]
    fn shutter_speed_follows_the_light() {
        let next_time = |shot: &Exposure, now| super::next_time(shot, now, None);
        let shot = |iso, seconds| Exposure {
            iso: Some(iso),
            seconds: Some(seconds),
            aperture: Some(4.0),
            bias: Some(0.0),
            flash: false,
        };
        // The noisy photo from a real booth: ISO 5000 at 1/1000 s.
        assert_eq!(next_time(&shot(5000, 0.001), MEDIUM), FAST);
        assert_eq!(next_time(&shot(100, MEDIUM), MEDIUM), FAST);
        assert_eq!(next_time(&shot(2500, MEDIUM), MEDIUM), MEDIUM);
        assert_eq!(next_time(&shot(16_000, MEDIUM), MEDIUM), SLOW);
        // Right at the limit it stays with what it has.
        assert_eq!(next_time(&shot(3200, FAST), FAST), FAST);
        assert_eq!(next_time(&shot(2000, MEDIUM), MEDIUM), MEDIUM);
        // Dark, because the camera stops at ISO 1600.
        let next_time_up_to = |iso, shot: &Exposure, now| super::next_time(shot, now, Some(iso));
        assert_eq!(next_time_up_to(1600, &shot(1600, FAST), FAST), MEDIUM);
        assert_eq!(next_time_up_to(1600, &shot(1400, MEDIUM), MEDIUM), MEDIUM);
        assert_eq!(next_time_up_to(1600, &shot(1600, MEDIUM), MEDIUM), SLOW);
        // Bright sun: shorter, and not back at once.
        assert_eq!(next_time(&shot(100, FAST), FAST), VERY_FAST);
        assert_eq!(next_time(&shot(200, VERY_FAST), VERY_FAST), VERY_FAST);
        assert_eq!(next_time(&shot(800, VERY_FAST), VERY_FAST), FAST);
        assert_eq!(next_time(&shot(100, SHORTEST), SHORTEST), SHORTEST);
        // A flash says nothing about the light in the room.
        let flash = Exposure {
            flash: true,
            ..shot(100, MEDIUM)
        };
        assert_eq!(next_time(&flash, SLOW), SLOW);
    }

    #[test]
    fn dial_positions() {
        assert_eq!(Dial::parse("S"), Dial::Shutter);
        assert_eq!(Dial::parse("Manual"), Dial::Manual);
        assert_eq!(Dial::parse("Automatic (No Flash)"), Dial::Automatic);
        assert_eq!(Dial::parse("Night Portrait"), Dial::Automatic);
        assert_eq!(Dial::parse("U1"), Dial::Unknown);
    }
}
