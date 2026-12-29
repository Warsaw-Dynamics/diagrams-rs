//! The outline of clouds, bubble by bubble.
//! Follows PlantUML MIT USymbolCloud and CoordinateChange. Copyright 2009-2024 Arnaud Roques.
use super::block::{curve, go};
use crate::scene::{Point, Segment};

/// The generator of java.util.Random, which chooses the sizes of the bubbles.
struct Dice(u64);

impl Dice {
    const MULTIPLIER: u64 = 0x5_DEEC_E66D;
    const MASK: u64 = (1 << 48) - 1;

    fn new(seed: i64) -> Self {
        Self((seed as u64 ^ Self::MULTIPLIER) & Self::MASK)
    }

    fn roll(&mut self, bits: u32) -> u64 {
        self.0 = self.0.wrapping_mul(Self::MULTIPLIER).wrapping_add(0xB) & Self::MASK;
        self.0 >> (48 - bits)
    }

    /// A number between both.
    fn between(&mut self, least: f64, most: f64) -> f64 {
        let whole = (self.roll(26) << 27) + self.roll(27);
        whole as f64 / (1_u64 << 53) as f64 * (most - least) + least
    }

    /// A point up to `reach` to the right of and below `point`.
    fn near(&mut self, point: Point, reach: f64) -> Point {
        let x = point.x + self.between(0., reach);
        Point::new(x, point.y + self.between(0., reach))
    }
}

/// The way from one point to another.
struct Way {
    from: Point,
    along: Point,
    length: f64,
}

impl Way {
    fn new(from: Point, to: Point) -> Self {
        let length = (to.x - from.x).hypot(to.y - from.y).max(f64::MIN_POSITIVE);
        Self {
            from,
            along: Point::new((to.x - from.x) / length, (to.y - from.y) / length),
            length,
        }
    }

    fn at(&self, far: f64, aside: f64) -> Point {
        let Point { x, y } = self.along;
        Point::new(
            self.from.x + far * x - aside * y,
            self.from.y + far * y + aside * x,
        )
    }
}

struct Outline {
    dice: Dice,
    bubble: f64,
    points: Vec<Point>,
}

impl Outline {
    /// Bubbles along a side that bends outwards.
    fn add_side(&mut self, from: Point, to: Point) {
        let way = Way::new(from, to);
        let bend = self.dice.between(1., 1. + (self.bubble * 0.8).min(12.));
        let middle = way.at(way.length / 2., -bend);
        self.add_bubbles(Way::new(from, middle));
        self.add_bubbles(Way::new(middle, to));
    }

    fn add_bubbles(&mut self, way: Way) {
        let count = (way.length / self.bubble).floor();
        let (count, bubble) = if count == 0. {
            (2., way.length / 2.)
        } else {
            (count, self.bubble)
        };
        for index in 0..count as usize {
            let point = way.at(index as f64 * way.length / count, 0.);
            let point = self.dice.near(point, bubble * 0.2);
            self.points.push(point);
        }
    }

    fn close(mut self) -> Vec<Segment> {
        self.points.extend(self.points.first().copied());
        let ways = self
            .points
            .windows(2)
            .map(|ends| (Way::new(ends[0], ends[1]), ends[1]));
        let ways: Vec<_> = ways.collect();
        let start = self.points.first().map(|point| go(point.x, point.y));
        let curves = ways.into_iter().map(|(way, end)| {
            let share = self.dice.between(0.25, 0.35);
            let mut control = |far: f64| {
                let point = way.at(way.length * far, -way.length * self.dice.between(0.4, 0.55));
                (point.x, point.y)
            };
            curve(control(share), control(1. - share), (end.x, end.y))
        });
        start.into_iter().chain(curves).collect()
    }
}

/// The outline of a cloud of this size.
pub(super) fn draw_outline((width, height): (f64, f64)) -> Vec<Segment> {
    const MARGIN: f64 = 8.;
    const CORNER: f64 = 7.;
    const LARGE: f64 = 100.;
    const BUBBLE: f64 = 11.;
    const MOST_BUBBLES: f64 = 16.;
    let seed = (width as i64).wrapping_add(7919_i64.wrapping_mul(height as i64));
    let mut outline = Outline {
        dice: Dice::new(seed),
        bubble: BUBBLE.max(width.max(height) / MOST_BUBBLES),
        points: Vec::new(),
    };
    let (left, right, top, bottom) = (MARGIN, width - MARGIN, MARGIN, height - MARGIN);
    let corners = [
        (left, top),
        (right, top),
        (right, bottom),
        (left, bottom),
        (left, top),
    ];
    let corners = corners.map(|(x, y)| Point::new(x, y));
    let is_large = width > LARGE && height > LARGE;
    let spare = if is_large { CORNER } else { 0. };
    let sides = corners.windows(2).map(|ends| Way::new(ends[0], ends[1]));
    let sides: Vec<_> = sides
        .map(|way| (way.at(spare, 0.), way.at(way.length - spare, 0.)))
        .collect();
    for (index, (from, to)) in sides.iter().enumerate() {
        outline.add_side(*from, *to);
        let next = sides[(index + 1) % sides.len()].0;
        outline.points.extend(is_large.then_some(next));
    }
    outline.close()
}
