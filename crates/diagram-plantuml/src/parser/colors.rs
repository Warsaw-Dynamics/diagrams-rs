//! Colours, links and stereotypes as elements of any family carry them.
use crate::{
    scene::Brush,
    sequence::model::Stereotype,
    style::{
        Color,
        color::{self, ColorScheme},
    },
};

/// `#name`, a gradient, or the background of `#back;line:red;text:blue`.
pub(crate) fn read_brush(text: &str) -> Option<Brush> {
    let first = text.split(';').next().unwrap_or(text);
    let first = first.trim_start_matches('#');
    let name = match first.split_once(':') {
        Some(("back", name)) => name,
        Some((key, _)) if !key.starts_with('?') => return None,
        _ => first,
    };
    color::parse_brush(name, ColorScheme::Light)
}

/// The first colour of a gradient stands for all of it.
pub(crate) fn read_color(text: &str) -> Option<Color> {
    read_brush(text).map(|brush| match brush {
        Brush::Solid(color) => color.into(),
        Brush::Linear(gradient) => gradient.stops[0].color.into(),
    })
}

/// The address in `address{tooltip} label`.
pub(crate) fn read_link(text: &str) -> Option<String> {
    let text = text.trim();
    let address = match text.strip_prefix('"') {
        Some(rest) => rest.split('"').next(),
        None => text.split([' ', '{']).next(),
    };
    address
        .filter(|address| !address.is_empty())
        .map(str::to_owned)
}

/// The content of `<<...>>`; several may stand together as `a>><<b`.
pub(crate) fn read_stereotype(text: &str) -> Stereotype {
    let spotted = text
        .trim_start()
        .strip_prefix('(')
        .and_then(|rest| rest.split_once(')'));
    let (spot, names) = match spotted {
        Some((spot, names)) => (read_spot(spot), names),
        None => (None, text),
    };
    let names = names
        .split(">>")
        .map(|name| name.trim_start().strip_prefix("<<").unwrap_or(name));
    Stereotype {
        names: names
            .filter(|name| !name.trim().is_empty())
            .map(str::to_owned)
            .collect(),
        spot,
    }
}

fn read_spot(text: &str) -> Option<(char, Color)> {
    let (letter, color) = text.split_once(',').unwrap_or((text, "#ADD1B2"));
    let letter = letter.trim().chars().next()?;
    Some((letter, read_color(color.trim()).unwrap_or(Color(0xadd1b2))))
}
