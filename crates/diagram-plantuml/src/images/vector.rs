//! SVG documents from a diagram's source. Hosts draw them with general SVG painters, so only plain drawings pass.
//! Based on PlantUML MIT CommandSpriteSvg and others. Copyright 2009-2024 Arnaud Roques.
use super::{Picture, Refusal};
use crate::scene::{Color, ImageFormat};

const DEEPEST: usize = 32;
const NAMESPACE: &str = "http://www.w3.org/2000/svg";
/// Elements that neither load anything nor repeat others.
const HARMLESS: [&str; 19] = [
    "svg",
    "g",
    "path",
    "rect",
    "circle",
    "ellipse",
    "line",
    "polyline",
    "polygon",
    "defs",
    "linearGradient",
    "radialGradient",
    "stop",
    "title",
    "desc",
    "metadata",
    "style",
    "text",
    "tspan",
];

pub(super) fn read(text: &str, ink: Color) -> Result<Picture, Refusal> {
    let start = find_root(text).ok_or("it is no SVG document")?;
    let text = &text[start..];
    check_references(text)?;
    check_elements(text)?;
    let end = find_tag_end(text).ok_or("it is no SVG document")?;
    let (root, content) = text.split_at(end);
    let size = read_size(root).ok_or("it has no size")?;
    let document = dress(root, ink) + content;
    Picture::new(size, ImageFormat::Svg, document.into_bytes())
}

fn find_root(text: &str) -> Option<usize> {
    let start = text.find("<svg")?;
    let is_name_over = text[start + 4..].starts_with([' ', '\t', '\n', '>', '/']);
    is_name_over.then_some(start)
}

/// The root tag with what PlantUML lets authors leave out.
fn dress(root: &str, ink: Color) -> String {
    let namespace = match read_attribute(root, "xmlns") {
        Some(_) => String::new(),
        None => format!(" xmlns=\"{NAMESPACE}\""),
    };
    let fill = match read_attribute(root, "fill") {
        Some(_) => String::new(),
        None => format!(
            " fill=\"#{:02x}{:02x}{:02x}\"",
            ink.red, ink.green, ink.blue
        ),
    };
    format!("<svg{namespace}{fill}{}", &root[4..])
}

fn read_size(root: &str) -> Option<(f64, f64)> {
    let length = |name| {
        let value = read_attribute(root, name)?.trim();
        let end = value
            .find(|ch: char| !ch.is_ascii_digit())
            .unwrap_or(value.len());
        value[..end].parse::<f64>().ok()
    };
    read_view(root).or_else(|| length("width").zip(length("height")))
}

/// The size of the `viewBox` in whole pixels.
fn read_view(root: &str) -> Option<(f64, f64)> {
    let numbers: Vec<f64> = read_attribute(root, "viewBox")?
        .split([' ', ','])
        .filter(|part| !part.is_empty())
        .map(|part| part.parse().ok())
        .collect::<Option<_>>()?;
    match numbers[..] {
        [_, _, width, height] => Some((width.ceil(), height.ceil())),
        _ => None,
    }
}

fn read_attribute<'t>(tag: &'t str, name: &str) -> Option<&'t str> {
    tag.match_indices(name).find_map(|(start, _)| {
        let is_start = tag[..start].ends_with(|ch: char| ch.is_whitespace());
        let value = tag[start + name.len()..].trim_start().strip_prefix('=')?;
        let value = value.trim_start();
        let quote = value.chars().next().filter(|ch| matches!(ch, '"' | '\''))?;
        is_start.then(|| value[1..].split(quote).next()).flatten()
    })
}

/// Refuses addresses of anything outside the document.
fn check_references(text: &str) -> Result<(), Refusal> {
    let lower = text.to_ascii_lowercase();
    let is_inside = |(start, _): (usize, &str)| {
        let target = lower[start + 4..].trim_start_matches([' ', '"', '\'']);
        target.starts_with('#')
    };
    // A backslash or an entity could hide a word from this check.
    let has_link = ["href", "@", "\\", "&#", "<!doctype", "<!entity"]
        .iter()
        .any(|word| lower.contains(word));
    if has_link || !lower.match_indices("url(").all(is_inside) {
        return Err("it refers to something else");
    }
    Ok(())
}

fn check_elements(text: &str) -> Result<(), Refusal> {
    let mut depth = 0usize;
    let mut rest = text;
    while let Some(start) = rest.find('<') {
        rest = &rest[start..];
        if let Some(comment) = rest.strip_prefix("<!--") {
            let end = comment.find("-->").ok_or("it is no SVG document")?;
            rest = &comment[end + 3..];
            continue;
        }
        let end = find_tag_end(rest).ok_or("it is no SVG document")?;
        let tag = &rest[1..end];
        rest = &rest[end..];
        if tag.starts_with('/') {
            depth = depth.saturating_sub(1);
            continue;
        }
        // A prefix, as in `svg:filter`, is part of the name.
        let name_end = tag.find(|ch: char| ch.is_whitespace() || ch == '/');
        if !HARMLESS.contains(&&tag[..name_end.unwrap_or(tag.len())]) {
            return Err("it is more than a plain drawing");
        }
        depth += usize::from(!tag.ends_with('/'));
        if depth > DEEPEST {
            return Err("it is nested too deep");
        }
    }
    Ok(())
}

/// Where the `>` stands that ends the tag at the start of `text`.
fn find_tag_end(text: &str) -> Option<usize> {
    let mut quote = None;
    for (place, ch) in text.char_indices() {
        match (quote, ch) {
            (None, '>') => return Some(place),
            (None, '"' | '\'') => quote = Some(ch),
            (Some(open), _) if open == ch => quote = None,
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_complete_a_plain_drawing() {
        // given
        let text = "<svg viewBox=\"0 0 20 10\"><path d=\"M0 0h9\"/></svg>";
        // when
        let picture = read(text, Color::from_rgb(0x102030)).unwrap();
        // then
        assert_eq!((picture.width, picture.height), (20., 10.));
        assert_eq!(
            String::from_utf8(picture.bytes).unwrap(),
            "<svg xmlns=\"http://www.w3.org/2000/svg\" fill=\"#102030\" viewBox=\"0 0 20 10\"><path d=\"M0 0h9\"/></svg>"
        );
    }

    #[test]
    fn should_refuse_drawings_that_load_repeat_or_nest() {
        // given
        let deep = "<g>".repeat(DEEPEST + 1);
        for content in [
            "<image href=\"file:///etc/passwd\"/>",
            "<use xlink:href=\"#a\"/>",
            "<script>x</script>",
            "<path fill=\"url(https://example.test/a)\"/>",
            "<style>@import 'x';</style>",
            "<foreignObject/>",
            "<svg:filter id=\"a\"/>",
            "<!DOCTYPE x>",
            "<path d=\"",
            &deep,
        ] {
            let text = format!("<svg width=\"1\" height=\"1\">{content}</svg>");
            // when
            let picture = read(&text, Color::BLACK);
            // then
            assert!(picture.is_err(), "{content}");
        }
    }

    #[test]
    fn should_refuse_sizes_that_make_no_sense() {
        // given
        for size in [
            "",
            "width=\"1000000000\" height=\"1\"",
            "viewBox=\"0 0 -1 5\"",
            "width=\"NaN\" height=\"1\"",
        ] {
            // when
            let picture = read(&format!("<svg {size}></svg>"), Color::BLACK);
            // then
            assert!(picture.is_err(), "{size}");
        }
    }
}
