//! Conditions with several tests, beside or below each other.
//! Translated from PlantUML MIT activitydiagram3/ftile/vcompact/FtileIfLongHorizontal, FtileIfLongVertical. Copyright 2009-2024 Arnaud Roques.
use super::{
    branches::{Branch, Rail, Test},
    canvas::Made,
    maker::{Creole, Maker, set_padded},
    model::{Arm, If, Step},
    nodes::{Diamond, DiamondShape, width_of},
    parallel::stack,
    snake::{Snake, Strand, TagPlace},
    tile::{Exit, Geometry, Part, Tile, Wire},
    worm::Direction,
};
use crate::{
    klimt::as_java_does,
    scene::Point,
    style::Alignment,
    text::{Label, Look},
};
use std::rc::Rc;

/// Between the tests.
const GAP: f64 = 20.;
const LEAST: f64 = 30.;

/// A test with what stands below or beside it.
struct Link {
    head: Geometry,
    head_at: Point,
    tile: Geometry,
    tile_at: Point,
    into: Vec<Strand>,
    out: Vec<Strand>,
    incoming: Vec<Strand>,
    after: Option<Label>,
    label: Option<Label>,
    lanes: (Option<usize>, Option<usize>),
}

impl Link {
    /// The middle of the diamond's right side; its label may stick out further.
    fn right(&self) -> Point {
        let y = (self.head.enter + self.head.leave.unwrap_or(0.)) / 2.;
        Point::new(2. * self.head.left, y).translated(self.head_at)
    }

    fn left(&self) -> Point {
        self.head.left_middle().translated(self.head_at)
    }

    fn below(&self) -> Point {
        Point::new(self.head.left, self.head.leave.unwrap_or(0.)).translated(self.head_at)
    }

    fn entry(&self) -> Point {
        self.tile.entry().translated(self.tile_at)
    }

    fn exit(&self) -> Option<Point> {
        Some(self.tile.exit()?.translated(self.tile_at))
    }
}

/// The arrows of a chain, all drawn within the same tile.
struct Chain<'c> {
    links: Vec<Link>,
    /// The last answer.
    other: Link,
    size: Geometry,
    lane: Option<usize>,
    top: Vec<Strand>,
    side: TagPlace,
    strands: &'c [Strand],
}

impl Maker<'_, '_> {
    pub fn make_chain(&mut self, condition: &If, (test, step): (&Test, &Step)) -> Made<Tile> {
        let mut branches = Vec::new();
        for arm in &condition.arms {
            self.context.budget.item()?;
            branches.push(self.make_branch(arm)?);
        }
        let other = self.make_branch(&condition.last)?;
        let is_vertical = self
            .context
            .pragma("useverticalif")
            .is_some_and(|value| matches!(value.to_ascii_lowercase().as_str(), "true" | "on"));
        match is_vertical {
            true => self.chain_down((condition, branches, other), (test, step)),
            false => self.chain_across((condition, branches, other), (test, step)),
        }
    }

    /// The text of the arrow after an answer, in the font of the tests.
    fn set_after(&mut self, arm: &Arm, test: &Test) -> Made<Option<Label>> {
        let text = arm.after.as_ref().and_then(|link| link.label.as_deref());
        let look = Look::tight(as_java_does(&test.style.font));
        text.map(|text| set_padded(self.context, text, &look))
            .transpose()
    }

