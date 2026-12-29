//! The free space an edge may use on its way between the ranks.

use crate::attach::Gate;
use crate::columns::Columns;
use crate::curves::Cell;
use crate::geometry::Rect;
use crate::graph::Side;
use crate::heights::Heights;
use crate::layers::{Layers, VertexKind};
use crate::problem::{LABEL_PADDING, Problem};
use crate::rows::{Rows, Slot};
use crate::titles::TITLE_CLEARANCE;

/// Distance routes keep from nodes where there is room.
const CLEARANCE: f64 = 5.0;
/// How far a route may pass from its label's place.
const LABEL_PLAY: f64 = 8.0;
/// Most a route may be moved to pass beside a title; a longer way is worse than a line through the title.
const LONGEST_DETOUR: f64 = 40.0;
/// Stands for no border at all, yet small enough to calculate with.
const FAR: f64 = 1e12;

/// A finished placement of everything but the routes.
pub(crate) struct Plan<'a> {
    pub(crate) problem: &'a Problem,
    pub(crate) layers: &'a Layers,
    pub(crate) rows: &'a Rows,
    pub(crate) columns: &'a Columns,
    pub(crate) heights: &'a Heights,
    /// The labels of the frames.
    pub(crate) titles: &'a [Rect],
}

#[derive(Clone, Copy)]
enum Way {
    Left,
    Right,
}

/// What stands in the way within a row.
#[derive(Clone, Copy)]
enum Walls {
    All,
    Frames,
    /// Only frames that also cross this row.
    FramesOf(usize),
}

