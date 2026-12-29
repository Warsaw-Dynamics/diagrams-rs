//! The properties of a style, checked and typed. Names follow PlantUML MIT's PName.
//! Copyright 2009-2024 Arnaud Roques.
use super::color::{ColorScheme, parse, parse_brush};
use crate::scene::{Brush, Color};
use std::sync::Arc;

/// Lengths clockwise from the top.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Edges {
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
    pub left: f64,
}

#[derive(Hash, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Alignment {
    Left,
    Center,
    Right,
}

/// One declaration, ready to apply.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Setting {
    Background(Brush),
    LineColor(Color),
    LineThickness(f64),
    /// Empty is a solid line.
    LineStyle(Arc<[f64]>),
    HeadColor(Color),
    FontName(Arc<str>),
    FontSize(u16),
    FontWeight(u16),
    FontSlant(Slant),
    FontColor(Color),
    HyperlinkColor(Color),
    HyperlinkThickness(f64),
    RoundCorner(f64),
    DiagonalCorner(f64),
    Shadowing(f64),
    Padding(Edges),
    Margin(Edges),
    MaximumWidth(f64),
    MinimumWidth(f64),
    Align(Alignment),
    ShowStereotype(Shown),
    MarkerColor(Color),
    MarkerShape(MarkerShape),
    MarkerSize(f64),
    BarWidth(f64),
}

