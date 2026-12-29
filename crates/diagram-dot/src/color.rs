//! Colour values: hex, HSV, names and Brewer schemes.
//!
//! `data/x11.txt` holds the names of X.Org's rgb.txt (MIT) with the grey the DOT documentation gives, and the CSS names
//! it lacks; `data/css.txt` lists the names of CSS. `data/brewer.txt` holds the ColorBrewer schemes by Cynthia A. Brewer
//! (Apache 2.0); see THIRD-PARTY-NOTICES.md.

use super::notes::Notes;
use crate::scene::Color;
use std::collections::HashMap;
use std::sync::OnceLock;

const TRANSPARENT: Color = Color::WHITE.with_alpha(0);
/// The names that mean another colour in CSS than in X11.
const SVG: [(&str, u32); 5] = [
    ("gray", 0x808080),
    ("grey", 0x808080),
    ("green", 0x008000),
    ("maroon", 0x800000),
    ("purple", 0x800080),
];

/// Reads one colour; `scheme` is the value of "colorscheme". One that does not exist is noted and black.
pub(super) fn read_color(text: &str, scheme: &str, notes: &Notes) -> Color {
    parse_color(text, scheme).unwrap_or_else(|| {
        notes.add(format!("{text:?} is not a known colour"));
        Color::BLACK
    })
}

/// A name of CSS goes before all schemes, since dot leaves it to the viewer of its SVG.
fn parse_color(text: &str, scheme: &str) -> Option<Color> {
    if let Some(color) = css_colors().get(text.to_ascii_lowercase().as_str()) {
        return Some(*color);
    }
    let text = text.trim_start_matches(' ');
    if let Some(color) = text.strip_prefix('#').and_then(parse_hex) {
        return Some(color);
    }
    if text.starts_with(|ch: char| ch.is_ascii_digit() || ch == '.')
        && let Some(color) = parse_hsv(text)
    {
        return Some(color);
    }
    let Some(rest) = text.strip_prefix('/') else {
        return look_up(text, scheme);
    };
    match rest.split_once('/') {
        Some(("", name)) => look_up(name, scheme),
        Some((scheme, name)) => look_up(name, scheme),
        None => look_up(rest, ""),
    }
}

/// Pairs of digits for red, green, blue and perhaps alpha, or three single digits. What follows them is ignored.
fn parse_hex(hex: &str) -> Option<Color> {
    let digits = hex.chars().map_while(|ch| ch.to_digit(16));
    let digits: Vec<u8> = digits.take(8).map(|digit| digit as u8).collect();
    let bytes: Vec<u8> = match digits.len() {
        3 if hex.len() == 3 => digits.iter().map(|digit| digit * 17).collect(),
        5.. => digits
            .chunks(2)
            .map(|pair| pair.iter().fold(0, |byte, digit| byte * 16 + digit))
            .collect(),
        _ => return None,
    };
    Some(Color {
        red: bytes[0],
        green: bytes[1],
        blue: bytes[2],
        alpha: bytes.get(3).copied().unwrap_or(255),
    })
}

/// Hue, saturation, value and perhaps alpha, from 0 to 1, between blanks or commas.
fn parse_hsv(text: &str) -> Option<Color> {
    let parts = text.split(|ch: char| ch == ',' || ch.is_ascii_whitespace());
    let parts = parts.filter(|part| !part.is_empty());
    let numbers: Vec<f64> = parts.map_while(leading_number).collect();
    let (&[hue, saturation, value], alpha) = numbers.split_first_chunk::<3>()?;
    let limit = |part: f64| part.clamp(0., 1.);
    let (saturation, value) = (limit(saturation), limit(value));
    let byte = |part: f64| (part * 255.) as u8;
    let turn = if limit(hue) >= 1. {
        0.
    } else {
        limit(hue) * 6.
    };
    let (sector, part) = (turn.floor(), turn.fract());
    let low = value * (1. - saturation);
    let falling = value * (1. - saturation * part);
    let rising = value * (1. - saturation * (1. - part));
    let (red, green, blue) = match sector as u8 {
        _ if saturation <= 0. => (value, value, value),
        0 => (value, rising, low),
        1 => (falling, value, low),
        2 => (low, value, rising),
        3 => (low, falling, value),
        4 => (rising, low, value),
        _ => (value, low, falling),
    };
    Some(Color {
        red: byte(red),
        green: byte(green),
        blue: byte(blue),
        alpha: byte(alpha.first().copied().map_or(1., limit)),
    })
}