    fn chain_across(
        &mut self,
        (condition, branches, other): (&If, Vec<Branch>, Branch),
        (test, step): (&Test, &Step),
    ) -> Made<Tile> {
        let mut heads = self.make_heads((condition, &branches), test)?;
        let last_guard = self.set_label(other.guard.as_deref(), Creole::Full)?;
        if let Some((head, _)) = heads.last_mut() {
            head.east = last_guard;
        }
        let row = Row::of(heads, branches.iter().map(|branch| branch.tile.clone()));
        let tile = other.tile.clone().with_least_width(LEAST);
        let size = row.measure(tile.size);
        let is_open = |tile: &Tile| tile.size.leave.is_some();
        let open = row
            .couples
            .iter()
            .filter(|couple| is_open(&couple.tile))
            .count();
        let other_at = Point::new(
            size.width - tile.size.width,
            (size.height - tile.size.height) / 2.,
        );
        let mut links = Vec::new();
        for ((couple, branch), arm) in row.couples.iter().zip(&branches).zip(&condition.arms) {
            let after = self.set_after(arm, test)?;
            let incoming = self
                .resolve(&arm.incoming)
                .strands_or(&self.strands)
                .to_vec();
            links.push(couple.link((branch.into.clone(), branch.out.clone(), incoming), after));
        }
        let after = self.set_after(&condition.last, test)?;
        let chain = Chain {
            links,
            other: Link {
                head: Geometry::default(),
                head_at: Point::default(),
                tile: tile.size,
                tile_at: other_at,
                into: other.into.clone(),
                out: other.out.clone(),
                incoming: Vec::new(),
                after,
                label: None,
                lanes: (tile.lane_in, tile.lane_out),
            },
            size,
            lane: test.lane,
            top: self.resolve(&step.link).strands_or(&self.strands).to_vec(),
            side: TagPlace::Beside(self.side),
            strands: &self.strands,
        };
        let mut wires = chain.link_across(open);
        let leave = (open > 0 || is_open(&tile)).then_some(size.width / 2.);
        if open > 0 {
            let exits = row.couples.iter().map(|couple| (&couple.tile, couple.x));
            let rail = Rail::new(size, exits.chain([(&tile, other_at.x)]), leave);
            wires.push(rail.into_wire(self.resolve(&condition.exit).strands_or(&self.strands)));
        }
        let mut tiles: Vec<_> = row
            .couples
            .into_iter()
            .map(|couple| (couple.tile, Point::new(couple.x, TOP)))
            .collect();
        tiles.push((tile, other_at));
        let size = Geometry {
            leave: leave.map(|_| size.height),
            ..size
        };
        let breaks = branches
            .iter()
            .zip(&chain.links)
            .map(|(branch, link)| (&branch.tile, link));
        let breaks = breaks
            .chain([(&other.tile, &chain.other)])
            .flat_map(|(tile, link)| find_breaks(tile, link))
            .collect();
        Ok(Tile {
            breaks,
            ..join(tiles, (size, test.lane)).with_wires(wires)
        })
    }

    /// The diamonds of all tests, with the width of the text before each.
    fn make_heads(
        &mut self,
        (condition, branches): (&If, &[Branch]),
        test: &Test,
    ) -> Made<Vec<(Diamond, f64)>> {
        let side = self.find_side("defaulttextalignment", Alignment::Left);
        let mut heads = Vec::new();
        for (arm, branch) in condition.arms.iter().zip(branches) {
            let mut head = Diamond::new(
                DiamondShape::WideHexagon,
                test.paint_in(branch.fill.as_ref()),
                test.lane,
            );
            head.words =
                Some(self.set_words(arm.test.as_deref().unwrap_or_default(), (&test.style, side))?);
            head.north = self.set_label(branch.guard.as_deref(), Creole::Full)?;
            head.west = self.set_label(arm.incoming.label.as_deref(), Creole::Full)?;
            let before = width_of(&head.west);
            heads.push((head, before));
        }
        Ok(heads)
    }