/// How the points and bars of a chart look; `None` where no rule says.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Marks {
    pub color: Option<Color>,
    pub shape: Option<MarkerShape>,
    pub size: Option<f64>,
    /// The part of its category that a bar fills.
    pub bar_width: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MarkerShape {
    Circle,
    Square,
    Triangle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Slant {
    Upright,
    Italic,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shown {
    Yes,
    No,
}

/// Why a declaration was left out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Rejection {
    UnknownProperty,
    BadValue,
    /// A property PlantUML has and this engine does not draw.
    NotDrawn,
}

const LARGEST_LENGTH: f64 = 4096.;

/// The settings behind one `Name value` declaration.
pub(crate) fn read(
    name: &str,
    value: &str,
    scheme: ColorScheme,
) -> Result<Vec<Setting>, Rejection> {
    let value = unquote(value.trim());
    let color = || parse(value, scheme).ok_or(Rejection::BadValue);
    let one = |setting| Ok(vec![setting]);
    match clean(name).as_str() {
        "backgroundcolor" => one(Setting::Background(
            parse_brush(value, scheme).ok_or(Rejection::BadValue)?,
        )),
        "linecolor" | "bordercolor" => one(Setting::LineColor(read_line_color(value, scheme)?)),
        "headcolor" => one(Setting::HeadColor(color()?)),
        "fontcolor" => one(Setting::FontColor(color()?)),
        "hyperlinkcolor" => one(Setting::HyperlinkColor(color()?)),
        "linethickness" | "borderthickness" => one(Setting::LineThickness(read_length(value)?)),
        "hyperlinkunderlinethickness" => one(Setting::HyperlinkThickness(read_length(value)?)),
        "roundcorner" | "borderroundcorner" => one(Setting::RoundCorner(read_length(value)?)),
        "diagonalcorner" => one(Setting::DiagonalCorner(read_length(value)?)),
        "shadowing" => one(Setting::Shadowing(read_shadow(value)?)),
        "maximumwidth" => one(Setting::MaximumWidth(read_length(value)?)),
        "minimumwidth" => one(Setting::MinimumWidth(read_length(value)?)),
        "linestyle" => one(Setting::LineStyle(read_dashes(value)?)),
        "fontname" => one(Setting::FontName(read_family(value)?)),
        "fontsize" => one(Setting::FontSize(read_font_size(value)?)),
        "fontweight" => one(Setting::FontWeight(read_weight(value)?)),
        "fontstyle" => Ok(read_font_style(value)),
        "padding" => one(Setting::Padding(read_edges(value)?)),
        "margin" => one(Setting::Margin(read_edges(value)?)),
        "horizontalalignment" => one(Setting::Align(read_alignment(value)?)),
        "showstereotype" => one(Setting::ShowStereotype(read_switch(value)?)),
        "markercolor" => one(Setting::MarkerColor(color()?)),
        "markersize" => one(Setting::MarkerSize(read_length(value)?)),
        "markershape" => one(Setting::MarkerShape(
            MarkerShape::find(value).ok_or(Rejection::BadValue)?,
        )),
        "barwidth" => match read_length(value)? {
            share if share > 0. && share <= 1. => one(Setting::BarWidth(share)),
            _ => Err(Rejection::BadValue),
        },
        "exportedname" | "image" | "imageposition" | "hyperlinkunderlinestyle" | "width" => {
            Err(Rejection::NotDrawn)
        }
        _ => Err(Rejection::UnknownProperty),
    }
}

impl MarkerShape {
    pub fn find(name: &str) -> Option<Self> {
        match name.to_ascii_lowercase().as_str() {
            "circle" => Some(Self::Circle),
            "square" => Some(Self::Square),
            "triangle" => Some(Self::Triangle),
            _ => None,
        }
    }
}

/// Lower case without the separators PlantUML ignores in names.
pub(super) fn clean(name: &str) -> String {
    name.chars()
        .filter(|ch| !matches!(ch, '_' | '-' | '.'))
        .flat_map(char::to_lowercase)
        .collect()
}

fn unquote(value: &str) -> &str {
    value
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
        .unwrap_or(value)
}

/// A gradient has no meaning on an outline, so its first colour is used.
fn read_line_color(value: &str, scheme: ColorScheme) -> Result<Color, Rejection> {
    match parse_brush(value, scheme) {
        Some(Brush::Solid(color)) => Ok(color),
        Some(Brush::Linear(gradient)) => Ok(gradient.stops[0].color),
        None => Err(Rejection::BadValue),
    }
}

fn read_length(value: &str) -> Result<f64, Rejection> {
    let digits = value.trim_end_matches("px").trim();
    match digits.parse::<f64>() {
        Ok(length) if (0. ..=LARGEST_LENGTH).contains(&length) => Ok(length),
        _ => Err(Rejection::BadValue),
    }
}

fn read_shadow(value: &str) -> Result<f64, Rejection> {
    match read_switch(value) {
        Ok(Shown::Yes) => Ok(3.),
        Ok(Shown::No) => Ok(0.),
        Err(_) => read_length(value),
    }
}

fn read_switch(value: &str) -> Result<Shown, Rejection> {
    match value.to_ascii_lowercase().as_str() {
        "true" | "yes" => Ok(Shown::Yes),
        "false" | "no" => Ok(Shown::No),
        _ => Err(Rejection::BadValue),
    }
}

fn read_dashes(value: &str) -> Result<Arc<[f64]>, Rejection> {
    match value.to_ascii_lowercase().as_str() {
        "solid" => return Ok(Arc::from([])),
        "dashed" => return Ok(Arc::from([7., 7.])),
        "dotted" => return Ok(Arc::from([1., 3.])),
        _ => {}
    }
    let lengths = value
        .split(['-', ';', ',', ' '])
        .filter(|part| !part.trim().is_empty())
        .map(|part| read_length(part.trim()))
        .collect::<Result<Vec<_>, _>>()?;
    match lengths.as_slice() {
        [] => Err(Rejection::BadValue),
        [0.] | [0., ..] => Ok(Arc::from([])),
        [dash] => Ok(Arc::from([*dash, *dash])),
        [dash, gap, ..] => Ok(Arc::from([*dash, *gap])),
    }
}

fn read_family(value: &str) -> Result<Arc<str>, Rejection> {
    let printable = value
        .chars()
        .all(|ch| ch.is_alphanumeric() || matches!(ch, ' ' | '-' | '_' | ',' | '.' | '+'));
    if printable && value.len() <= 128 && value.chars().any(char::is_alphanumeric) {
        return Ok(value.into());
    }
    Err(Rejection::BadValue)
}

fn read_font_size(value: &str) -> Result<u16, Rejection> {
    match value.trim_end_matches("px").trim().parse::<f64>() {
        Ok(size) if (1. ..=512.).contains(&size) => Ok(size.round().clamp(4., 128.) as u16),
        _ => Err(Rejection::BadValue),
    }
}

fn read_weight(value: &str) -> Result<u16, Rejection> {
    match value.to_ascii_lowercase().as_str() {
        "normal" | "plain" => Ok(400),
        "bold" => Ok(700),
        digits => match digits.parse::<u16>() {
            Ok(weight @ 1..=1000) => Ok(weight),
            _ => Err(Rejection::BadValue),
        },
    }
}

/// Any mix of `bold` and `italic`; every other word means plain, as in PlantUML.
fn read_font_style(value: &str) -> Vec<Setting> {
    let lower = value.to_ascii_lowercase();
    let weight = if lower.contains("bold") { 700 } else { 400 };
    let slant = if lower.contains("italic") {
        Slant::Italic
    } else {
        Slant::Upright
    };
    vec![Setting::FontWeight(weight), Setting::FontSlant(slant)]
}

fn read_edges(value: &str) -> Result<Edges, Rejection> {
    let lengths = value
        .split([' ', '\t', ','])
        .filter(|part| !part.is_empty())
        .map(read_length)
        .collect::<Result<Vec<_>, _>>()?;
    let (top, right, bottom, left) = match lengths.as_slice() {
        [all] => (*all, *all, *all, *all),
        [vertical, horizontal] => (*vertical, *horizontal, *vertical, *horizontal),
        [top, horizontal, bottom] => (*top, *horizontal, *bottom, *horizontal),
        [top, right, bottom, left] => (*top, *right, *bottom, *left),
        _ => return Err(Rejection::BadValue),
    };
    Ok(Edges {
        top,
        right,
        bottom,
        left,
    })
}

fn read_alignment(value: &str) -> Result<Alignment, Rejection> {
    // `right:right` and `first:left` name a side per message direction; the last part decides.
    match value.rsplit(':').next().unwrap_or(value).trim() {
        word if word.eq_ignore_ascii_case("left") => Ok(Alignment::Left),
        word if word.eq_ignore_ascii_case("center") => Ok(Alignment::Center),
        word if word.eq_ignore_ascii_case("right") => Ok(Alignment::Right),
        _ => Err(Rejection::BadValue),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn light(name: &str, value: &str) -> Result<Vec<Setting>, Rejection> {
        read(name, value, ColorScheme::Light)
    }

    #[test]
    fn should_type_every_kind_of_value() {
        let edges = Edges {
            top: 1.,
            right: 2.,
            bottom: 1.,
            left: 2.,
        };
        for (name, value, expected) in [
            (
                "LineColor",
                "red",
                Setting::LineColor(Color::from_rgb(0xff0000)),
            ),
            ("line-thickness", "1.5", Setting::LineThickness(1.5)),
            ("Shadowing", "true", Setting::Shadowing(3.)),
            ("LineStyle", "5-3", Setting::LineStyle(Arc::from([5., 3.]))),
            ("LineStyle", "4", Setting::LineStyle(Arc::from([4., 4.]))),
            ("Margin", "1 2", Setting::Margin(edges)),
            (
                "FontName",
                "\"DejaVu Sans\"",
                Setting::FontName("DejaVu Sans".into()),
            ),
            (
                "HorizontalAlignment",
                "Center",
                Setting::Align(Alignment::Center),
            ),
        ] {
            // given
            let declaration = (name, value);
            // when
            let settings = light(declaration.0, declaration.1);
            // then
            assert_eq!(settings, Ok(vec![expected]), "{name} {value}");
        }
    }

    #[test]
    fn should_tell_unknown_names_from_bad_values() {
        // given
        let cases = [
            ("Colour", "red", Rejection::UnknownProperty),
            ("FontSize", "huge", Rejection::BadValue),
            ("LineThickness", "-1", Rejection::BadValue),
            ("ExportedName", "x", Rejection::NotDrawn),
        ];
        // when
        let rejected = cases.map(|(name, value, _)| light(name, value));
        // then
        assert_eq!(rejected, cases.map(|(_, _, reason)| Err(reason)));
    }
}
