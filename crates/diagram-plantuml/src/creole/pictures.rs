//! Open Iconic icons (MIT, see the data file) and the names of Unicode emoji.
use crate::scene::{Path, Point, Segment, Style};

const ICONS: &str = include_str!("openiconic.txt");
const EMOJI: &str = include_str!("emoji.txt");

/// The side of the square every icon is drawn in.
pub(crate) const ICON_SIZE: f64 = 8.;

/// The icon called `name`, `scale` times its natural size, with its corner at the origin.
pub(crate) fn find_icon(name: &str, scale: f64, style: Style) -> Option<Path> {
    let data = ICONS.lines().find_map(|line| {
        line.split_once('|')
            .filter(|(known, _)| *known == name)
            .map(|(_, data)| data)
    })?;
    Some(Path {
        segments: read_segments(data, scale),
        style,
    })
}

/// The character called `name`, which may also be its code in hexadecimal.
pub(crate) fn find_emoji(name: &str) -> Option<char> {
    let code = EMOJI.lines().find_map(|line| {
        line.split_once(' ')
            .filter(|(known, code)| *known == name || *code == name)
            .map(|(_, code)| code)
    })?;
    char::from_u32(u32::from_str_radix(code, 16).ok()?)
}

fn read_segments(data: &str, scale: f64) -> Vec<Segment> {
    let mut words = data.split(' ');
    let mut segments = Vec::new();
    while let Some(letter) = words.next() {
        let mut point = || {
            let mut number = || words.next().and_then(|word| word.parse::<f64>().ok());
            Some(Point::new(number()? * scale, number()? * scale))
        };
        let segment = match letter {
            "M" => point().map(Segment::MoveTo),
            "L" => point().map(Segment::LineTo),
            "C" => read_curve(point),
            _ => Some(Segment::Close),
        };
        segments.extend(segment);
    }
    segments
}

fn read_curve(mut point: impl FnMut() -> Option<Point>) -> Option<Segment> {
    Some(Segment::CubicTo {
        control1: point()?,
        control2: point()?,
        to: point()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_read_every_icon_and_emoji() {
        // given
        let names = ICONS
            .lines()
            .filter_map(|line| line.split_once('|'))
            .map(|(name, _)| name);
        let emoji = EMOJI.lines().filter_map(|line| line.split_once(' '));
        // when
        let empty: Vec<_> = names
            .clone()
            .filter(|name| {
                find_icon(name, 1., Style::default()).is_none_or(|path| path.segments.len() < 3)
            })
            .collect();
        let missing: Vec<_> = emoji
            .filter(|(name, _)| find_emoji(name).is_none())
            .collect();
        // then
        assert_eq!(names.count(), 223);
        assert!(empty.is_empty(), "{empty:?}");
        assert!(missing.is_empty(), "{missing:?}");
    }
}
