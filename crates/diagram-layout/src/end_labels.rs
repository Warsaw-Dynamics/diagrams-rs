//! Finds places for the labels at the ends of edges, beside the line and off nodes and other labels.

use std::collections::HashMap;

use crate::curves::find_end;
use crate::geometry::{Cubic, Point, Rect};

const LABEL_GAP: f64 = 3.0;
/// Distances from the end that are tried.
const DISTANCES: [f64; 4] = [4.0, 10.0, 18.0, 28.0];
/// Side of the squares that things are looked up by, at least.
const LEAST_SQUARE: f64 = 64.0;
/// Most squares along the side of a node.
const MOST_SQUARES: f64 = 16.0;
/// Cost of covering a node or a label, per square point.
const COVER_COST: f64 = 10.0;
/// Cost of a piece of a line under the label.
const LINE_COST: f64 = 60.0;

/// Everything labels should not cover.
pub(crate) struct Obstacles {
    square: f64,
    grid: HashMap<(i64, i64), Vec<usize>>,
    items: Vec<(Rect, Kind)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Solid,
    Line,
}

impl Obstacles {
    /// `largest` is the longest side of the things that will be added.
    pub(crate) fn new(largest: f64) -> Self {
        Self {
            square: LEAST_SQUARE.max(largest / MOST_SQUARES),
            grid: HashMap::new(),
            items: Vec::new(),
        }
    }

    pub(crate) fn add_solid(&mut self, rect: Rect) {
        self.add(rect, Kind::Solid);
    }

    pub(crate) fn add_route(&mut self, curves: &[Cubic]) {
        for curve in curves {
            let count = ((curve.to - curve.from).length() / 5.0).clamp(4.0, 400.0) as usize;
            for step in 0..count {
                let point = curve.at(step as f64 / count as f64);
                self.add(Rect::from_corners(point, point), Kind::Line);
            }
        }
    }

    fn add(&mut self, rect: Rect, kind: Kind) {
        let index = self.items.len();
        self.items.push((rect, kind));
        self.squares(&rect)
            .for_each(|cell| self.grid.entry(cell).or_default().push(index));
    }

    fn squares(&self, rect: &Rect) -> impl Iterator<Item = (i64, i64)> + use<> {
        let index = |value: f64| (value / self.square).floor() as i64;
        let columns = index(rect.x)..=index(rect.right());
        let rows = index(rect.y)..=index(rect.bottom());
        columns.flat_map(move |column| rows.clone().map(move |row| (column, row)))
    }

    fn cost(&self, rect: &Rect) -> f64 {
        let mut near: Vec<usize> = self
            .squares(rect)
            .filter_map(|cell| self.grid.get(&cell))
            .flatten()
            .copied()
            .collect();
        near.sort_unstable();
        near.dedup();
        let cost = |&index: &usize| match self.items[index] {
            (item, Kind::Solid) => rect.overlap(&item) * COVER_COST,
            (item, Kind::Line) if rect.contains(Point::new(item.x, item.y)) => LINE_COST,
            (_, Kind::Line) => 0.0,
        };
        near.iter().map(cost).sum()
    }

    /// The best centre for a label of `size` at the end of `curves`. The label becomes an obstacle.
    pub(crate) fn place_at_end(&mut self, curves: &[Cubic], size: Point) -> Point {
        let way = find_end(curves).direction;
        let own = (size.x * way.x.abs() + size.y * way.y.abs()) / 2.0;
        self.place_beside(curves, &DISTANCES.map(|distance| own + distance), size)
    }

    /// The best centre for a label of `size` near the middle of `curves`. The label becomes an obstacle.
    pub(crate) fn place_at_middle(&mut self, curves: &[Cubic], size: Point) -> Point {
        let length: f64 = curves
            .iter()
            .map(|curve| (curve.to - curve.from).length())
            .sum();
        let shares = [0.5, 0.42, 0.58, 0.34, 0.66, 0.26, 0.74];
        self.place_beside(curves, &shares.map(|share| share * length), size)
    }

    /// Tries both sides of the route at every distance from its end.
    fn place_beside(&mut self, curves: &[Cubic], distances: &[f64], size: Point) -> Point {
        let half = size.scaled(0.5);
        let candidate = |distance: f64, side: f64| {
            let (point, way) = walk_back(curves, distance);
            let normal = Point::new(-way.y, way.x).scaled(side);
            let away = normal.x.abs() * half.x + normal.y.abs() * half.y + LABEL_GAP;
            point + normal.scaled(away)
        };
        let both = |&distance: &f64| [-1.0, 1.0].map(|side| candidate(distance, side));
        let rate = |(index, centre): (usize, Point)| {
            (
                self.cost(&Rect::around(centre, half)) + index as f64,
                centre,
            )
        };
        let rated = distances.iter().flat_map(both).enumerate().map(rate);
        let best = rated.min_by(|a, b| a.0.total_cmp(&b.0));
        let centre = best.map_or(find_end(curves).point, |(_, centre)| centre);
        self.add_solid(Rect::around(centre, half));
        centre
    }
}

/// The point at a distance from the end of a route, with the direction towards the end.
fn walk_back(curves: &[Cubic], distance: f64) -> (Point, Point) {
    const STEPS: usize = 32;
    let points = curves.iter().rev().flat_map(|curve| {
        (0..=STEPS)
            .rev()
            .map(|step| curve.at(step as f64 / STEPS as f64))
    });
    let end = find_end(curves);
    let mut left = distance;
    let mut last = end.point;
    let mut direction = end.direction;
    for point in points {
        let step = last - point;
        direction = step.unit().unwrap_or(direction);
        if step.length() >= left {
            return (last - direction.scaled(left), direction);
        }
        left -= step.length();
        last = point;
    }
    (last, direction)
}
