//! Branches that run at the same time.
//! Translated from PlantUML MIT activitydiagram3/ftile/vcompact/AbstractParallelFtilesBuilder, ParallelBuilderFork, ParallelBuilderMerge, ParallelBuilderSplit, FtileForkInner. Copyright 2009-2024 Arnaud Roques.
use super::{
    canvas::Made,
    maker::{Creole, Maker, find_style, strand_of},
    model::{Join, Parallel, ParallelKind, Step, Stroke as Kind},
    nodes::{BAR, Diamond, DiamondShape, draw_thin_line},
    snake::{Snake, Strand, TagPlace},
    tile::{Geometry, Part, Tile, Wire},
    worm::Direction,
};
use crate::{
    kit::draw::look_of,
    scene::{Point, Stroke},
    text::Label,
};
use std::rc::Rc;

/// How high the line above and below a split is.
const THIN: f64 = 1.5;

struct Branch {
    tile: Rc<Tile>,
    x: f64,
    label_in: Option<Label>,
    label_out: Option<Label>,
}

impl Branch {
    fn axis(&self) -> f64 {
        self.x + self.tile.size.left
    }
}

/// The branches side by side, all of the same height.
struct Branches {
    all: Vec<Branch>,
    width: f64,
    height: f64,
}

/// What the arrows into and out of branches share.
struct Ends<'e> {
    strands: &'e [Strand],
    label: Option<&'e Label>,
    /// Crossed arrows leave their row this far below or above it.
    turn: f64,
    bar: Option<usize>,
}

impl Maker<'_, '_> {
    pub fn make_parallel(&mut self, parallel: &Parallel, step: &Step) -> Made<Tile> {
        let branches = self.make_branches(parallel)?;
        match parallel.kind {
            ParallelKind::Split => self.make_split(&branches, parallel.lane_out),
            ParallelKind::Fork(Join::Bar) => {
                let label = self.set_label(parallel.label.as_deref(), Creole::Simple)?;
                let upper = self.make_bar((branches.width, step.lane), &step.looks, None);
                let above = self.join_above(&branches, (upper, &self.strands), Snake::squeezed);
                let lower = self.make_bar(
                    (above.size.width, parallel.lane_out),
                    &step.looks,
                    label.as_ref(),
                );
                Ok(self.join_below(&branches, (above, lower)))
            }
            ParallelKind::Fork(Join::Diamond) => {
                let style = find_style(self.context, &["activity"], &[]);
                let first = branches.all.first().and_then(|branch| branch.tile.lane_in);
                let last = branches.all.last().and_then(|branch| branch.tile.lane_out);
                let strands = [strand_of(&style)];
                let upper = self.make_bar((branches.width, first), &step.looks, None);
                let above = self.join_above(&branches, (upper, &strands), |snake| snake);
                let frame = find_style(self.context, &["activity", "diamond"], &[]);
                let mut paint = look_of(&style);
                if let (Some(stroke), Some(frame)) = (&mut paint.stroke, look_of(&frame).stroke) {
                    *stroke = Stroke {
                        brush: stroke.brush.clone(),
                        ..frame
                    };
                }
                let diamond = Diamond::new(DiamondShape::Bare, paint, last).into_tile();
                Ok(join_diamond(&branches, (above, diamond), &strands))
            }
        }
    }

    fn make_branches(&mut self, parallel: &Parallel) -> Made<Branches> {
        const SIDE: f64 = 14.;
        const SPACE: f64 = 40.;
        let mut set = Vec::new();
        for block in &parallel.branches {
            self.context.budget.charge(1)?;
            let tile = self.make_block(block)?;
            let label_in = self.set_label(tile.link_in.label.as_deref(), Creole::Simple)?;
            let label_out = self.set_label(tile.link_out.label.as_deref(), Creole::Simple)?;
            set.push((tile, label_in, label_out));
        }
        let height_of = |label: &Option<Label>| label.as_ref().map_or(0., |label| label.height);
        let height = set
            .iter()
            .map(|(tile, ..)| tile.size.height)
            .fold(0., f64::max)
            + SPACE;
        let above = set
            .iter()
            .map(|(_, label, _)| height_of(label))
            .fold(0., f64::max);
        let below = set
            .iter()
            .map(|(.., label)| height_of(label))
            .fold(0., f64::max);
        let mut branches = Branches {
            all: Vec::new(),
            width: 0.,
            height: height + above + below,
        };
        for (tile, label_in, label_out) in set {
            let spare = |label: &Option<Label>| {
                label
                    .as_ref()
                    .map_or(0., |label| tile.size.left + label.width - tile.size.width)
            };
            let spare = spare(&label_in).max(spare(&label_out)).max(0.);
            let tile = tile
                .with_sides(SIDE, SIDE + spare)
                .with_height(height)
                .with_space(above, below);
            let x = branches.width;
            branches.width += tile.size.width;
            branches.all.push(Branch {
                tile: Rc::new(tile),
                x,
                label_in,
                label_out,
            });
        }
        Ok(branches)
    }

