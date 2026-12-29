//! The sizes Java gives texts in Noto Sans, Noto Serif and DejaVu Sans Mono, which PlantUML uses where these are the system's
//! fonts. `noto.bin` and `serif.bin` come from `tools/corpus/FontWidths.java`; the fonts themselves are under the SIL Open Font
//! License 1.1 and the DejaVu licence.
use crate::scene::{Font, TextMetrics};
use std::ops::RangeInclusive;

/// The widths of four faces, two bytes each: for every letter of [`RANGES`] in 1/1000 em, or in 1/2048 em if marked.
const WIDTHS: &[u8] = include_bytes!("noto.bin");
const SERIF_WIDTHS: &[u8; WIDTHS.len()] = include_bytes!("serif.bin");
const FINE: u16 = 0x8000;
const RANGES: [RangeInclusive<usize>; 6] = [
    0x20..=0x52f,
    0xe00..=0xe7f,
    0x1e00..=0x1eff,
    0x2000..=0x27bf,
    0x3000..=0x30ff,
    0x1f300..=0x1faff,
];
const FACE: usize = WIDTHS.len() / 8;

/// Of East Asian letters, and of others that no font has, in 1/1000 em.
const FULL: u16 = 1000;
const HANGUL: u16 = 920;
const MISSING: u16 = 600;
const MONOSPACE: u16 = 1233 | FINE;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Face {
    Sans,
    Serif,
    Monospace,
}

impl Face {
    /// The face that is wished for first or right after it, if its sizes are known. A font without known sizes
    /// is taken to be absent.
    pub fn find(families: &[String]) -> Option<Self> {
        families
            .iter()
            .take(2)
            .find_map(|family| match family.to_ascii_lowercase().as_str() {
                "noto sans" => Some(Self::Sans),
                "noto serif" => Some(Self::Serif),
                "dejavu sans mono" => Some(Self::Monospace),
                _ => None,
            })
    }

    /// Height above and below the baseline, and the em.
    fn vertical_units(self) -> (f64, f64, f64) {
        match self {
            Self::Sans | Self::Serif => (1069., 293., 1000.),
            Self::Monospace => (1901., 483., 2048.),
        }
    }

    /// The widths of the letters that the face has, or that Java takes from the same font for all faces.
    fn find_widths(self, letter: char) -> Option<&'static [u8]> {
        match self {
            Self::Sans => Some(WIDTHS),
            Self::Serif => Some(SERIF_WIDTHS),
            Self::Monospace => matches!(letter, '\u{1f300}'..='\u{1faff}').then_some(WIDTHS),
        }
    }
}

/// Java adds up what FreeType scales in fixed point, so the sizes are exact to the last bit.
pub(super) fn measure(face: Face, font: &Font, text: &str) -> TextMetrics {
    let points = (font.size * 64.).round();
    let advance = text.chars().fold(0f32, |sum, letter| {
        let (units, em) = letter_units(face, font, letter);
        let fixed = divide(f64::from(units) * scale_for(points, em), 64.);
        sum + (fixed / 65536.) as f32
    });
    let (ascent, descent, em) = face.vertical_units();
    let scaled = |units: f64| f64::from((units * scale_for(points, em) / 65536. / 64.) as f32);
    TextMetrics {
        advance: advance.into(),
        ascent: scaled(ascent),
        descent: scaled(descent),
    }
}

/// Of one unit, with 16 binary places.
fn scale_for(points: f64, em: f64) -> f64 {
    divide(points * 65536., em)
}

fn divide(dividend: f64, divisor: f64) -> f64 {
    (dividend / divisor + 0.5).floor()
}

/// The width of a letter and the em it is measured in.
fn letter_units(face: Face, font: &Font, letter: char) -> (u16, f64) {
    let units = match face {
        _ if super::builtin::is_zero_width(letter) => 0,
        _ if matches!(letter, '\u{ac00}'..='\u{d7a3}') => HANGUL,
        _ if let Some(width) = find_width(face, font, letter) => width,
        _ if super::builtin::is_full_width(letter) => FULL,
        Face::Monospace => MONOSPACE,
        Face::Sans | Face::Serif => MISSING,
    };
    let em = if units & FINE == 0 { 1000. } else { 2048. };
    (units & !FINE, em)
}

fn find_width(face: Face, font: &Font, letter: char) -> Option<u16> {
    let code = letter as usize;
    let place = RANGES.iter().position(|range| range.contains(&code))?;
    let before = RANGES[..place].iter();
    let before: usize = before.map(|range| range.end() - range.start() + 1).sum();
    let style = usize::from(font.weight >= 600) + 2 * usize::from(font.italic);
    let at = 2 * (style * FACE + before + code - RANGES[place].start());
    let bytes = face.find_widths(letter)?.get(at..at + 2)?;
    Some(u16::from_le_bytes([bytes[0], bytes[1]]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn font(size: f64, weight: u16) -> Font {
        Font {
            families: ["Noto Sans".to_owned()].into(),
            size,
            weight,
            italic: false,
        }
    }

    #[test]
    fn should_measure_as_java_does() {
        // given
        let cases = [
            (400, "→ x", 22.161911010742188),
            (400, "漢字", 27.9998779296875),
            (400, "漢、", 20.411911010742188),
        ];
        for (weight, text, width) in cases {
            // when
            let metrics = measure(Face::Sans, &font(14., weight), text);
            // then
            assert_eq!(metrics.advance, width, "{text}");
            assert_eq!((metrics.ascent + metrics.descent) as f32, 19.067917);
        }
    }

    #[test]
    fn should_measure_serifs_and_emojis_as_java_does() {
        // given
        let cases = [
            (Face::Serif, "Tomatoes", 64.581_77),
            (Face::Serif, "→", 11.730_469),
            (Face::Monospace, "🏷", 15.595_932),
        ];
        for (face, text, width) in cases {
            // when
            let metrics = measure(face, &font(14., 400), text);
            // then
            assert_eq!(metrics.advance as f32, width, "{text}");
        }
    }

    #[test]
    fn should_hold_all_letters_of_the_ranges() {
        // given
        let count: usize = RANGES
            .iter()
            .map(|range| range.end() - range.start() + 1)
            .sum();
        // when
        let width = find_width(Face::Sans, &font(14., 700), '\u{1faff}');
        // then
        assert_eq!(count, FACE);
        assert!(width.is_some());
    }
}
