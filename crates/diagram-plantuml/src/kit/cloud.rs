//! The outline of a cloud: bubbles whose sizes look random and are the same for every cloud of a size.
//! Translated from PlantUML MIT decoration/symbol/USymbolCloud and klimt/geom/CoordinateChange.
//! Copyright 2009-2024 Arnaud Roques.
use crate::scene::{Point, Segment};

const BUBBLE: f64 = 11.;
/// The most bubbles along the longer side, about.
const MOST_BUBBLES: f64 = 16.;
/// Between the box and the line the bubbles stand on.
const MARGIN: f64 = 8.;
/// Between the corners of a large cloud and its sides.
const CORNER: f64 = 7.;
const LARGE: f64 = 100.;

/// The numbers of Java's `Random`.
struct Dice(u64);

impl Dice {
    const MASK: u64 = (1 << 48) - 1;

    fn new(seed: i64) -> Self {
        Self((seed as u64 ^ 0x5_DEEC_E66D) & Self::MASK)
    }

    fn roll(&mut self, bits: u32) -> u64 {
        self.0 = self.0.wrapping_mul(0x5_DEEC_E66D).wrapping_add(0xB) & Self::MASK;
        self.0 >> (48 - bits)
    }

    /// From 0 to 1.
    fn fraction(&mut self) -> f64 {
        let high = self.roll(26) << 27;
        (high + self.roll(27)) as f64 / (1_u64 << 53) as f64
    }

    fn between(&mut self, from: f64, to: f64) -> f64 {
        self.fraction() * (to - from) + from
    }

    fn near(&mut self, point: Point, reach: f64) -> Point {
        let x = point.x + reach * self.fraction();
        Point::new(x, point.y + reach * self.fraction())
    }
}

/// A line that gives points along it and beside it.
struct Axis {
    from: Point,
    direction: Point,
    length: f64,
}

impl Axis {
    fn between(from: Point, to: Point) -> Self {
        let length = (to.x - from.x).hypot(to.y - from.y);
        let unit = length.max(f64::MIN_POSITIVE);
        Self {
            from,
            direction: Point::new((to.x - from.x) / unit, (to.y - from.y) / unit),
            length,
        }
    }

    fn at(&self, along: f64, beside: f64) -> Point {
        let Point { x, y } = self.direction;
        Point::new(
            self.from.x + (along * x - beside * y),
            self.from.y + (along * y + beside * x),
        )
    }
}

struct Outline {
    dice: Dice,
    bubble: f64,
    points: Vec<Point>,
}

impl Outline {
    /// A side bulges a little outwards.
    fn add_side(&mut self, from: Point, to: Point) {
        let side = Axis::between(from, to);
        let bulge = self.dice.between(1., 1. + (self.bubble * 0.8).min(12.));
        let middle = side.at(side.length / 2., -bulge);
        self.add_bubbles(from, middle);
        self.add_bubbles(middle, to);
    }

    fn add_bubbles(&mut self, from: Point, to: Point) {
        let line = Axis::between(from, to);
        let count = (line.length / self.bubble) as u32;
        let (count, bubble) = match count {
            0 => (2, line.length / 2.),
            _ => (count, self.bubble),
        };
        for index in 0..count {
            let place = line.at(f64::from(index) * line.length / f64::from(count), 0.);
            let point = self.dice.near(place, bubble * 0.2);
            self.points.push(point);
        }
    }

    fn add_simple_sides(&mut self, corners: [Point; 4]) {
        for index in 0..corners.len() {
            self.add_side(corners[index], corners[(index + 1) % corners.len()]);
        }
    }

    /// The sides of a large cloud leave room for a bubble at every corner.
    fn add_large_sides(&mut self, corners: [Point; 4]) {
        for index in 0..corners.len() {
            let side = Axis::between(corners[index], corners[(index + 1) % corners.len()]);
            self.add_side(side.at(CORNER, 0.), side.at(side.length - CORNER, 0.));
            let end = corners[(index + 1) % corners.len()];
            let next = Axis::between(end, corners[(index + 2) % corners.len()]);
            self.points.push(next.at(CORNER, 0.));
        }
    }

    fn draw_bubble(&mut self, from: Point, to: Point) -> Segment {
        let line = Axis::between(from, to);
        let coefficient = self.dice.between(0.25, 0.35);
        let first = line.at(
            line.length * coefficient,
            -line.length * self.dice.between(0.4, 0.55),
        );
        let second = line.at(
            line.length * (1. - coefficient),
            -line.length * self.dice.between(0.4, 0.55),
        );
        Segment::CubicTo {
            control1: first,
            control2: second,
            to,
        }
    }

    fn finish(mut self) -> Vec<Segment> {
        let points = std::mem::take(&mut self.points);
        let Some(first) = points.first().copied() else {
            return Vec::new();
        };
        let ends = points.iter().skip(1).copied().chain([first]);
        let mut segments = vec![Segment::MoveTo(first)];
        for (from, to) in points.iter().zip(ends) {
            segments.push(self.draw_bubble(*from, to));
        }
        segments
    }
}

/// The outline of a cloud in a box of this size with its corner at (0, 0).
pub(crate) fn trace_cloud(width: f64, height: f64) -> Vec<Segment> {
    let longest = width.max(height);
    let bubble = if longest / BUBBLE > MOST_BUBBLES {
        longest / MOST_BUBBLES
    } else {
        BUBBLE
    };
    let seed = (width as i64).wrapping_add((height as i64).wrapping_mul(7919));
    let mut outline = Outline {
        dice: Dice::new(seed),
        bubble,
        points: Vec::new(),
    };
    let corners = [
        Point::new(MARGIN, MARGIN),
        Point::new(width - MARGIN, MARGIN),
        Point::new(width - MARGIN, height - MARGIN),
        Point::new(MARGIN, height - MARGIN),
    ];
    if width > LARGE && height > LARGE {
        outline.add_large_sides(corners);
    } else {
        outline.add_simple_sides(corners);
    }
    outline.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_draw_the_cloud_plantuml_draws() {
        // when
        let segments = trace_cloud(51.612, 46.344);
        // then
        let ends: Vec<Point> = segments
            .iter()
            .filter_map(|segment| match segment {
                Segment::MoveTo(to) | Segment::CubicTo { to, .. } => Some(*to),
                _ => None,
            })
            .collect();
        // The corner of this cloud is at (30.968, 45.672) in PlantUML's picture.
        let expected = [(40.55, 54.313), (58.908, 51.376), (74.779, 54.584)];
        for (point, (x, y)) in ends.iter().zip(expected) {
            let distance = (point.x + 30.968 - x).hypot(point.y + 45.672 - y);
            assert!(distance < 0.01, "{point:?} {x} {y}");
        }
        assert_eq!(ends.first(), ends.last());
    }
}