    fn chain_down(
        &mut self,
        (condition, branches, other): (&If, Vec<Branch>, Branch),
        (test, step): (&Test, &Step),
    ) -> Made<Tile> {
        let arrow = self.arrow.clone();
        let side = self.find_side("defaulttextalignment", Alignment::Left);
        let mut west: f64 = 10.;
        let mut heads = Vec::new();
        let mut labels = Vec::new();
        for (arm, branch) in condition.arms.iter().zip(&branches) {
            let mut head = Diamond::new(DiamondShape::WideHexagon, test.paint.clone(), test.lane);
            let style = crate::style::Style {
                maximum_width: None,
                ..arrow.clone()
            };
            head.words =
                Some(self.set_words(arm.test.as_deref().unwrap_or_default(), (&style, side))?);
            head.east = self.set_label(branch.guard.as_deref(), Creole::Full)?;
            let label = self.set_label(arm.incoming.label.as_deref(), Creole::Full)?;
            west = west.max(width_of(&label));
            heads.push(head.into_tile());
            labels.push(label);
        }
        let tiles: Vec<Tile> = branches
            .iter()
            .map(|branch| branch.tile.clone().with_sides(west, 0.))
            .collect();
        let last = other.tile.clone().with_least_width(LEAST);
        let end = Diamond::new(DiamondShape::Bare, test.paint.clone(), test.lane).into_tile();
        let column = Column::of(&heads, &tiles, (last.size, end.size));
        let mut links = Vec::new();
        for (index, label) in labels.into_iter().enumerate() {
            let (head_at, tile_at) = column.places[index];
            links.push(Link {
                head: heads[index].size,
                head_at,
                tile: tiles[index].size,
                tile_at,
                into: branches[index].into.clone(),
                out: Vec::new(),
                incoming: Vec::new(),
                after: None,
                label,
                lanes: (tiles[index].lane_in, tiles[index].lane_out),
            });
        }
        let label = self.set_label(other.guard.as_deref(), Creole::Full)?;
        let chain = Chain {
            links,
            other: Link {
                head: end.size,
                head_at: column.end_at,
                tile: last.size,
                tile_at: column.last_at,
                into: Vec::new(),
                out: Vec::new(),
                incoming: Vec::new(),
                after: None,
                label,
                lanes: (last.lane_in, last.lane_out),
            },
            size: column.size,
            lane: test.lane,
            top: self.resolve(&step.link).strands_or(&self.strands).to_vec(),
            side: TagPlace::Middle,
            strands: &self.strands,
        };
        let wires = chain.link_down();
        let is_open = tiles
            .iter()
            .chain([&last])
            .any(|tile| tile.size.leave.is_some());
        let size = Geometry {
            leave: is_open.then_some(column.size.height),
            ..column.size
        };
        let breaks = branches
            .iter()
            .zip(&chain.links)
            .map(|(branch, link)| (&branch.tile, link));
        let breaks = breaks
            .chain([(&other.tile, &chain.other)])
            .flat_map(|(tile, link)| find_breaks(tile, link))
            .collect();
        let lane = tiles.first().and_then(|tile| tile.lane_in);
        let mut placed: Vec<(Tile, Point)> = tiles
            .into_iter()
            .zip(&column.places)
            .map(|(tile, at)| (tile, at.1))
            .collect();
        placed.extend(
            heads
                .into_iter()
                .zip(&column.places)
                .map(|(head, at)| (head, at.0)),
        );
        placed.extend([(last, column.last_at), (end, column.end_at)]);
        Ok(Tile {
            breaks,
            ..join(placed, (size, lane)).with_wires(wires)
        })
    }
}

/// Where `break` in the steps of an answer ends up.
fn find_breaks<'b>(tile: &'b Tile, link: &'b Link) -> impl Iterator<Item = Exit> + 'b {
    let by = Point::new(
        link.tile_at.x + link.tile.left - tile.size.left,
        link.tile_at.y,
    );
    tile.breaks.iter().map(move |place| place.translated(by))
}

fn join(tiles: Vec<(Tile, Point)>, (size, lane): (Geometry, Option<usize>)) -> Tile {
    let lanes = tiles
        .iter()
        .flat_map(|(tile, _)| tile.lanes.iter().copied())
        .chain(lane)
        .collect();
    let parts = tiles
        .into_iter()
        .map(|(tile, at)| Part::Tile(Rc::new(tile), at))
        .collect();
    Tile {
        size,
        parts,
        lanes,
        lane_in: lane,
        lane_out: lane,
        ..Tile::default()
    }
}

/// Above the tests that stand beside each other.
const TOP: f64 = 25.;

struct Couple {
    tile: Tile,
    x: f64,
    head: Geometry,
    head_x: f64,
    below: Geometry,
    below_x: f64,
    lanes: (Option<usize>, Option<usize>),
}

impl Couple {
    fn link(
        &self,
        (into, out, incoming): (Vec<Strand>, Vec<Strand>, Vec<Strand>),
        after: Option<Label>,
    ) -> Link {
        Link {
            head: self.head,
            head_at: Point::new(self.x + self.head_x, TOP),
            tile: self.below,
            tile_at: Point::new(self.x + self.below_x, TOP + self.head.height),
            into,
            out,
            incoming,
            after,
            label: None,
            lanes: self.lanes,
        }
    }
}

/// Tests beside each other, all with their middle at the same height.
struct Row {
    couples: Vec<Couple>,
    head_height: f64,
    head_leave: f64,
}