/// The number a text starts with.
fn leading_number(text: &str) -> Option<f64> {
    let end = text.find(|ch: char| !(ch.is_ascii_digit() || matches!(ch, '.' | '-' | '+')));
    text[..end.unwrap_or(text.len())].parse().ok()
}

/// A name without a scheme, or one of a scheme.
fn look_up(name: &str, scheme: &str) -> Option<Color> {
    let (name, scheme) = (name.to_ascii_lowercase(), scheme.to_ascii_lowercase());
    if let Some(palette) = palettes().get(scheme.as_str()) {
        let place = name.parse::<usize>().ok()?.checked_sub(1)?;
        return palette.get(place).copied();
    }
    match (scheme.as_str(), name.as_str()) {
        ("svg", name) => css_colors().get(name).copied(),
        ("" | "x11", "transparent" | "none" | "invis") => Some(TRANSPARENT),
        ("" | "x11", name) => names().get(name).copied(),
        _ => None,
    }
}

/// The names of CSS, whose values differ from those of X11 in places.
fn css_colors() -> &'static HashMap<&'static str, Color> {
    static COLORS: OnceLock<HashMap<&'static str, Color>> = OnceLock::new();
    COLORS.get_or_init(|| {
        let read = |name: &'static str| {
            let special = SVG.iter().find(|(known, _)| *known == name);
            let special = special.map(|(_, rgb)| Color::from_rgb(*rgb));
            let color = special.or_else(|| names().get(name).copied());
            (name, color.unwrap_or(TRANSPARENT))
        };
        include_str!("data/css.txt")
            .split_whitespace()
            .map(read)
            .collect()
    })
}

fn read_rgb(text: &str) -> Color {
    Color::from_rgb(u32::from_str_radix(text, 16).expect("the colour tables hold hex numbers"))
}

fn names() -> &'static HashMap<&'static str, Color> {
    static NAMES: OnceLock<HashMap<&'static str, Color>> = OnceLock::new();
    NAMES.get_or_init(|| {
        let words: Vec<_> = include_str!("data/x11.txt").split_whitespace().collect();
        words
            .as_chunks()
            .0
            .iter()
            .map(|&[name, rgb]| (name, read_rgb(rgb)))
            .collect()
    })
}

fn palettes() -> &'static HashMap<&'static str, Vec<Color>> {
    static PALETTES: OnceLock<HashMap<&'static str, Vec<Color>>> = OnceLock::new();
    PALETTES.get_or_init(|| {
        let read = |line: &'static str| {
            let (name, colors) = line.split_once(' ')?;
            Some((name, colors.split(' ').map(read_rgb).collect()))
        };
        include_str!("data/brewer.txt")
            .lines()
            .filter_map(read)
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_read_every_form_of_a_colour() {
        for (text, scheme, expected) in [
            ("#ff8000", "", Color::from_rgb(0xff8000)),
            ("#FF800080", "", Color::from_rgb(0xff8000).with_alpha(128)),
            ("#f80", "", Color::from_rgb(0xff8800)),
            ("0.000 1.000 1.000", "", Color::from_rgb(0xff0000)),
            ("0.333,1.0,0.5", "", Color::from_rgb(0x007f00)),
            (".6667 1 1", "", Color::from_rgb(0x0000ff)),
            ("green", "", Color::from_rgb(0x008000)),
            ("GREEN", "svg", Color::from_rgb(0x008000)),
            ("/svg/green", "", Color::from_rgb(0x008000)),
            ("//green", "svg", Color::from_rgb(0x008000)),
            ("/x11/green", "", Color::from_rgb(0x00ff00)),
            ("lightgoldenrod1", "", Color::from_rgb(0xffec8b)),
            ("red", "accent3", Color::from_rgb(0xff0000)),
            ("1", "accent3", Color::from_rgb(0x7fc97f)),
            ("/blues9/9", "", Color::from_rgb(0x08306b)),
            ("transparent", "", TRANSPARENT),
        ] {
            // when
            let color = parse_color(text, scheme);
            // then
            assert_eq!(color, Some(expected), "{text} in {scheme:?}");
        }
        for unknown in ["", "#12", "nocolour", "/blues9/10", "1 2"] {
            assert_eq!(parse_color(unknown, ""), None, "{unknown}");
        }
    }

    #[test]
    fn should_draw_unknown_colours_black_and_say_so() {
        // given
        let notes = Notes::default();
        // when
        let color = read_color("nope", "", &notes);
        // then
        assert_eq!(color, Color::BLACK);
        assert_eq!(notes.into_messages(), ["\"nope\" is not a known colour"]);
    }
}
