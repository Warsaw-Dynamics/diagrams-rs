//! How the shapes of an SVG picture are painted: colours, lines and fonts.
use crate::picture::property;
use roxmltree::Node;
use serde::{Deserialize, Serialize};

/// Paint in a form that two pictures share. Parts that nobody sees are `none`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Look {
    pub fill: String,
    /// Colour, width and dashes.
    pub stroke: String,
    /// Weight, slant, decoration and kind of the letters of a text; joined texts have several.
    pub font: String,
    /// Painted more than once, which gives it no single place among the others.
    #[serde(default)]
    pub is_repeated: bool,
}

pub fn read(node: Node<'_, '_>) -> Look {
    let is_text = node.tag_name().name() == "text";
    let is_line = node.tag_name().name() == "line";
    Look {
        fill: if is_line {
            "none".into()
        } else {
            read_paint(node, "fill")
        },
        stroke: if is_text {
            "none".into()
        } else {
            read_stroke(node)
        },
        font: if is_text {
            read_font(node)
        } else {
            String::new()
        },
        is_repeated: false,
    }
}

impl Look {
    /// The look of a shape painted over the same shape in another look.
    pub fn over(self, below: Self) -> Self {
        let choose = |over: String, below: String| if over == "none" { below } else { over };
        Self {
            fill: choose(self.fill, below.fill),
            stroke: choose(self.stroke, below.stroke),
            font: self.font,
            is_repeated: true,
        }
    }

    /// The look of two texts as one.
    pub fn join(self, next: Self) -> Self {
        let ends_alike = |all: &str, next: &str| all.rsplit(" then ").next() == Some(next);
        if ends_alike(&self.fill, &next.fill) && ends_alike(&self.font, &next.font) {
            return self;
        }
        let join = |one: String, other: String| format!("{one} then {other}");
        Self {
            fill: join(self.fill, next.fill),
            stroke: self.stroke,
            font: join(self.font, next.font),
            is_repeated: false,
        }
    }

    /// Without the paint inside, which a line has none of.
    pub fn unfilled(self) -> Self {
        Self {
            fill: "none".into(),
            ..self
        }
    }
}

fn read_stroke(node: Node<'_, '_>) -> String {
    let color = read_paint(node, "stroke");
    let width: f64 = property(node, "stroke-width")
        .and_then(|width| width.trim_end_matches("px").parse().ok())
        .unwrap_or(1.);
    if color == "none" || width == 0. {
        return "none".into();
    }
    let dashes = property(node, "stroke-dasharray")
        .filter(|dashes| *dashes != "none")
        .unwrap_or_default();
    let dashes: Vec<String> = dashes
        .split([',', ' '])
        .filter_map(|dash| dash.trim().parse::<f64>().ok())
        .map(|dash| format!("{:.2}", dash))
        .collect();
    format!("{color} {:.2} {}", width, dashes.join(","))
        .trim_end()
        .to_owned()
}

fn read_font(node: Node<'_, '_>) -> String {
    let weight = match property(node, "font-weight").unwrap_or("400") {
        "normal" | "400" => "",
        "bold" | "700" => " bold",
        _ => " other weight",
    };
    let slant = if property(node, "font-style").is_some_and(|style| style != "normal") {
        " italic"
    } else {
        ""
    };
    let decoration = property(node, "text-decoration").unwrap_or("none");
    let decoration = if decoration.contains("wavy") || decoration == "none" {
        String::new()
    } else {
        format!(" {decoration}")
    };
    format!("{}{weight}{slant}{decoration}", read_family(node))
}

/// Only the kind of the letters: the fonts that stand in for missing ones differ.
fn read_family(node: Node<'_, '_>) -> &'static str {
    let families = property(node, "font-family")
        .unwrap_or_default()
        .to_ascii_lowercase();
    let first = families
        .split(',')
        .next()
        .unwrap_or_default()
        .trim()
        .trim_matches(['"', '\'']);
    if first.contains("mono") || first.contains("courier") {
        return "mono";
    }
    if first.contains("serif") && !first.contains("sans") || first.contains("times") {
        return "serif";
    }
    "sans"
}

fn read_paint(node: Node<'_, '_>, role: &str) -> String {
    let default = if role == "fill" { "black" } else { "none" };
    let paint = property(node, role).unwrap_or(default);
    if let Some(name) = paint
        .strip_prefix("url(#")
        .and_then(|rest| rest.strip_suffix(')'))
    {
        return read_gradient(node, name);
    }
    let opacity: f64 = [&format!("{role}-opacity"), "opacity"]
        .iter()
        .filter_map(|name| property(node, name)?.parse::<f64>().ok())
        .product();
    describe_color(paint, opacity)
}

fn read_gradient(node: Node<'_, '_>, name: &str) -> String {
    let mut all = node.document().descendants();
    let Some(gradient) = all.find(|node| {
        node.tag_name().name() == "linearGradient" && node.attribute("id") == Some(name)
    }) else {
        return format!("unknown {name}");
    };
    let stops = gradient
        .children()
        .filter(|stop| stop.tag_name().name() == "stop");
    let stops =
        stops.map(|stop| describe_color(property(stop, "stop-color").unwrap_or("black"), 1.));
    let end = |name: &str| {
        gradient
            .attribute(name)
            .and_then(|value| value.trim_end_matches('%').parse::<f64>().ok())
            .unwrap_or(0.)
    };
    let direction = |from: f64, to: f64| {
        if (from - to).abs() < 0.01 {
            '='
        } else if from < to {
            '+'
        } else {
            '-'
        }
    };
    let directions = [
        direction(end("x1"), end("x2")),
        direction(end("y1"), end("y2")),
    ];
    format!(
        "gradient {} {}",
        directions.iter().collect::<String>(),
        stops.collect::<Vec<_>>().join(" ")
    )
}

/// `#rrggbbaa`, without the alpha of opaque colours, and `none` for what is clear.
pub fn describe_color(text: &str, opacity: f64) -> String {
    let digits = match text.strip_prefix('#') {
        Some(digits) if digits.len() == 3 => {
            digits.chars().flat_map(|digit| [digit, digit]).collect()
        }
        Some(digits) => digits.to_ascii_lowercase(),
        None => match text.to_ascii_lowercase().as_str() {
            "black" => "000000".into(),
            "white" => "ffffff".into(),
            "red" => "ff0000".into(),
            "none" | "transparent" => return "none".into(),
            _ => return text.into(),
        },
    };
    let digits = digits.to_ascii_lowercase();
    let (color, alpha) = digits.split_at_checked(6).unwrap_or((&digits, ""));
    let alpha = u8::from_str_radix(alpha, 16).unwrap_or(255);
    match (f64::from(alpha) * opacity).round() as u8 {
        0 => "none".into(),
        255 => format!("#{color}"),
        alpha => format!("#{color}{alpha:02x}"),
    }
}
