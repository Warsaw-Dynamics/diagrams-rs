//! A test with several cases.
//! Translated from PlantUML MIT activitydiagram3/ftile/vcompact/FtileFactoryDelegatorSwitch, activitydiagram3/ftile/vcompact/cond/FtileSwitchNude, FtileSwitchWithDiamonds, FtileSwitchWithManyLinks, FtileSwitchWithOneLink. Copyright 2009-2024 Arnaud Roques.
use super::{
    branches::Test,
    canvas::Made,
    maker::{Creole, Maker},
    model::{Arm, Looks, Step, Switch},
    nodes::{Diamond, DiamondShape, POINT},
    snake::{Snake, Strand, TagPlace},
    tile::{Geometry, Part, Tile, Wire},
    worm::Direction,
};
use crate::{scene::Point, text::Label};
use std::rc::Rc;

struct Case {
    tile: Tile,
    guard: Option<Label>,
    after: Option<Label>,
}

/// Where the cases stand between the two diamonds.
struct Cases {
    all: Vec<Case>,
    places: Vec<Point>,
    size: Geometry,
    head: Geometry,
    head_at: Point,
    tail: Geometry,
    tail_at: Point,
    lane: Option<usize>,
    strands: Vec<Strand>,
    side: TagPlace,
}

impl Maker<'_, '_> {
    pub fn make_switch(&mut self, switch: &Switch, step: &Step) -> Made<Tile> {
        if switch.cases.is_empty() {
            return Ok(Tile::in_lane(step.lane, Geometry::centered(0., 0.)));
        }
        let looks = |fill| Looks {
            fill,
            ..Looks::default()
        };
        let test = self.make_test(&looks(step.looks.fill.clone()), step.lane);
        let end = self.make_test(
            &looks(switch.end_looks.fill.clone().or(step.looks.fill.clone())),
            step.lane,
        );
        let hexagon =
            |test: &Test| Diamond::new(DiamondShape::Hexagon, test.paint.clone(), test.lane);
        let side = self.find_side("defaulttextalignment", crate::style::Alignment::Left);
        let words = match switch
            .test
            .as_deref()
            .filter(|text| !text.trim().is_empty())
        {
            Some(text) => Some(self.set_words(text, (&test.style, side))?),
            None => None,
        };
        let head = Diamond {
            words,
            ..hexagon(&test)
        }
        .into_tile();
        let tail = hexagon(&end).into_tile();
        let mut all = Vec::new();
        for arm in &switch.cases {
            self.context.budget.item()?;
            all.push(self.make_case(arm)?);
        }
        let cases = Cases::of(all, (head.size, tail.size), self);
        let cases = Cases {
            lane: step.lane,
            ..cases
        };
        Ok(cases.join(head, tail))
    }

    fn make_case(&mut self, arm: &Arm) -> Made<Case> {
        let branch = self.make_branch(arm)?;
        let guard = self.set_label(branch.guard.as_deref(), Creole::Wrapped)?;
        let after = arm.after.as_ref().and_then(|link| link.label.as_deref());
        let after = self.set_label(after, Creole::Wrapped)?;
        let size = |label: &Option<Label>| {
            label
                .as_ref()
                .map_or((0., 0.), |label| (label.width, label.height))
        };
        let ((first, above), (second, below)) = (size(&guard), size(&after));
        let spare = (first.max(second) - branch.tile.size.right()).max(0.);
        let tile = branch.tile.with_space(above, below).with_sides(0., spare);
        Ok(Case { tile, guard, after })
    }
}

impl Cases {
    fn of(all: Vec<Case>, (head, tail): (Geometry, Geometry), maker: &Maker<'_, '_>) -> Self {
        const GAP: f64 = 20.;
        const SIDE: f64 = 15.;
        const SPACE: f64 = 100.;
        const BELOW: f64 = 10.;
        let sizes: Vec<Geometry> = all.iter().map(|case| case.tile.size).collect();
        let (first, last) = (sizes[0], sizes[sizes.len() - 1]);
        let between = head.width - first.right() - last.left;
        let inner: f64 = sizes
            .iter()
            .skip(1)
            .take(sizes.len().saturating_sub(2))
            .map(|size| size.width)
            .sum();
        let is_wide = between > inner;
        let guards = all
            .iter()
            .filter_map(|case| case.guard.as_ref())
            .map(|guard| guard.height);
        let above = match all.len() {
            1 => GAP,
            _ => guards.fold(10., f64::max) + if is_wide { head.height / 2. } else { 0. } + 10.,
        };
        let height = sizes.iter().map(|size| size.height).fold(0., f64::max) + SPACE;
        let gaps = sizes.len().saturating_sub(1) as f64;
        let row: f64 = sizes.iter().map(|size| size.width).sum::<f64>() + GAP * gaps;
        let size = if is_wide {
            let height = head.height + height + tail.height + above + BELOW;
            let width = first.width + SIDE + between + SIDE + last.width;
            Geometry {
                width,
                height,
                left: first.left + SIDE + head.left,
                enter: 0.,
                leave: Some(height),
            }
        } else {
            let size = head.above(Geometry::centered(row, height)).above(tail);
            let height = size.height + above + BELOW;
            Geometry {
                height,
                leave: Some(height),
                ..size
            }
        };
        let gap = if is_wide {
            (between - inner) / gaps.max(1.)
        } else {
            GAP
        };
        let mut x = 0.;
        let mut places = Vec::new();
        for size in &sizes {
            places.push(Point::new(x, head.height + above));
            x += size.width + gap;
        }
        if let (true, Some(place)) = (is_wide && sizes.len() > 1, places.last_mut()) {
            place.x = first.width + between + 2. * SIDE;
        }
        let is_open = sizes.iter().any(|size| size.leave.is_some());
        Self {
            all,
            places,
            size: Geometry {
                leave: size.leave.filter(|_| is_open),
                ..size
            },
            head,
            head_at: Point::new(size.left - head.left, 0.),
            tail,
            tail_at: Point::new(size.left - tail.width / 2., size.height - tail.height),
            lane: None,
            strands: maker.strands.clone(),
            side: TagPlace::Beside(maker.side),
        }
    }