    /// The branches below `bar`, with an arrow into each of them.
    fn join_above(
        &self,
        branches: &Branches,
        (bar, strands): (Tile, &[Strand]),
        dress: fn(Snake) -> Snake,
    ) -> Tile {
        const TURN: f64 = 4.;
        let lane = bar.lane_out;
        let wires = branches.all.iter().map(|branch| {
            let ends = (
                Point::new(branch.axis(), 0.),
                Point::new(branch.axis(), branch.tile.size.enter),
            );
            let label = branch.label_in.as_ref();
            let look = Ends {
                strands: branch.tile.link_in.strands_or(strands),
                label,
                turn: TURN,
                bar: lane,
            };
            self.join_ends(ends, (look, branch.tile.lane_in), dress)
        });
        let wires: Vec<Wire> = wires.collect();
        let row = branches.join().with_wires(wires);
        stack(bar, row)
    }

    /// `above` over `bar`, with an arrow from each branch.
    fn join_below(&self, branches: &Branches, (above, bar): (Tile, Tile)) -> Tile {
        let wires = self.list_exits(branches, (&bar, BAR, &self.strands), Snake::squeezed);
        stack(above, bar).with_wires(wires)
    }

    /// `top` is the height of the bar above the branches.
    fn list_exits(
        &self,
        branches: &Branches,
        (bar, top, strands): (&Tile, f64, &[Strand]),
        dress: fn(Snake) -> Snake,
    ) -> Vec<Wire> {
        const TURN: f64 = -14.;
        let exits = branches.all.iter().filter_map(|branch| {
            let leave = branch.tile.size.leave?;
            let (axis, bottom) = (branch.axis(), top + branches.height);
            let ends = (Point::new(axis, top + leave), Point::new(axis, bottom));
            let label = branch.label_out.as_ref();
            let look = Ends {
                strands: branch.tile.link_out.strands_or(strands),
                label,
                turn: TURN,
                bar: bar.lane_in,
            };
            Some(self.join_ends(ends, (look, branch.tile.lane_out), dress))
        });
        exits.collect()
    }

