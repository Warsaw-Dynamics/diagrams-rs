//! The letter in the circle of a class: an outline, centred as PlantUML does it.
//! Follows PlantUML MIT DriverCenteredCharacterSvg and UnusedSpace. Copyright 2009-2024 Arnaud Roques.
use crate::{
    scene::{Color, Path, Point, Segment, Shape, Style},
    style::Font,
};

/// The outlines of DejaVu Sans Mono Bold, see `tools/corpus/LetterOutlines.java`.
const LETTERS: &str = include_str!("letters.txt");
const UNITS: f64 = 2048.;
/// Java rounds outlines to 1/64 of a pixel.
const GRID: f64 = 64.;
const SMALLEST: u16 = 8;

/// The letter around `centre`, or nothing if the outlines of its font are not known.
pub(super) fn draw_letter(letter: &str, font: &Font, centre: Point) -> Option<Shape> {
    let line = LETTERS
        .lines()
        .find(|line| line.split('\t').next() == Some(letter))?;
    let [_, outline, centres] = line.split('\t').collect::<Vec<_>>().try_into().ok()?;
    if !is_known(font) {
        return None;
    }
    let middle = read_point(centres.split(' ').nth(usize::from(font.size - SMALLEST))?)?;
    let corner = Point::new(
        centre.x - middle.x / 4. - 0.5,
        centre.y - middle.y / 4. - 0.5,
    );
    let scale = f64::from(font.size) * GRID / UNITS;
    let place = |point: Point| {
        Point::new(
            corner.x + (point.x * scale).round() / GRID,
            corner.y + (point.y * scale).round() / GRID,
        )
    };
    Some(Shape::Path(Path {
        segments: read_outline(outline, place)?,
        style: Style {
            fill: Some(Color::from(font.color).into()),
            ..Style::default()
        },
    }))
}

fn is_known(font: &Font) -> bool {
    let family = font
        .family
        .split(',')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    let is_monospace = matches!(
        family.as_str(),
        "monospace" | "monospaced" | "dejavu sans mono"
    );
    is_monospace && font.size >= SMALLEST && font.weight >= 600 && !font.italic
}

fn read_outline(text: &str, place: impl Fn(Point) -> Point) -> Option<Vec<Segment>> {
    let mut segments: Vec<Segment> = Vec::new();
    for part in text.split(' ') {
        let segment = match part.split_at(1) {
            ("M", to) => Segment::MoveTo(place(read_point(to)?)),
            ("L", to) => Segment::LineTo(place(read_point(to)?)),
            ("Q", points) => {
                let (control, to) = points
                    .match_indices(',')
                    .nth(1)
                    .map(|(at, _)| (&points[..at], &points[at + 1..]))?;
                let from = segments.last().and_then(Segment::end)?;
                bend(from, place(read_point(control)?), place(read_point(to)?))
            }
            _ => Segment::Close,
        };
        segments.push(segment);
    }
    Some(segments)
}

fn read_point(text: &str) -> Option<Point> {
    let (x, y) = text.split_once(',')?;
    Some(Point::new(x.parse().ok()?, y.parse().ok()?))
}

/// A curve with one control point as one with two.
fn bend(from: Point, control: Point, to: Point) -> Segment {
    let toward = |end: Point| {
        Point::new(
            end.x + (control.x - end.x) * 2. / 3.,
            end.y + (control.y - end.y) * 2. / 3.,
        )
    };
    Segment::CubicTo {
        control1: toward(from),
        control2: toward(to),
        to,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn font(family: &str) -> Font {
        Font {
            family: family.into(),
            size: 17,
            weight: 700,
            italic: false,
            color: Color::BLACK.into(),
        }
    }

    #[test]
    fn should_place_the_outline_as_java_does() {
        // given
        let centre = Point::new(22., 146.41);
        // when
        let letter = draw_letter("C", &font("monospace"), centre);
        // then
        let Some(Shape::Path(path)) = letter else {
            panic!("no outline")
        };
        let Some(Segment::MoveTo(start)) = path.segments.first() else {
            panic!("no start")
        };
        assert!(
            (start.x - 24.969).abs() < 0.001 && (start.y - 152.051).abs() < 0.001,
            "{start:?}"
        );
    }

    #[test]
    fn should_leave_other_fonts_and_letters_to_text() {
        // given
        let cases = [("C", "Arial"), ("é", "monospace")];
        for (letter, family) in cases {
            // when
            let shape = draw_letter(letter, &font(family), Point::default());
            // then
            assert_eq!(shape, None);
        }
    }
}