impl Plan<'_> {
    /// The cells from the upper to the lower end of a chain.
    pub(crate) fn corridor(&self, vertices: &[usize], (upper, lower): (&Gate, &Gate)) -> Vec<Cell> {
        let mut cells = Vec::with_capacity(4 * vertices.len());
        let last = vertices.len() - 1;
        let route_at = |step: usize| {
            let first_shift = if step == 0 { upper.at.x } else { 0.0 };
            let last_shift = if step == last { lower.at.x } else { 0.0 };
            self.columns.xs[vertices[step]] + first_shift + last_shift
        };
        for (step, &vertex) in vertices.iter().enumerate() {
            let rank = self.layers.vertices[vertex].rank;
            let band = self.heights.bands[rank];
            let titles = self.titles(vertex);
            let between_frames = widen(self.lane(vertex, Walls::Frames), route_at(step));
            let mut lane = self.lane(vertex, Walls::All);
            let mut span = band.nodes;
            if step == 0 {
                span.0 = band.centre + upper.at.y;
                lane = self.beside_node((vertex, upper), lane);
            } else {
                let way = (route_at(step - 1), route_at(step));
                let above = cell((band.all.0, band.nodes.0), between_frames);
                cells.extend(pass_titles(above, (&titles, way)));
            }
            if step == last {
                span.1 = band.centre + lower.at.y;
                lane = self.beside_node((vertex, lower), lane);
            }
            let ahead = vertices.get(step + 1).map_or(step, |_| step + 1);
            let way = (
                route_at(if step == 0 { ahead } else { step - 1 }),
                route_at(step),
            );
            cells.extend(pass_titles(cell(span, lane), (&titles, way)));
            if let Some(&next) = vertices.get(step + 1) {
                let gap = widen(self.gap_lane(vertex, next), route_at(step));
                let way = (route_at(step), route_at(step + 1));
                let below = cell((band.nodes.1, band.all.1), between_frames);
                cells.extend(pass_titles(below, (&titles, way)));
                cells.push(cell(
                    (band.all.1, self.heights.bands[rank + 1].all.0),
                    widen(gap, route_at(step + 1)),
                ));
            }
        }
        cells.retain(|cell| cell.bottom - cell.top > 1e-6);
        cells
    }

    /// The titles at the top or the bottom of the frames that begin or end in the rank of their member, from the
    /// top down.
    fn titles(&self, vertex: usize) -> Vec<Rect> {
        let rank = self.layers.vertices[vertex].rank;
        let title = |frame: usize| {
            let label = self.problem.frames[frame].label?;
            let (first, last) = self.layers.spans[frame];
            let is_here = match label.side {
                Side::North => first == rank,
                Side::South => last == rank,
                _ => false,
            };
            is_here.then_some(self.titles[frame])
        };
        let lineage = self.problem.lineage(self.layers.vertices[vertex].frame);
        let mut titles: Vec<Rect> = lineage.filter_map(title).collect();
        titles.sort_by(|a, b| a.y.total_cmp(&b.y));
        titles
    }

    /// Room a title takes inside the left or the right border of its frame.
    fn side_strip(&self, frame: usize, side: Side) -> f64 {
        let label = self.problem.frames[frame].label;
        label
            .filter(|label| label.side == side)
            .map_or(0.0, |label| label.size.x + LABEL_PADDING)
    }

    /// Keeps a route that starts beside its node off the node.
    fn beside_node(&self, (body, gate): (usize, &Gate), (left, right): (f64, f64)) -> (f64, f64) {
        let (x, half) = (self.columns.xs[body], self.problem.bodies[body].half.x);
        let start = x + gate.at.x;
        if gate.at.x > half {
            return ((x + half + 2.0).min(start), right.max(start));
        }
        if gate.at.x < -half {
            return (left.min(start), (x - half - 2.0).max(start));
        }
        // leaving through a side with a loop would run into the loop
        let extent = self.layers.vertices[body].extent;
        let is_taken = |reach: f64| reach > half + 1e-6;
        let left = if is_taken(extent.left) {
            left.max(x - half + 2.0)
        } else {
            left
        };
        let right = if is_taken(extent.right) {
            right.min(x + half - 2.0)
        } else {
            right
        };
        (left.min(start), right.max(start))
    }

    fn lane(&self, vertex: usize, walls: Walls) -> (f64, f64) {
        let x = self.columns.xs[vertex];
        let left = self
            .wall((vertex, Way::Left), walls)
            .map_or(-FAR, |(at, _)| at);
        let right = self
            .wall((vertex, Way::Right), walls)
            .map_or(FAR, |(at, _)| at);
        let is_label = self.layers.vertices[vertex].kind == VertexKind::Label;
        if is_label && matches!(walls, Walls::All) {
            // the label's own place is taken
            return match self.problem.spacing.label_side {
                Side::West => (x, right.min(x + LABEL_PLAY).max(x)),
                _ => (left.max(x - LABEL_PLAY).min(x), x),
            };
        }
        (left.min(x), right.max(x))
    }

    /// Free space between two ranks: a route stays on its side of the frames that pass both.
    fn gap_lane(&self, upper: usize, lower: usize) -> (f64, f64) {
        let shared = |way: Way| {
            let above = self.wall(
                (upper, way),
                Walls::FramesOf(self.layers.vertices[lower].rank),
            )?;
            let below = self.wall(
                (lower, way),
                Walls::FramesOf(self.layers.vertices[upper].rank),
            )?;
            (above.1 == below.1).then_some(above.0)
        };
        let (a, b) = (self.columns.xs[upper], self.columns.xs[lower]);
        let left = shared(Way::Left).unwrap_or(-FAR).min(a).min(b);
        let right = shared(Way::Right).unwrap_or(FAR).max(a).max(b);
        (left, right)
    }

    /// The nearest wall beside a vertex: how far a route may go, and what stops it.
    fn wall(&self, (vertex, way): (usize, Way), walls: Walls) -> Option<(f64, Slot)> {
        let row = &self.rows.slots[self.layers.vertices[vertex].rank];
        let at = self.rows.at[vertex];
        let limit = |&slot: &Slot| {
            self.limit((vertex, way), (slot, walls))
                .map(|limit| (limit, slot))
        };
        match way {
            Way::Left => row[..at].iter().rev().find_map(limit),
            Way::Right => row[at + 1..].iter().find_map(limit),
        }
    }

    fn limit(&self, (vertex, way): (usize, Way), (slot, walls): (Slot, Walls)) -> Option<f64> {
        let sign = match way {
            Way::Left => 1.0,
            Way::Right => -1.0,
        };
        // only a frame around the vertex has its title on this side of the border
        let border = match (slot, way) {
            (Slot::Open(frame), Way::Left) => (
                frame,
                self.columns.borders[frame].0 + self.side_strip(frame, Side::West),
            ),
            (Slot::Close(frame), Way::Right) => (
                frame,
                self.columns.borders[frame].1 - self.side_strip(frame, Side::East),
            ),
            (Slot::Open(frame), _) => (frame, self.columns.borders[frame].0),
            (Slot::Close(frame), _) => (frame, self.columns.borders[frame].1),
            (Slot::Vertex(other), _) => {
                return matches!(walls, Walls::All)
                    .then(|| self.vertex_limit((vertex, way), other))
                    .flatten();
            }
        };
        let (frame, x) = border;
        let is_wall = match walls {
            Walls::All | Walls::Frames => true,
            Walls::FramesOf(rank) => {
                let (first, last) = self.layers.spans[frame];
                (first..=last).contains(&rank)
            }
        };
        is_wall.then_some(x + sign * 2.0)
    }

    fn vertex_limit(&self, (vertex, way): (usize, Way), other: usize) -> Option<f64> {
        let (own, wall) = (&self.layers.vertices[vertex], &self.layers.vertices[other]);
        let (own_x, wall_x) = (self.columns.xs[vertex], self.columns.xs[other]);
        let (own_edge, wall_edge) = match way {
            Way::Left => (own_x - own.extent.left, wall_x + wall.extent.right),
            Way::Right => (own_x + own.extent.right, wall_x - wall.extent.left),
        };
        match wall.kind {
            VertexKind::Filler => None,
            VertexKind::Bend => Some(f64::midpoint(own_edge, wall_x)),
            VertexKind::Body | VertexKind::Label => {
                let room = own_edge - wall_edge;
                Some(wall_edge + (room / 2.0).clamp(-CLEARANCE, CLEARANCE))
            }
        }
    }
}

