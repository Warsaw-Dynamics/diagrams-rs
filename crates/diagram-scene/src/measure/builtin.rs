//! Deterministic text sizes from the published widths of common fonts; no font file is read.

use super::letters::{
    OTHER_SANS, OTHER_SANS_BOLD, OTHER_SERIF, OTHER_SERIF_BOLD, OtherWidths, RANGES,
};
use super::noto;
use super::widths::{SANS, SANS_BOLD, SERIF, SERIF_BOLD, SERIF_BOLD_ITALIC, SERIF_ITALIC, Widths};
use crate::scene::{Font, TextMetrics};

const UNITS_PER_EM: f64 = 2048.;
const MONOSPACE_WIDTH: u16 = 1229;
const FULL_WIDTH: u16 = 2048;
/// Letters without a width of their own.
const OTHER_LOWERCASE: u16 = 1250;
const OTHER_UPPERCASE: u16 = 1480;
/// Arrows, mathematical and other symbols, which fonts draw at very different widths.
const SYMBOL: u16 = 1700;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Generic {
    Sans,
    Serif,
    Monospace,
}

pub(super) fn measure(font: &Font, text: &str) -> TextMetrics {
    if let Some(face) = noto::Face::find(&font.families) {
        return noto::measure(face, font, text);
    }
    let generic = classify(&font.families);
    let units: f64 = text
        .chars()
        .map(|ch| f64::from(char_units(ch, generic, font)))
        .sum();
    let (ascent, descent) = vertical_units(generic);
    let scale = font.size / UNITS_PER_EM;
    let ascent = ascent + find_leading(&font.families);
    TextMetrics {
        advance: units * scale,
        ascent: ascent * scale,
        descent: descent * scale,
    }
}

fn classify(families: &[String]) -> Generic {
    families
        .iter()
        .find_map(|family| classify_family(&family.to_ascii_lowercase()))
        .unwrap_or(Generic::Sans)
}

fn classify_family(family: &str) -> Option<Generic> {
    let has = |names: &[&str]| names.iter().any(|name| family.contains(name));
    if has(&["mono", "courier", "consolas", "menlo"]) {
        return Some(Generic::Monospace);
    }
    if has(&["sans", "arial", "helvetica", "verdana"]) {
        return Some(Generic::Sans);
    }
    has(&["serif", "times", "georgia", "garamond", "palatino"]).then_some(Generic::Serif)
}

/// Java counts the space between lines that Liberation Sans asks for.
fn find_leading(families: &[String]) -> f64 {
    let is_wished = families
        .first()
        .is_some_and(|family| family.eq_ignore_ascii_case("liberation sans"));
    if is_wished { 67. } else { 0. }
}

fn vertical_units(generic: Generic) -> (f64, f64) {
    match generic {
        Generic::Sans => (1854., 434.),
        Generic::Serif => (1825., 443.),
        Generic::Monospace => (1705., 615.),
    }
}

fn char_units(ch: char, generic: Generic, font: &Font) -> u16 {
    if is_zero_width(ch) {
        return 0;
    }
    if is_full_width(ch) {
        return FULL_WIDTH;
    }
    if generic == Generic::Monospace {
        return MONOSPACE_WIDTH;
    }
    table_index(ch).map_or_else(
        || other_letter(ch, generic, font),
        |index| face_widths(generic, font)[index],
    )
}

fn table_index(ch: char) -> Option<usize> {
    match ch as usize {
        code @ 0x20..=0x7e => Some(code - 0x20),
        code @ 0xa0..=0xff => Some(code - 0xa0 + 95),
        _ => None,
    }
}

fn face_widths(generic: Generic, font: &Font) -> &'static Widths {
    match (generic, font.weight >= 600, font.italic) {
        (Generic::Serif, false, false) => &SERIF,
        (Generic::Serif, true, false) => &SERIF_BOLD,
        (Generic::Serif, false, true) => &SERIF_ITALIC,
        (Generic::Serif, true, true) => &SERIF_BOLD_ITALIC,
        (_, false, _) => &SANS,
        (_, true, _) => &SANS_BOLD,
    }
}