    fn join_ends(
        &self,
        ends: (Point, Point),
        (look, lane): (Ends<'_>, Option<usize>),
        dress: fn(Snake) -> Snake,
    ) -> Wire {
        let plain = Snake::new(look.strands, [ends.0, ends.1]).to(Direction::Down);
        let plain = plain.tagged(look.label, TagPlace::Beside(self.side));
        let model = dress(plain.clone());
        let lanes = if look.turn > 0. {
            (look.bar, lane)
        } else {
            (lane, look.bar)
        };
        let middle = if look.turn > 0. {
            ends.0.y + look.turn
        } else {
            ends.1.y + look.turn
        };
        Wire::between(lanes, vec![plain.into()]).crossing(move |left, right| {
            let (from, to) = (
                Point::new(ends.0.x + left, ends.0.y),
                Point::new(ends.1.x + right, ends.1.y),
            );
            let turns = [
                from,
                Point::new(from.x, middle),
                Point::new(to.x, middle),
                to,
            ];
            vec![model.clone().through(turns).into()]
        })
    }

    fn make_split(&mut self, branches: &Branches, lane_out: Option<usize>) -> Made<Tile> {
        let color = self.arrow.line_color;
        let stroke = Some(Stroke::solid(color, THIN));
        let is_hidden = |branch: &Branch| {
            let strands = &branch.tile.link_in.strands;
            strands.iter().any(|strand| strand.stroke == Kind::Hidden)
        };
        let first = branches.all.first().and_then(|branch| branch.tile.lane_in);
        let visible = stroke
            .clone()
            .filter(|_| !branches.all.iter().all(is_hidden));
        let size = Geometry::centered(branches.width, THIN);
        let ends = find_ends(branches.all.iter().map(Branch::axis), size.left);
        let upper = Tile::of_picture(draw_thin_line(ends, visible), first, size);
        let above = self.join_above(branches, (upper, &self.strands), |snake| snake);
        let mut open = branches
            .all
            .iter()
            .filter(|branch| branch.tile.size.leave.is_some())
            .peekable();
        if open.peek().is_none() {
            return Ok(above.killed());
        }
        let size = Geometry::centered(above.size.width, THIN);
        let ends = find_ends(open.map(Branch::axis), above.size.left);
        let lower = Tile::of_picture(draw_thin_line(ends, stroke), lane_out, size);
        let wires = self.list_exits(branches, (&lower, THIN, &self.strands), |snake| snake);
        Ok(stack(above, lower).with_wires(wires))
    }
}

/// From the first to the last axis, at least to the middle.
fn find_ends(axes: impl Iterator<Item = f64>, middle: f64) -> (f64, f64) {
    let (mut first, mut last) = (0., 0.);
    for axis in axes {
        if first == 0. {
            first = axis;
        }
        last = axis;
    }
    (f64::min(first, middle), f64::max(last, middle))
}

impl Branches {
    fn join(&self) -> Tile {
        let size = Geometry::centered(self.width, self.height);
        let lane = self.all.first().and_then(|branch| branch.tile.lane_in);
        let parts = self
            .all
            .iter()
            .map(|branch| Part::Tile(branch.tile.clone(), Point::new(branch.x, 0.)));
        Tile {
            size,
            parts: parts.collect(),
            lanes: self
                .all
                .iter()
                .flat_map(|branch| branch.tile.lanes.iter().copied())
                .collect(),
            lane_in: lane,
            lane_out: lane,
            ..Tile::default()
        }
    }
}

/// `below` directly under `above`, both on the same line.
pub(super) fn stack(above: Tile, below: Tile) -> Tile {
    let size = above.size.above(below.size);
    let places = [
        Point::new(size.left - above.size.left, 0.),
        Point::new(size.left - below.size.left, above.size.height),
    ];
    let breaks = [&above, &below]
        .into_iter()
        .zip(places)
        .flat_map(|(tile, at)| tile.breaks.iter().map(move |point| point.translated(at)));
    Tile {
        size,
        breaks: breaks.collect(),
        lanes: above.lanes.union(&below.lanes).copied().collect(),
        lane_in: above.lane_in,
        lane_out: below.lane_out,
        link_in: above.link_in.clone(),
        parts: vec![
            Part::Tile(Rc::new(above), places[0]),
            Part::Tile(Rc::new(below), places[1]),
        ],
        ..Tile::default()
    }
}

/// The branches come together in a diamond, each on the side where it is.
fn join_diamond(branches: &Branches, (above, diamond): (Tile, Tile), strands: &[Strand]) -> Tile {
    let lane = diamond.lane_in;
    let (width, height) = (diamond.size.width, diamond.size.height);
    let tile = stack(above, diamond);
    let bottom = Point::new(tile.size.left, tile.size.height);
    let wires = branches.all.iter().filter_map(|branch| {
        let from = Point::new(branch.axis(), BAR + branch.tile.size.leave?);
        let (dx, dy, way) = match from.x {
            x if x < bottom.x - width / 2. => (-width / 2., -height / 2., Direction::Right),
            x if x > bottom.x + width / 2. => (width / 2., -height / 2., Direction::Left),
            _ => (0., -height, Direction::Down),
        };
        let to = Point::new(bottom.x + dx, bottom.y + dy);
        let strands = branch.tile.link_out.strands_or(strands);
        let snake = Snake::new(strands, [from, Point::new(from.x, to.y), to]).to(way);
        Some(Wire::between(
            (branch.tile.lane_out, lane),
            vec![snake.into()],
        ))
    });
    let wires: Vec<Wire> = wires.collect();
    tile.with_wires(wires)
}
