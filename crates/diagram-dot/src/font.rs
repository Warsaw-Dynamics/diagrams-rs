//! Fonts from the names and marks that a layout keeps.

use crate::scene::Font;
use graphviz_layout::TextFont;

const DEFAULT_SIZE: f64 = 14.;
const NORMAL: u16 = 400;

pub(super) fn read_font(font: &TextFont) -> Font {
    let name = font.name.as_ref().map_or("", |name| name.as_str());
    let size = if font.size > 0. {
        font.size
    } else {
        DEFAULT_SIZE
    };
    let plain = parse_font(if name.is_empty() { "Times-Roman" } else { name }, size);
    Font {
        weight: if font.is_bold() {
            plain.weight.max(700)
        } else {
            plain.weight
        },
        italic: plain.italic || font.is_italic(),
        ..plain
    }
}

/// Reads PostScript names such as "Helvetica-BoldOblique" and lists such as "Fira Sans Bold, Arial".
fn parse_font(names: &str, size: f64) -> Font {
    let faces: Vec<Face> = names.split(',').map(parse_face).collect();
    // "Arial, Bold" names one family and its style
    let styled = faces
        .iter()
        .enumerate()
        .filter(|(index, face)| *index == 0 || face.family.is_empty());
    let styled = styled.map(|(_, face)| face);
    let is_italic = styled.clone().any(|face| face.is_italic);
    let mut families: Vec<String> = Vec::new();
    let named = faces.iter().map(|face| face.family.as_str());
    let fallbacks = fallbacks(names);
    for family in named.chain(fallbacks.iter().copied()) {
        if !family.is_empty() && !families.iter().any(|known| known == family) {
            families.push(family.to_owned());
        }
    }
    Font {
        families: families.into(),
        size,
        weight: styled
            .map(|face| face.weight)
            .find(|weight| *weight != NORMAL)
            .unwrap_or(NORMAL),
        italic: is_italic,
    }
}

struct Face {
    family: String,
    weight: u16,
    is_italic: bool,
}

fn parse_face(name: &str) -> Face {
    let mut family = name.trim();
    let (mut weight, mut is_italic) = (NORMAL, false);
    while let Some((shorter, suffix)) = split_suffix(family) {
        match suffix {
            "bold" => weight = 700,
            "demi" => weight = 600,
            "light" => weight = 300,
            "medium" => weight = 500,
            "italic" | "oblique" => is_italic = true,
            _ => {}
        }
        family = shorter;
    }
    Face {
        family: family.to_owned(),
        weight,
        is_italic,
    }
}

/// Splits off a word about style at the end.
fn split_suffix(name: &str) -> Option<(&str, &'static str)> {
    const SUFFIXES: [&str; 10] = [
        "bold", "italic", "oblique", "roman", "regular", "light", "medium", "normal", "book",
        "demi",
    ];
    let suffix = SUFFIXES.into_iter().find(|suffix| {
        let start = name.len().checked_sub(suffix.len());
        let tail = start.and_then(|start| name.get(start..));
        tail.is_some_and(|tail| tail.eq_ignore_ascii_case(suffix))
    })?;
    let shorter = name[..name.len() - suffix.len()].trim_end_matches([' ', '-']);
    let is_word = shorter.is_empty()
        || shorter.len() + suffix.len() < name.len()
        || SUFFIXES
            .iter()
            .any(|other| shorter.to_ascii_lowercase().ends_with(other));
    is_word.then_some((shorter, suffix))
}

fn fallbacks(names: &str) -> &'static [&'static str] {
    let names = names.to_ascii_lowercase();
    let has = |words: &[&str]| words.iter().any(|word| names.contains(word));
    if has(&[
        "mono", "courier", "consolas", "menlo", "terminal", "fixed", "code",
    ]) {
        return &["Courier New", "monospace"];
    }
    if has(&[
        "sans",
        "arial",
        "helvetica",
        "verdana",
        "calibri",
        "ubuntu",
        "roboto",
        "tahoma",
    ]) {
        return &["Arial", "sans-serif"];
    }
    if has(&[
        "times", "serif", "georgia", "garamond", "palatino", "roman", "bookman",
    ]) {
        return &["Times New Roman", "serif"];
    }
    &["sans-serif"]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_read_families_and_styles_from_font_names() {
        for (name, family, weight, is_italic) in [
            ("Times-Roman", "Times", 400, false),
            ("Helvetica-BoldOblique", "Helvetica", 700, true),
            ("Courier", "Courier", 400, false),
            ("DejaVu Sans Bold, Arial", "DejaVu Sans", 700, false),
            ("Arial, Bold", "Arial", 700, false),
            ("AvantGarde-BookOblique", "AvantGarde", 400, true),
            ("bold", "sans-serif", 700, false),
            (
                "New Century Schoolbook",
                "New Century Schoolbook",
                400,
                false,
            ),
            ("Żółw", "Żółw", 400, false),
        ] {
            // when
            let font = parse_font(name, 10.);
            // then
            assert_eq!(font.families[0], family, "{name}");
            assert_eq!((font.weight, font.italic), (weight, is_italic), "{name}");
        }
    }
}