fn other_letter(ch: char, generic: Generic, font: &Font) -> u16 {
    let known = letter_index(ch).map(|index| letter_widths(generic, font)[index]);
    if let Some(width) = known.filter(|width| *width > 0) {
        return width;
    }
    if matches!(ch as u32, 0x2190..=0x2bff) {
        return SYMBOL;
    }
    if ch.is_uppercase() {
        return OTHER_UPPERCASE;
    }
    OTHER_LOWERCASE
}

fn letter_index(ch: char) -> Option<usize> {
    let code = ch as usize;
    let place = RANGES.iter().position(|range| range.contains(&code))?;
    let before: usize = RANGES[..place]
        .iter()
        .map(|range| range.end() - range.start() + 1)
        .sum();
    Some(before + code - RANGES[place].start())
}

fn letter_widths(generic: Generic, font: &Font) -> &'static OtherWidths {
    match (generic, font.weight >= 600) {
        (Generic::Serif, false) => &OTHER_SERIF,
        (Generic::Serif, true) => &OTHER_SERIF_BOLD,
        (_, false) => &OTHER_SANS,
        (_, true) => &OTHER_SANS_BOLD,
    }
}

pub(super) fn is_zero_width(ch: char) -> bool {
    ch.is_control()
        || matches!(ch as u32,
            0x300..=0x36f | 0x1ab0..=0x1aff | 0x200b..=0x200f | 0x20d0..=0x20ff | 0xfe00..=0xfe0f)
}

/// East Asian wide characters and emoji.
pub(super) fn is_full_width(ch: char) -> bool {
    matches!(ch as u32,
        0x1100..=0x115f | 0x2e80..=0xa4cf | 0xac00..=0xd7a3 | 0xf900..=0xfaff | 0xfe30..=0xfe6f
        | 0xff00..=0xff60 | 0xffe0..=0xffe6 | 0x1f000..=0x1faff | 0x20000..=0x3fffd)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn font(family: &str) -> Font {
        Font {
            families: [family.to_owned()].into(),
            size: 20.48,
            weight: 400,
            italic: false,
        }
    }

    #[test]
    fn should_add_up_the_published_widths() {
        // given
        let sans = font("sans-serif");
        // when
        let metrics = measure(&sans, "Wi");
        // then
        assert_eq!((SANS[0x37], SANS[0x49]), (1933, 455));
        assert!((metrics.advance - 23.88).abs() < 1e-9);
        assert!((metrics.ascent - 18.54).abs() < 1e-9);
        assert!((metrics.descent - 4.34).abs() < 1e-9);
    }

    #[test]
    fn should_tell_font_classes_apart_by_name() {
        // given
        let cases = [
            ("DejaVu Sans Mono", Generic::Monospace),
            ("sans-serif", Generic::Sans),
            ("Noto Serif", Generic::Serif),
            ("Unheard Of", Generic::Sans),
        ];
        for (family, expected) in cases {
            // when
            let generic = classify(&[family.to_owned()]);
            // then
            assert_eq!(generic, expected, "{family}");
        }
    }

    #[test]
    fn should_know_the_widths_of_greek_and_cyrillic() {
        // given
        let sans = font("sans-serif");
        for (text, units) in [("Ж", 1891.), ("ш", 1643.), ("Ω", 1531.), ("—", 2048.)] {
            // when
            let advance = measure(&sans, text).advance;
            // then
            assert!((advance * 100. - units).abs() < 1e-6, "{text}: {advance}");
        }
    }

    #[test]
    fn should_give_wide_characters_an_em_and_combining_marks_nothing() {
        // given
        let mono = font("monospace");
        // when
        let wide = measure(&mono, "漢").advance;
        let combining = measure(&mono, "e\u{301}").advance;
        // then
        assert!((wide - 20.48).abs() < 1e-9);
        assert!((combining - 12.29).abs() < 1e-9);
    }
}