    fn join(self, head: Tile, tail: Tile) -> Tile {
        let wires = self.link();
        let mut parts = vec![Part::Tile(Rc::new(head), self.head_at)];
        let lanes = self
            .all
            .iter()
            .flat_map(|case| case.tile.lanes.iter().copied())
            .chain(self.lane)
            .collect();
        let tiles = self.all.into_iter().zip(self.places);
        parts.extend(tiles.map(|(case, at)| Part::Tile(Rc::new(case.tile), at)));
        if self.size.leave.is_some() {
            parts.push(Part::Tile(Rc::new(tail), self.tail_at));
        }
        let tile = Tile {
            size: self.size,
            parts,
            lanes,
            lane_in: self.lane,
            lane_out: self.lane,
            ..Tile::default()
        };
        tile.with_wires(wires)
    }

    fn link(&self) -> Vec<Wire> {
        let last = self.all.len() - 1;
        if last == 0 {
            return [Some(self.go_straight_in()), self.go_straight_out()]
                .into_iter()
                .flatten()
                .collect();
        }
        let mut wires = vec![self.enter_at_side(0), self.enter_at_side(last)];
        for index in 0..=last {
            if index > 0 && index < last {
                wires.push(self.enter_below(index));
            }
            if self.is_elsewhere(self.all[index].tile.lane_in) {
                wires.push(self.enter_other_lane(index));
            }
        }
        wires.extend(self.link_exits());
        wires
    }

    fn link_exits(&self) -> Vec<Wire> {
        let is_open = |index: &usize| {
            let tile = &self.all[*index].tile;
            tile.size.leave.is_some() && !self.is_elsewhere(tile.lane_in)
        };
        let count = self.all.len();
        let Some(last) = (0..count).rev().find(is_open) else {
            return Vec::new();
        };
        let first = (0..count - 1).find(is_open);
        let mut wires: Vec<Wire> = first
            .and_then(|index| self.leave_at_side(index))
            .into_iter()
            .collect();
        if last > 0 {
            wires.extend(self.leave_at_side(last));
        }
        let between = first.map_or(count, |first| first + 1)..last;
        wires.extend(between.filter_map(|index| self.leave_above(index)));
        let others = (0..count).filter(|index| self.is_elsewhere(self.all[*index].tile.lane_out));
        wires.extend(others.filter_map(|index| self.leave_other_lane(index)));
        wires
    }

    fn is_elsewhere(&self, lane: Option<usize>) -> bool {
        lane.is_some() && self.lane.is_some() && lane != self.lane
    }

    fn entry(&self, index: usize) -> Point {
        self.all[index]
            .tile
            .size
            .entry()
            .translated(self.places[index])
    }

    fn exit(&self, index: usize) -> Option<Point> {
        Some(
            self.all[index]
                .tile
                .size
                .exit()?
                .translated(self.places[index]),
        )
    }

    fn head_bottom(&self) -> Point {
        Point::new(self.head.left, self.head.leave.unwrap_or(0.)).translated(self.head_at)
    }

    fn wire_in(&self, index: usize, points: Vec<Point>, place: TagPlace) -> Wire {
        let case = &self.all[index];
        let snake = Snake::new(&self.strands, points)
            .to(Direction::Down)
            .tagged(case.guard.as_ref(), place);
        Wire::between((self.lane, case.tile.lane_in), vec![snake.into()])
    }

    fn wire_out(&self, index: usize, points: Vec<Point>, head: Direction) -> Wire {
        let case = &self.all[index];
        let snake = Snake::new(&self.strands, points)
            .to(head)
            .tagged(case.after.as_ref(), TagPlace::Middle);
        Wire::between((case.tile.lane_out, self.lane), vec![snake.into()])
    }

    fn go_straight_in(&self) -> Wire {
        let to = self.entry(0);
        self.wire_in(
            0,
            vec![Point::new(to.x, self.head_bottom().y), to],
            self.side,
        )
    }