impl Row {
    fn of(heads: Vec<(Diamond, f64)>, tiles: impl Iterator<Item = Tile>) -> Self {
        let leave_of = |size: Geometry| size.leave.unwrap_or(0.);
        let lowest = heads
            .iter()
            .map(|(head, _)| leave_of(head.size()))
            .fold(0., f64::max);
        let mut row = Self {
            couples: Vec::new(),
            head_height: 0.,
            head_leave: 0.,
        };
        let mut x = 0.;
        for ((head, before), tile) in heads.into_iter().zip(tiles) {
            let above = (lowest - leave_of(head.size())) / 2.;
            let head = head.into_tile().with_space(above, GAP);
            let below = tile.with_least_width(LEAST);
            row.head_height = row.head_height.max(head.size.height);
            row.head_leave = row.head_leave.max(leave_of(head.size));
            let (head_size, below_size) = (head.size, below.size);
            let lanes = (below.lane_in, below.lane_out);
            let tile = stack(head, below).with_sides(before, 0.);
            let left = tile.size.left;
            let width = tile.size.width;
            row.couples.push(Couple {
                tile,
                x,
                head: head_size,
                head_x: left - head_size.left,
                below: below_size,
                below_x: left - below_size.left,
                lanes,
            });
            x += width + GAP;
        }
        row
    }

    fn measure(&self, other: Geometry) -> Geometry {
        const LEAST_ROOM: f64 = 100.;
        let sizes = self.couples.iter().map(|couple| couple.tile.size);
        let width: f64 = sizes.clone().map(|size| size.width).sum();
        let height = sizes
            .map(|size| size.height)
            .fold(other.height + self.head_height / 2., f64::max);
        let width = width + other.width + GAP * self.couples.len() as f64;
        let height = height + self.head_leave.max(LEAST_ROOM);
        Geometry {
            width,
            height,
            left: width / 2.,
            enter: 0.,
            leave: Some(height),
        }
    }
}

impl Chain<'_> {
    /// `open` tells how many of the steps below the tests go on.
    fn link_across(&self, open: usize) -> Vec<Wire> {
        let (Some(first), Some(last)) = (self.links.first(), self.links.last()) else {
            return Vec::new();
        };
        let mut wires = Vec::new();
        for link in &self.links {
            wires.push(self.go_down(link));
            wires.extend(self.go_out(link, None));
        }
        for pair in self.links.windows(2) {
            let snake = Snake::new(&pair[1].incoming, [pair[0].right(), pair[1].left()])
                .to(Direction::Right);
            wires.push(Wire::between((self.lane, self.lane), vec![snake.into()]));
        }
        let start = Point::new(self.size.left, 0.);
        let entry = first.head.entry().translated(first.head_at);
        let snake =
            Snake::new(&self.top, [start, Point::new(entry.x, 0.), entry]).to(Direction::Down);
        wires.push(Wire::between((None, self.lane), vec![snake.into()]));
        let (from, to) = (last.right(), self.other.entry());
        let snake =
            Snake::new(&self.other.into, [from, Point::new(to.x, from.y), to]).to(Direction::Down);
        wires.push(Wire::between(
            (self.lane, self.other.lanes.0),
            vec![snake.into()],
        ));
        let end = (open == 0).then_some(Point::new(self.size.left, self.size.height));
        wires.extend(self.go_out(&self.other, end));
        wires
    }

    fn go_down(&self, link: &Link) -> Wire {
        const TURN: f64 = 4.;
        let (from, to) = (link.below(), link.entry());
        let snake = Snake::new(&link.into, [from, to]).to(Direction::Down);
        let model = snake.clone();
        Wire::between((self.lane, link.lanes.0), vec![snake.into()]).crossing(move |left, right| {
            let (from, to) = (
                Point::new(from.x + left, from.y),
                Point::new(to.x + right, to.y),
            );
            let turn = from.y + TURN;
            vec![
                model
                    .clone()
                    .through([from, Point::new(from.x, turn), Point::new(to.x, turn), to])
                    .into(),
            ]
        })
    }

    fn go_out(&self, link: &Link, end: Option<Point>) -> Option<Wire> {
        let from = link.exit()?;
        let points = [from, Point::new(from.x, self.size.height)]
            .into_iter()
            .chain(end);
        let snake = Snake::new(&link.out, points)
            .to(Direction::Down)
            .tagged(link.after.as_ref(), self.side);
        Some(Wire::between((link.lanes.1, None), vec![snake.into()]))
    }

    fn link_down(&self) -> Vec<Wire> {
        let (Some(first), Some(last)) = (self.links.first(), self.links.last()) else {
            return Vec::new();
        };
        let snake = |strands: &[Strand], points: Vec<Point>| {
            Snake::new(strands, points).to(Direction::Down)
        };
        let wire = |lanes, snake: Snake| Wire::between(lanes, vec![snake.into()]);
        let mut wires = Vec::new();
        for link in &self.links {
            let from = Point::new(link.head.width, link.head.height / 2.).translated(link.head_at);
            let to = link.entry();
            wires.push(wire(
                (self.lane, link.lanes.0),
                snake(&link.into, vec![from, Point::new(to.x, from.y), to]),
            ));
        }
        for pair in self.links.windows(2) {
            let to = pair[1].head.entry().translated(pair[1].head_at);
            let snake = snake(self.strands, vec![pair[0].below(), to])
                .tagged(pair[1].label.as_ref(), self.side);
            wires.push(wire((self.lane, self.lane), snake));
        }
        wires.extend(
            self.links
                .iter()
                .enumerate()
                .filter_map(|(index, link)| self.go_to_end(index, link)),
        );
        let (from, to) = (
            Point::new(self.size.left, 0.),
            first.head.entry().translated(first.head_at),
        );
        let middle = (from.y + to.y) / 2.;
        let points = vec![
            from,
            Point::new(from.x, middle),
            Point::new(to.x, middle),
            to,
        ];
        wires.push(wire((None, self.lane), snake(&self.top, points)));
        let (from, to) = (last.below(), self.other.entry());
        let into =
            snake(&self.top, turn_before(from, to)).tagged(self.other.label.as_ref(), self.side);
        wires.push(wire((self.lane, self.other.lanes.0), into));
        let end = self.other.head.entry().translated(self.other.head_at);
        wires.extend(self.other.exit().map(|from| {
            wire(
                (self.other.lanes.1, self.lane),
                snake(self.strands, turn_before(from, end)),
            )
        }));
        wires
    }

    /// From an answer to the line on the right, along which the first one goes to the last diamond.
    fn go_to_end(&self, index: usize, link: &Link) -> Option<Wire> {
        const BELOW: f64 = 15.;
        let from = link.exit()?;
        let (right, y) = (self.size.width, from.y + BELOW);
        let mut points = vec![from, Point::new(from.x, y), Point::new(right, y)];
        let end = self
            .other
            .head
            .right_middle()
            .translated(self.other.head_at);
        if index == 0 {
            points.extend([Point::new(right, end.y), end]);
        }
        let head = if index == 0 {
            Direction::Left
        } else {
            Direction::Right
        };
        let snake = Snake::new(self.strands, points).to(head);
        Some(Wire::between((link.lanes.1, self.lane), vec![snake.into()]))
    }
}