/// Splits a cell so that the route from one x to the other goes beside the titles in it, where there is room.
fn pass_titles(whole: Cell, (titles, way): (&[Rect], (f64, f64))) -> Vec<Cell> {
    let mut cells = Vec::with_capacity(1 + 2 * titles.len());
    let mut top = whole.top;
    for title in titles {
        let (from, to) = (title.y.max(top), title.bottom().min(whole.bottom));
        if to <= from {
            continue;
        }
        cells.push(Cell {
            top,
            bottom: from,
            ..whole
        });
        let lane = beside_title((whole.left, whole.right), title, way);
        cells.push(cell((from, to), lane));
        top = to;
    }
    cells.push(Cell { top, ..whole });
    cells
}

/// The part of a lane on the side of a title that is the shorter way around it.
fn beside_title((left, right): (f64, f64), title: &Rect, (from, to): (f64, f64)) -> (f64, f64) {
    let (before, after) = (title.x - TITLE_CLEARANCE, title.right() + TITLE_CLEARANCE);
    let to_left = (before > left + TITLE_CLEARANCE).then(|| {
        (
            (from - before).max(0.0) + (to - before).max(0.0),
            (left, before),
        )
    });
    let to_right = (after < right - TITLE_CLEARANCE).then(|| {
        (
            (after - from).max(0.0) + (after - to).max(0.0),
            (after, right),
        )
    });
    let ways = [to_left, to_right].into_iter().flatten();
    ways.filter(|(detour, _)| *detour <= LONGEST_DETOUR)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map_or((left, right), |(_, lane)| lane)
}

fn cell((top, bottom): (f64, f64), (left, right): (f64, f64)) -> Cell {
    Cell {
        top,
        bottom,
        left,
        right,
    }
}

/// A lane that also holds `x`.
fn widen((left, right): (f64, f64), x: f64) -> (f64, f64) {
    (left.min(x), right.max(x))
}