    fn go_straight_out(&self) -> Option<Wire> {
        let from = self.exit(0)?;
        let to = self.tail.entry().translated(self.tail_at);
        let snake = Snake::new(&self.strands, [Point::new(to.x, from.y), to]).to(Direction::Down);
        Some(Wire::between(
            (self.all[0].tile.lane_out, self.lane),
            vec![snake.into()],
        ))
    }

    /// Into the first or the last case.
    fn enter_at_side(&self, index: usize) -> Wire {
        let side = if index == 0 {
            self.head.left_middle()
        } else {
            self.head.right_middle()
        };
        let (from, to) = (side.translated(self.head_at), self.entry(index));
        let points = if index > 0 && from.x > to.x {
            let (x, y) = (from.x + POINT, from.y + self.head.height);
            vec![
                from,
                Point::new(x, from.y),
                Point::new(x, y),
                Point::new(to.x, y),
                to,
            ]
        } else {
            vec![from, Point::new(to.x, from.y), to]
        };
        self.wire_in(index, points, self.side)
    }

    /// Whether `x` is too far from the first diamond to be reached from its lowest point.
    fn is_beside_head(&self, x: f64) -> bool {
        const MARGIN: f64 = 10.;
        x < self.head_at.x - MARGIN || x > self.head_at.x + self.head.width + MARGIN
    }

    fn enter_below(&self, index: usize) -> Wire {
        let (from, to) = (self.head_bottom(), self.entry(index));
        let points = if self.is_beside_head(to.x) {
            vec![
                Point::new(to.x, self.head.left_middle().y + self.head_at.y),
                to,
            ]
        } else {
            let middle = (from.y * 2. + to.y) / 3.;
            vec![
                from,
                Point::new(from.x, middle),
                Point::new(to.x, middle),
                to,
            ]
        };
        self.wire_in(index, points, TagPlace::Middle)
    }

    fn leave_above(&self, index: usize) -> Option<Wire> {
        let from = self.exit(index)?;
        let to = self.tail.entry().translated(self.tail_at);
        let points = if self.is_beside_head(from.x) {
            vec![
                from,
                Point::new(from.x, self.tail.left_middle().y + self.tail_at.y),
            ]
        } else {
            let middle = (from.y + to.y) / 2.;
            vec![
                from,
                Point::new(from.x, middle),
                Point::new(to.x, middle),
                to,
            ]
        };
        Some(self.wire_out(index, points, Direction::Down))
    }

    fn leave_at_side(&self, index: usize) -> Option<Wire> {
        const NEAR: f64 = 10.;
        let from = self.exit(index)?;
        let place = |point: Point| point.translated(self.tail_at);
        let (left, right) = (
            place(self.tail.left_middle()),
            place(self.tail.right_middle()),
        );
        let (to, head) = match from.x {
            x if x < left.x => (left, Direction::Right),
            x if x > right.x => (right, Direction::Left),
            _ => (place(self.tail.entry()), Direction::Down),
        };
        let points = if head == Direction::Left && to.x > from.x - NEAR {
            let (x, y) = (from.x + POINT, to.y - 8.);
            vec![
                from,
                Point::new(from.x, y),
                Point::new(x, y),
                Point::new(x, to.y),
                to,
            ]
        } else {
            vec![from, Point::new(from.x, to.y), to]
        };
        Some(self.wire_out(index, points, head))
    }

    /// Within a lane straight down from the diamond, and to another lane from its side.
    fn enter_other_lane(&self, index: usize) -> Wire {
        let (from, to) = (self.head_bottom(), self.entry(index));
        let half = (self.head.width / 2., self.head.height / 2.);
        let plain = Snake::new(&self.strands, [from, to]).to(Direction::Down);
        let model = plain
            .clone()
            .tagged(self.all[index].guard.as_ref(), self.side);
        let wire = Wire::between(
            (self.lane, self.all[index].tile.lane_in),
            vec![plain.into()],
        );
        wire.crossing(move |left, right| {
            let (from, to) = (
                Point::new(from.x + left, from.y - half.1),
                Point::new(to.x + right, to.y),
            );
            let side = if from.x > to.x { -half.0 } else { half.0 };
            let points = [
                Point::new(from.x + side, from.y),
                Point::new(to.x, from.y),
                to,
            ];
            vec![model.clone().through(points).into()]
        })
    }

    fn leave_other_lane(&self, index: usize) -> Option<Wire> {
        let from = self.exit(index)?;
        let to = self.tail.entry().translated(self.tail_at);
        let half = (self.tail.width / 2., self.tail.height / 2.);
        let model = Snake::new(&self.strands, []);
        let wire = Wire::between((self.all[index].tile.lane_out, self.lane), Vec::new());
        Some(wire.crossing(move |left, right| {
            let (from, to) = (
                Point::new(from.x + left, from.y),
                Point::new(to.x + right, to.y + half.1),
            );
            let (side, head) = if from.x > to.x {
                (half.0, Direction::Left)
            } else {
                (-half.0, Direction::Right)
            };
            let points = [
                from,
                Point::new(from.x, to.y),
                Point::new(to.x + side, to.y),
            ];
            vec![model.clone().through(points).to(head).into()]
        }))
    }
}