/// Across shortly above the end.
fn turn_before(from: Point, to: Point) -> Vec<Point> {
    const ABOVE: f64 = 15.;
    let y = to.y - ABOVE;
    vec![from, Point::new(from.x, y), Point::new(to.x, y), to]
}

/// Tests below each other, with their answers on the right.
struct Column {
    size: Geometry,
    /// Of each test and its answer.
    places: Vec<(Point, Point)>,
    last_at: Point,
    end_at: Point,
}

impl Column {
    fn of(heads: &[Tile], tiles: &[Tile], (last, end): (Geometry, Geometry)) -> Self {
        const TOP: f64 = 30.;
        const LAST_ARROW: f64 = 40.;
        let widest = |tiles: &[Tile]| tiles.iter().map(|tile| tile.size.width).fold(0., f64::max);
        let (first, second) = (widest(heads), widest(tiles));
        let inner: f64 = heads
            .iter()
            .zip(tiles)
            .map(|(head, tile)| head.size.height + tile.size.height)
            .sum();
        let column = Geometry::centered(first + second, TOP + inner);
        let all = column.above(last);
        let height = all.height + GAP * tiles.len() as f64 + LAST_ARROW + end.height;
        let size = Geometry {
            width: all.width,
            height,
            left: all.width / 2.,
            enter: 0.,
            leave: Some(height),
        };
        let mut y = TOP;
        let mut places = Vec::new();
        for (head, tile) in heads.iter().zip(tiles) {
            let head_at = Point::new((first - head.size.width) / 2., y);
            let x = first + (size.width - first - tile.size.width) / 2.;
            places.push((head_at, Point::new(x, y + head.size.height)));
            y += head.size.height + tile.size.height + GAP;
        }
        Self {
            size,
            places,
            last_at: Point::new((size.width - last.width) / 2., y),
            end_at: Point::new((size.width - end.width) / 2., height - end.height),
        }
    }
}
