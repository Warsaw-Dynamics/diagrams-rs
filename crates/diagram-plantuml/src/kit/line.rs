//! The look of an arrow or a box, as written in a statement.
use crate::{scene::Color, style::Style};
use std::sync::Arc;

/// The look of an arrow: its colour and its line style.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Link<'i> {
    pub color: Option<&'i str>,
    pub line: Option<LineLook>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LineLook {
    Bold,
    Dashed,
    Dotted,
    Hidden,
}

impl LineLook {
    fn find(name: &str) -> Option<Self> {
        match name.to_ascii_lowercase().as_str() {
            "bold" => Some(Self::Bold),
            "dashed" => Some(Self::Dashed),
            "dotted" => Some(Self::Dotted),
            "hidden" => Some(Self::Hidden),
            _ => None,
        }
    }
}

/// Reads what stands inside an arrow's brackets, such as `#blue,dashed`.
pub(crate) fn read_link(style: &str) -> Link<'_> {
    let parts = style.split([',', ';']).map(str::trim);
    let parts = parts.filter(|part| !matches!(*part, "" | "plain"));
    parts.fold(Link::default(), |link, part| match LineLook::find(part) {
        Some(line) => Link {
            line: Some(line),
            ..link
        },
        None => Link {
            color: Some(part),
            ..link
        },
    })
}

/// `base` with another line.
pub(crate) fn restyle(base: &Style, color: Option<Color>, line: Option<LineLook>) -> Style {
    let (line_style, line_thickness) = match line {
        Some(LineLook::Bold) => (base.line_style.clone(), 2.),
        Some(LineLook::Dashed) => (Arc::from([7., 7.]), base.line_thickness),
        Some(LineLook::Dotted) => (Arc::from([1., 3.]), base.line_thickness),
        Some(LineLook::Hidden) => (base.line_style.clone(), 0.),
        None => (base.line_style.clone(), base.line_thickness),
    };
    Style {
        line_color: color.unwrap_or(base.line_color),
        line_style,
        line_thickness,
        ..base.clone()
    }
}

/// The parts of `#gold;line:red;line.dashed;text:blue`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Paint<'i> {
    pub back: Option<&'i str>,
    pub line: Option<&'i str>,
    pub text: Option<&'i str>,
    pub look: Option<LineLook>,
}

pub(crate) fn read_paint(text: &str) -> Paint<'_> {
    let parts = text.trim_start_matches('#').split(';');
    parts.fold(Paint::default(), |paint, part| {
        let (key, value) = part.split_once(':').unwrap_or((part, ""));
        let value = Some(value).filter(|value| !value.is_empty());
        match (key.trim(), value) {
            ("back" | "header", Some(_)) => Paint {
                back: value,
                ..paint
            },
            ("text", _) => Paint {
                text: value,
                ..paint
            },
            (key, _) if key.starts_with("line") => Paint {
                line: value.or(paint.line),
                look: key.strip_prefix("line.").map_or(paint.look, LineLook::find),
                ..paint
            },
            ("", _) | ("shadowing", _) => paint,
            _ => Paint {
                back: Some(part),
                ..paint
            },
        }
    })
}

/// How long the colours at the start of `text` are, such as `#gold;line:red` in
/// `#gold;line:red: words`; 0 when there are none.
pub(crate) fn paint_length(text: &str) -> usize {
    const KEYS: [&str; 8] = [
        "text",
        "back",
        "header",
        "line",
        "line.dashed",
        "line.dotted",
        "line.bold",
        "shadowing",
    ];
    if !text.starts_with('#') {
        return 0;
    }
    let word = |from: usize| {
        let is_part = |ch: char| ch.is_alphanumeric() || "_.$#?".contains(ch);
        let end = |from: usize| {
            let rest = &text[from..];
            from + rest.find(|ch: char| !is_part(ch)).unwrap_or(rest.len())
        };
        let first = end(from);
        // `red-blue` is a gradient.
        let goes_on = text[first..].starts_with(['-', '|', '/', '\\'])
            && text[first + 1..].starts_with(is_part);
        if goes_on { end(first + 1) } else { first }
    };
    let mut at = 1;
    loop {
        let end = word(at);
        let is_key = KEYS.contains(&&text[at..end]) && text[end..].starts_with(':');
        let end = if is_key { word(end + 1) } else { end };
        let next = text[end..].strip_prefix(';');
        if !next.is_some_and(|next| next.starts_with(|ch: char| ch.is_alphanumeric())) {
            return if end > 1 { end } else { 0 };
        }
        at = end + 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_read_the_colours_of_a_box() {
        // given
        let text = "#Gold;line:DimGrey;line.dashed;text:blue: caption";
        // when
        let length = paint_length(text);
        let paint = read_paint(&text[..length]);
        // then
        assert_eq!(&text[length..], ": caption");
        assert_eq!(paint.back, Some("Gold"));
        assert_eq!(paint.line, Some("DimGrey"));
        assert_eq!(paint.text, Some("blue"));
        assert_eq!(paint.look, Some(LineLook::Dashed));
    }

    #[test]
    fn should_stop_where_the_colours_end() {
        for (text, length) in [
            ("#red", 4),
            ("#red:x", 4),
            ("#line:red;back:blue x", 19),
            ("#red-blue y", 9),
            ("#", 0),
            ("red", 0),
        ] {
            // when
            let found = paint_length(text);
            // then
            assert_eq!(found, length, "{text}");
        }
    }
}
