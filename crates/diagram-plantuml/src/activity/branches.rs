//! Conditions with one test.
//! Translated from PlantUML MIT activitydiagram3/Branch, activitydiagram3/ftile/vcompact/cond/ConditionalBuilder, FtileIfNude, FtileIfWithDiamonds, FtileIfWithLinks, activitydiagram3/ftile/vcompact/FtileIfDown. Copyright 2009-2024 Arnaud Roques.
use super::{
    canvas::{Made, Mark},
    maker::{Creole, Maker, Meeting, TestLook, dress, find_style},
    model::{Arm, Fate, If, Looks, Note, Side, Step, What},
    nodes::{Diamond, DiamondShape, POINT, height_of, width_of},
    notes::Sheet,
    snake::{Snake, Strand},
    tile::{Geometry, Line, Part, Tile, Wire},
    worm::{Direction, Merge},
};
use crate::{
    kit::draw::look_of,
    klimt::Paint,
    scene::{Brush, Point, Rect},
    style::Style,
    text::Label,
};
use std::{collections::BTreeSet, rc::Rc};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Content {
    Nothing,
    /// A single `stop`, `end` or the like, which needs no way of its own.
    End,
    Steps,
}

/// The steps after an answer.
pub(super) struct Branch {
    pub tile: Tile,
    pub content: Content,
    pub guard: Option<String>,
    pub into: Vec<Strand>,
    pub out: Vec<Strand>,
    pub fill: Option<Brush>,
}

/// How the test of a condition looks.
pub(super) struct Test {
    pub style: Style,
    pub paint: Paint,
    pub lane: Option<usize>,
}

impl Test {
    pub fn paint_in(&self, fill: Option<&Brush>) -> Paint {
        let fill = fill.cloned().or_else(|| self.paint.fill.clone());
        Paint {
            fill,
            ..self.paint.clone()
        }
    }
}

/// Takes no more than this below or above a line that is far from everything else.
pub(super) fn keep_room(x: f64, y: f64) -> Line {
    Mark::space(Rect {
        x,
        y,
        width: 5.,
        height: POINT,
    })
    .into()
}

/// Whether the lane is before all of the others.
pub(super) fn is_first(lane: Option<usize>, others: &BTreeSet<usize>) -> bool {
    let is_alone = |lane: usize| others.len() == 1 && others.contains(&lane);
    lane.is_some_and(|lane| !is_alone(lane) && others.first().is_none_or(|first| *first >= lane))
}

impl Maker<'_, '_> {
    pub fn make_test(&self, looks: &Looks, lane: Option<usize>) -> Test {
        let names = ["activity", "diamond"];
        let marked = find_style(self.context, &names, &looks.stereotypes);
        let plain = find_style(self.context, &names, &[]);
        let style = Style {
            line_thickness: plain.line_thickness,
            line_style: plain.line_style,
            ..dress(
                marked,
                &Looks {
                    line: None,
                    text: None,
                    ..looks.clone()
                },
            )
        };
        Test {
            paint: look_of(&style),
            style,
            lane,
        }
    }

    /// The diamond with the words of a test inside or, when they do not go there, above.
    pub fn make_diamond(&self, test: &Test, words: Option<Label>) -> Diamond {
        let new = |shape| Diamond::new(shape, test.paint.clone(), test.lane);
        match self.tests {
            TestLook::Hexagon => Diamond {
                words,
                ..new(DiamondShape::Hexagon)
            },
            TestLook::Diamond => Diamond {
                words,
                ..new(DiamondShape::Square)
            },
            TestLook::TextOutside => Diamond {
                north: words,
                ..new(DiamondShape::Bare)
            },
        }
    }

    pub fn make_branch(&mut self, arm: &Arm) -> Made<Branch> {
        let block = self.make_block(&arm.block)?;
        let tile = Tile {
            link_out: self.resolve(&arm.out),
            ..block
        };
        let content = match &arm.block.steps[..] {
            [] => Content::Nothing,
            [step] if is_end(step) => Content::End,
            _ => Content::Steps,
        };
        let guard = self.resolve(&arm.guard);
        let into = match (content, guard.strands.is_empty()) {
            (Content::Nothing, _) => tile.link_out.strands_or(&self.strands).to_vec(),
            (_, false) => guard.strands,
            _ => tile.link_in.strands_or(&self.strands).to_vec(),
        };
        let after = arm.after.as_ref().unwrap_or(&arm.out);
        Ok(Branch {
            content,
            guard: tile.link_in.label.clone().or(guard.label),
            into,
            out: self.resolve(after).strands_or(&self.strands).to_vec(),
            fill: arm.fill.clone(),
            tile,
        })
    }

    pub fn make_condition(&mut self, condition: &If, step: &Step) -> Made<Tile> {
        let [arm, rest @ ..] = &condition.arms[..] else {
            return Ok(Tile::in_lane(step.lane, Geometry::centered(0., 0.)));
        };
        let looks = Looks {
            fill: arm.fill.clone(),
            ..step.looks.clone()
        };
        let test = self.make_test(&looks, step.lane);
        if !rest.is_empty() {
            return self.make_chain(condition, (&test, step));
        }
        let (first, second) = (self.make_branch(arm)?, self.make_branch(&condition.last)?);
        let side = test.style.align;
        let words = self.set_words(arm.test.as_deref().unwrap_or_default(), (&test.style, side))?;
        let diamond = self.make_diamond(&test, Some(words));
        let diamond = Diamond {
            link: step.looks.link.clone(),
            ..diamond
        };
        use Content::{End, Nothing, Steps};
        match (first.content, second.content) {
            (Steps, Nothing | End) | (Nothing, End) => {
                self.make_detour((diamond, &test), [first, second], &step.notes)
            }
            (Nothing | End, Steps) | (End, Nothing) => {
                self.make_detour((diamond, &test), [second, first], &step.notes)
            }
            _ => self.make_fork((diamond, &test), [first, second], &step.notes),
        }
    }

    fn set_guards(&mut self, branches: &[Branch; 2]) -> Made<[Option<Label>; 2]> {
        let [first, second] = branches.each_ref().map(|branch| branch.guard.clone());
        Ok([
            self.set_label(first.as_deref(), Creole::Wrapped)?,
            self.set_label(second.as_deref(), Creole::Wrapped)?,
        ])
    }

    /// Where the branches meet, with the texts of the arrows out of them.
    fn make_meeting(&mut self, test: &Test, [first, second]: &[Branch; 2]) -> Made<Diamond> {
        let fill = second.fill.as_ref();
        let mut diamond = Diamond::new(DiamondShape::Bare, test.paint_in(fill), test.lane);
        diamond.west = self.set_side_label(first.tile.link_out.label.as_deref(), Creole::Simple)?;
        diamond.east =
            self.set_side_label(second.tile.link_out.label.as_deref(), Creole::Simple)?;
        Ok(diamond)
    }

    fn make_tail(
        &mut self,
        test: &Test,
        branches: &[Branch; 2],
        turn: fn(Diamond) -> Diamond,
    ) -> Made<Tail> {
        let empty = |height: f64| Tile::in_lane(test.lane, Geometry::centered(0., height));
        let is_open = |branch: &Branch| branch.tile.size.leave.is_some();
        Ok(match (self.meeting, branches.iter().all(is_open)) {
            (Meeting::Line, _) => Tail {
                tile: empty(POINT),
                label: 0.,
            },
            (_, false) => Tail {
                tile: empty(POINT / 2.),
                label: 0.,
            },
            _ => {
                let diamond = turn(self.make_meeting(test, branches)?);
                let label = height_of(&diamond.west).max(height_of(&diamond.east));
                Tail {
                    tile: diamond.into_tile(),
                    label,
                }
            }
        })
    }

    /// Both branches beside each other below the test.
    fn make_fork(
        &mut self,
        (head, test): (Diamond, &Test),
        branches: [Branch; 2],
        notes: &[Note],
    ) -> Made<Tile> {
        let guards = self.set_guards(&branches)?;
        let tail = self.make_tail(test, &branches, |diamond| diamond)?;
        let sizes = guards
            .each_ref()
            .map(|guard| (width_of(guard), height_of(guard)));
        let [west, east] = guards;
        let head = Diamond { west, east, ..head }.into_tile();
        let ways = [0, 1].map(|index| Way::of(&branches[index]));
        let arms = branches.map(|branch| widen(branch.tile));
        let mut lanes: BTreeSet<usize> = arms
            .iter()
            .flat_map(|arm| arm.lanes.iter().copied())
            .collect();
        lanes.extend(test.lane);
        let are_open = arms.iter().all(|arm| arm.size.leave.is_some());
        let (above, below) = match (lanes.len() > 1, are_open) {
            (true, _) => (20., 10.),
            (false, true) => (10., 6.),
            (false, false) => (10., 0.),
        };
        let mut frame = Frame {
            head: head.size,
            arms: arms.each_ref().map(|arm| arm.size),
            tail: tail.tile.size,
            above,
            below: below + tail.label,
            note: Point::default(),
            spare: 0.,
        };
        let mut parts = self.place_notes(&mut frame, notes)?;
        let size = frame.measure();
        parts.push(Part::Tile(Rc::new(head), frame.place_head()));
        let breaks = arms.iter().enumerate().flat_map(|(index, arm)| {
            arm.breaks
                .iter()
                .map(move |place| place.translated(frame.place_arm(index)))
        });
        let breaks = breaks.collect();
        let fork = Fork {
            frame,
            size,
            lane: test.lane,
            ways,
            lanes: arms.each_ref().map(|arm| (arm.lane_in, arm.lane_out)),
        };
        let wires = self.link_fork(&fork, &arms);
        for (index, arm) in arms.into_iter().enumerate() {
            parts.push(Part::Tile(Rc::new(arm), frame.place_arm(index)));
        }
        parts.push(Part::Tile(Rc::new(tail.tile), frame.place_tail()));
        let leave = size
            .leave
            .filter(|_| frame.arms.iter().any(|arm| arm.leave.is_some()));
        let size = Geometry { leave, ..size };
        let tile = Tile {
            size,
            parts,
            lanes,
            breaks,
            lane_in: test.lane,
            lane_out: test.lane,
            ..Tile::default()
        };
        let tile = tile.with_wires(wires);
        let place = frame.place_head().x;
        let left = (sizes[0].0 - place).max(0.);
        let right = (place + frame.head.width + sizes[1].0 - size.width).max(0.);
        let higher = (sizes[0].1.max(sizes[1].1) - frame.head.height).max(0.);
        let breaks = tile.list_breaks();
        Ok(tile
            .with_sides(left, right)
            .with_space(higher, 0.)
            .with_breaks_of(&breaks))
    }

    /// Notes stand above the branches, on both sides of the test.
    fn place_notes(&mut self, frame: &mut Frame, notes: &[Note]) -> Made<Vec<Part>> {
        let mut sheets: [Option<Sheet>; 2] = [None, None];
        for note in notes {
            let sheet = &mut sheets[usize::from(note.side == Side::Right)];
            if sheet.is_none() {
                *sheet = Some(self.set_loose_note(note)?);
                let size = sheet
                    .as_ref()
                    .map_or((0., 0.), |sheet| (sheet.width, sheet.height));
                frame.make_room(note.side, size);
            }
        }
        let head = frame.place_head().x;
        let [left, right] = sheets;
        let left = left.map(|sheet| (head - sheet.width, sheet));
        let right = right.map(|sheet| (head + frame.head.width, sheet));
        let parts = [left, right].into_iter().flatten();
        Ok(parts
            .map(|(x, sheet)| Part::Ink(Rc::new(sheet.draw(None)), Point::new(x, 0.)))
            .collect())
    }

    pub fn set_loose_note(&mut self, note: &Note) -> Made<Sheet> {
        let looks = Looks {
            stereotypes: Vec::new(),
            ..note.looks.clone()
        };
        let side = self.find_note_side();
        self.set_note(&note.text, (&looks, side))
    }

    fn link_fork(&self, fork: &Fork, arms: &[Tile; 2]) -> Vec<Wire> {
        let mut wires = vec![fork.enter(0), fork.enter(1)];
        let open: Vec<usize> = [0, 1]
            .into_iter()
            .filter(|index| arms[*index].size.leave.is_some())
            .collect();
        match (self.meeting, &open[..]) {
            (_, []) => {}
            (_, [only]) => wires.extend(fork.leave_alone(*only)),
            (Meeting::Diamond, _) => {
                wires.extend(open.iter().filter_map(|index| fork.leave(*index)))
            }
            (Meeting::Line, _) => {
                let exits = open
                    .iter()
                    .map(|index| (&arms[*index], fork.frame.place_arm(*index).x));
                let rail = Rail::new(fork.size, exits, None);
                wires.extend(
                    open.iter()
                        .filter_map(|index| fork.drop(*index, &self.strands)),
                );
                wires.push(rail.into_wire(&self.strands));
            }
        }
        wires
    }
}

fn is_end(step: &Step) -> bool {
    match step.what {
        What::Action { .. } => step.fate == Fate::Detached,
        What::Spot(_) => true,
        What::Stop | What::End => step.notes.is_empty(),
        _ => false,
    }
}

/// With the least width of a branch and room beside it.
fn widen(tile: Tile) -> Tile {
    const LEAST: f64 = 30.;
    const SIDE: f64 = 10.;
    let breaks = tile.list_breaks();
    tile.with_least_width(LEAST)
        .with_sides(SIDE, SIDE)
        .with_breaks_of(&breaks)
}

struct Tail {
    tile: Tile,
    /// The height of the texts beside it.
    label: f64,
}

/// The colours of the arrows of a branch.
struct Way {
    into: Vec<Strand>,
    out: Vec<Strand>,
    content: Content,
}

impl Way {
    fn of(branch: &Branch) -> Self {
        Self {
            into: branch.into.clone(),
            out: branch.out.clone(),
            content: branch.content,
        }
    }
}

/// Where the parts of a condition with two branches are.
#[derive(Clone, Copy)]
struct Frame {
    head: Geometry,
    arms: [Geometry; 2],
    tail: Geometry,
    /// Between the test and the branches.
    above: f64,
    below: f64,
    /// Room for notes on the left and on the top.
    note: Point,
    /// Room for notes on the right.
    spare: f64,
}

impl Frame {
    fn measure(&self) -> Geometry {
        const SIDES: f64 = 20.;
        let [first, second] = self.arms;
        let inner = (first.right() + second.left).max(self.head.width + SIDES);
        let height = self.note.y + first.height.max(second.height);
        let arms = Geometry {
            width: self.note.x + first.left + inner + second.right() + self.spare,
            height,
            left: self.note.x + first.left + inner / 2.,
            enter: self.note.y,
            leave: Some(height),
        };
        let all = self.head.above(arms).above(self.tail);
        let more = self.above + self.below;
        Geometry {
            height: all.height + more,
            leave: all.leave.map(|leave| leave + more),
            enter: all.enter + self.note.y,
            ..all
        }
    }

    fn place_head(&self) -> Point {
        Point::new(self.measure().left - self.head.left, self.note.y)
    }

    fn place_arm(&self, index: usize) -> Point {
        let x = match index {
            0 => self.note.x,
            _ => self.measure().width - self.arms[1].width - self.spare,
        };
        Point::new(x, self.note.y + self.head.height + self.above)
    }

    fn place_tail(&self) -> Point {
        let size = self.measure();
        Point::new(
            size.left - self.tail.width / 2.,
            size.height - self.tail.height,
        )
    }

    fn make_room(&mut self, side: Side, (width, height): (f64, f64)) {
        let place = self.place_head().x;
        match side {
            Side::Left if width > place => self.note.x = width - place,
            Side::Right => {
                self.spare =
                    (place + self.head.width + width - self.measure().width).max(self.spare)
            }
            Side::Left => {}
        }
        self.note.y = self.note.y.max(height);
    }
}

/// What the arrows of a condition with two branches need.
struct Fork {
    frame: Frame,
    size: Geometry,
    lane: Option<usize>,
    ways: [Way; 2],
    /// Of each branch, where it starts and where it ends.
    lanes: [(Option<usize>, Option<usize>); 2],
}

impl Fork {
    /// From the test to a branch.
    fn enter(&self, index: usize) -> Wire {
        const DOWN: f64 = 0.75;
        let head = self.frame.head;
        let side = if index == 0 {
            head.left_middle()
        } else {
            head.right_middle()
        };
        let from = side.translated(self.frame.place_head());
        let to = self.frame.arms[index]
            .entry()
            .translated(self.frame.place_arm(index));
        let way = &self.ways[index];
        let mut snake = Snake::new(&way.into, [from, Point::new(to.x, from.y), to]);
        snake.end = (way.content != Content::Nothing).then_some(Direction::Down);
        let model = snake.clone().merging(Merge::Limited);
        let lanes = (self.lane, self.lanes[index].0);
        Wire::between(lanes, vec![snake.into()]).crossing(move |left, right| {
            let (mut start, end) = (
                Point::new(from.x + left, from.y),
                Point::new(to.x + right, to.y),
            );
            let mut lines = Vec::new();
            if (from.x > to.x) != (start.x > end.x) {
                let x = start.x + if from.x > to.x { -POINT } else { POINT };
                let corner = Point::new(x, start.y + head.height * DOWN);
                let mut detour = model
                    .clone()
                    .through([start, Point::new(x, start.y), corner]);
                detour.end = None;
                lines.push(detour.merging(Merge::Full).into());
                start = corner;
            }
            lines.push(
                model
                    .clone()
                    .through([start, Point::new(end.x, start.y), end])
                    .into(),
            );
            lines
        })
    }

    fn find_exit(&self, index: usize) -> Option<Point> {
        Some(
            self.frame.arms[index]
                .exit()?
                .translated(self.frame.place_arm(index)),
        )
    }

    /// From a branch to the diamond where both meet.
    fn leave(&self, index: usize) -> Option<Wire> {
        const NEAR: f64 = 1.5 * POINT;
        let from = self.find_exit(index)?;
        let tail = self.frame.tail;
        let side = if index == 0 {
            tail.left_middle()
        } else {
            tail.right_middle()
        };
        let to = side.translated(self.frame.place_tail());
        let way = &self.ways[index];
        let (head, delta) = if to.x > from.x {
            (Direction::Right, -NEAR)
        } else {
            (Direction::Left, NEAR)
        };
        let mut snake = Snake::new(&way.out, [from, Point::new(from.x, to.y), to]).to(head);
        snake.emphasis = (way.content == Content::Nothing).then_some(Direction::Down);
        let last = Snake::new(&way.out, []).to(head).merging(Merge::Limited);
        let first = Snake::new(&way.out, []).merging(Merge::Limited);
        let wire = Wire::between((self.lanes[index].1, self.lane), vec![snake.into()]);
        Some(wire.crossing(move |left, right| {
            let (start, end) = (
                Point::new(from.x + left, from.y),
                Point::new(to.x + right, to.y),
            );
            let is_same_way = (from.x > to.x) == (start.x > end.x);
            let near = Point::new(
                end.x + delta,
                if is_same_way { end.y } else { end.y - NEAR },
            );
            let turn = if is_same_way {
                (start.y + end.y) / 2.
            } else {
                near.y
            };
            let way = [
                start,
                Point::new(start.x, turn),
                Point::new(near.x, turn),
                near,
            ];
            let end = [near, Point::new(near.x, end.y), end];
            vec![
                first.clone().through(way).into(),
                last.clone().through(end).into(),
            ]
        }))
    }

    /// From the only branch that goes on to the end of the condition.
    fn leave_alone(&self, index: usize) -> Option<Wire> {
        let from = self.find_exit(index)?;
        let end = Point::new(self.size.left, self.size.height);
        let way = &self.ways[index];
        let mut snake = Snake::new(&way.out, [from, Point::new(from.x, end.y), end]);
        snake.emphasis = (way.content == Content::Nothing).then_some(Direction::Down);
        let model = Snake::new(&way.out, []).merging(Merge::Limited);
        let wire = Wire::between((self.lanes[index].1, self.lane), vec![snake.into()]);
        Some(wire.crossing(move |left, right| {
            let (from, x, y) = (
                Point::new(from.x + left, from.y),
                end.x + right,
                end.y - POINT,
            );
            let points = [
                from,
                Point::new(from.x, y),
                Point::new(x, y),
                Point::new(x, end.y),
            ];
            vec![model.clone().through(points).into()]
        }))
    }

    /// From a branch straight down to the line where both meet.
    fn drop(&self, index: usize, strands: &[Strand]) -> Option<Wire> {
        let from = self.find_exit(index)?;
        let snake =
            Snake::new(strands, [from, Point::new(from.x, self.size.height)]).to(Direction::Down);
        Some(Wire::between(
            (self.lanes[index].1, None),
            vec![snake.into()],
        ))
    }
}

/// The line on which several branches end.
pub(super) struct Rail {
    width: f64,
    y: f64,
    /// Where each branch arrives, and in which lane.
    exits: Vec<(Option<usize>, f64)>,
    /// Where the flow goes on.
    leave: Option<f64>,
}

impl Rail {
    /// `exits` are the branches with their places from the left.
    pub fn new<'t>(
        size: Geometry,
        exits: impl Iterator<Item = (&'t Tile, f64)>,
        leave: Option<f64>,
    ) -> Self {
        let exits = exits.filter(|(tile, _)| tile.size.leave.is_some());
        let exits = exits.map(|(tile, x)| {
            let lane = tile.lane_out.filter(|lane| tile.lanes.contains(lane));
            (lane, x + tile.size.left)
        });
        Self {
            width: size.width,
            y: size.height,
            exits: exits.collect(),
            leave,
        }
    }

    pub fn into_wire(self, strands: &[Strand]) -> Wire {
        let model = Snake::new(strands, []).merging(Merge::Never);
        let places = self.exits.iter().map(|(_, x)| *x).chain(self.leave);
        let ends = find_span((self.width / 2., self.width / 2.), places);
        let draw = move |(from, to): (f64, f64), y: f64| -> Vec<Line> {
            vec![
                model
                    .clone()
                    .through([Point::new(from, y), Point::new(to, y)])
                    .into(),
            ]
        };
        let plain = draw(ends, self.y);
        Wire::between((None, None), plain).seen_by_lane(move |lane| {
            self.find_ends_in(lane)
                .map_or_else(Vec::new, |ends| draw(ends, self.y))
        })
    }

    fn find_ends_in(&self, lane: usize) -> Option<(f64, f64)> {
        let lanes = || self.exits.iter().filter_map(|(lane, _)| *lane);
        let (first, last) = (lanes().min()?, lanes().max()?);
        if lane < first || lane > last {
            return None;
        }
        let start = if lane == first { self.width } else { 0. };
        let end = if lane == last { 0. } else { self.width };
        let own = self.exits.iter().filter(|(exit, _)| *exit == Some(lane));
        Some(find_span(
            (start, end),
            own.map(|(_, x)| *x).chain(self.leave),
        ))
    }
}

fn find_span(ends: (f64, f64), places: impl Iterator<Item = f64>) -> (f64, f64) {
    places.fold(ends, |(from, to), x| (from.min(x), to.max(x)))
}

/// A test with one branch below it, and a way around that or an end beside it.
struct Detour {
    head: Geometry,
    then: Geometry,
    tail: Geometry,
    stop: Option<Geometry>,
    /// Height of the text between the test and the branch.
    south: f64,
    /// Width of the text on the way to the end beside the test.
    east: f64,
    note: (f64, f64),
}

impl Detour {
    /// Between the test and the end beside it.
    fn find_gap(&self) -> f64 {
        self.stop
            .map_or(0., |stop| stop.width.max(self.east + stop.width / 2.))
    }

    fn measure(&self) -> Geometry {
        let all = self.head.above(self.then).above(self.tail);
        let height = all.height + 3. * POINT + POINT.max(self.south) + self.note.1;
        let supply = (self.note.0 - all.left).max(0.);
        let stop = self.stop.map_or(0., |stop| stop.width + self.find_gap());
        let left = if supply > 0. {
            self.note.0 + self.head.left
        } else {
            all.left
        };
        let is_over = self.then.leave.is_none() && self.stop.is_some();
        Geometry {
            width: supply + all.width + POINT + stop,
            height,
            left,
            enter: self.head.enter + self.note.1,
            leave: (!is_over).then_some(height),
        }
    }

    fn place_head(&self) -> Point {
        Point::new(self.measure().left - self.head.left, self.note.1)
    }

    fn place_then(&self) -> Point {
        let size = self.measure();
        let above = self.note.1 + self.head.height;
        let space = size.height - above - self.tail.height - self.then.height;
        Point::new(size.left - self.then.left, above + space / 2.)
    }

    fn place_tail(&self) -> Point {
        let size = self.measure();
        Point::new(size.left - self.tail.left, size.height - self.tail.height)
    }

    fn place_stop(&self, stop: Geometry) -> Point {
        let head = self.head;
        let y = head.enter + (head.height - head.enter - stop.height) / 2.;
        Point::new(
            self.measure().left - head.left + head.width + self.find_gap(),
            y,
        )
    }

    fn find_middle(size: Geometry, x: f64) -> Point {
        Point::new(x, size.enter + (size.leave.unwrap_or(0.) - size.enter) / 2.)
    }

    /// To the side of the test, then down and back to the middle of the tail.
    fn go_around(&self, strands: &[Strand], to: Point) -> Vec<Line> {
        let from = Self::find_middle(self.head, self.head.width).translated(self.place_head());
        let x = (from.x + POINT).max(self.place_then().x + self.then.width);
        let points = [from, Point::new(x, from.y), Point::new(x, to.y), to];
        let snake = Snake::new(strands, points)
            .to(Direction::Left)
            .emphasized(Direction::Down);
        vec![keep_room(to.x, to.y - POINT), snake.into()]
    }

    fn go_around_left(&self, strands: &[Strand]) -> Vec<Line> {
        let from = Self::find_middle(self.head, 0.).translated(self.place_head());
        let to = Self::find_middle(self.tail, 0.).translated(self.place_tail());
        let x = (from.x - POINT).min(self.place_then().x);
        let points = [from, Point::new(x, from.y), Point::new(x, to.y), to];
        let snake = Snake::new(strands, points)
            .to(Direction::Right)
            .emphasized(Direction::Down);
        vec![keep_room(to.x, to.y - POINT), snake.into()]
    }

    /// Around the branch to the line where both ways end, and that line.
    fn go_to_line(&self, strands: &[Strand]) -> [Vec<Line>; 2] {
        let from = Self::find_middle(self.head, self.head.width).translated(self.place_head());
        let to = Self::find_middle(self.tail, self.tail.width).translated(self.place_tail());
        let x = (from.x + POINT).max(self.place_then().x + self.then.width);
        let down = Snake::new(strands, [from, Point::new(x, from.y), Point::new(x, to.y)])
            .to(Direction::Down);
        let end = Point::new(to.x, self.measure().height);
        let line = Snake::new(strands, [Point::new(x, to.y), to, end]).merging(Merge::Never);
        [
            vec![keep_room(x, to.y - POINT), down.into()],
            vec![line.into()],
        ]
    }
}

fn swap_sides(tail: Diamond) -> Diamond {
    Diamond {
        north: tail.west,
        west: None,
        ..tail
    }
}

impl Maker<'_, '_> {
    /// `branches` starts with the one that stands below the test.
    fn make_detour(
        &mut self,
        (head, test): (Diamond, &Test),
        branches: [Branch; 2],
        notes: &[Note],
    ) -> Made<Tile> {
        let [south, east] = self.set_guards(&branches)?;
        let tail = self.make_tail(test, &branches, swap_sides)?.tile;
        let [main, other] = branches;
        let (into, out) = (
            main.tile.link_in.strands_or(&self.strands).to_vec(),
            main.tile.link_out.strands_or(&self.strands).to_vec(),
        );
        let around = other.out;
        let stop = (other.content == Content::End).then_some(other.tile);
        let then = widen(main.tile);
        let is_square = head.shape == DiamondShape::Square;
        let note = match notes {
            [note] => Some(self.set_loose_note(note)?),
            _ => None,
        };
        let has_diamond = tail.size.width > 0.;
        let tail = if stop.is_some() {
            Tile::in_lane(None, Geometry::centered(0., 0.))
        } else {
            tail
        };
        let mut detour = Detour {
            head: head.size(),
            then: then.size,
            tail: tail.size,
            stop: stop.as_ref().map(|stop| stop.size),
            south: if is_square { 0. } else { height_of(&south) },
            east: if is_square { 0. } else { width_of(&east) },
            note: note
                .as_ref()
                .map_or((0., 0.), |note| (note.width, note.height)),
        };
        let is_leftmost = is_first(test.lane, &then.lanes) && has_diamond;
        let is_mirrored = is_leftmost && stop.is_none() && head.shape == DiamondShape::Hexagon;
        let (east, west) = if is_mirrored {
            (None, east)
        } else {
            (east, None)
        };
        let head = Diamond {
            south,
            east,
            west,
            ..head
        }
        .into_tile();
        detour.head = head.size;
        let ways = match (&stop, then.size.leave.is_some(), self.meeting) {
            (Some(stop), ..) => vec![self.go_beside(&detour, stop, &around)],
            (_, false, _) => {
                let size = detour.measure();
                vec![detour.go_around(&around, Point::new(size.left, size.height))]
            }
            (_, _, Meeting::Line) => detour.go_to_line(&around).to_vec(),
            _ if is_leftmost => vec![detour.go_around_left(&around)],
            _ => {
                let to = Detour::find_middle(detour.tail, detour.tail.width)
                    .translated(detour.place_tail());
                vec![detour.go_around(&around, to)]
            }
        };
        let lane = test.lane;
        let mut wires = vec![detour.enter(&into, (lane, then.lane_in))];
        let end = stop.as_ref().map_or(lane, |stop| stop.lane_in);
        wires.extend(
            ways.into_iter()
                .map(|lines| Wire::between((lane, end), lines)),
        );
        wires.extend(detour.leave(&out, ((then.lane_out, tail.lane_in), self.meeting)));
        Ok(detour.join([head, then, tail], (stop, note), wires))
    }

    fn go_beside(&self, detour: &Detour, stop: &Tile, strands: &[Strand]) -> Vec<Line> {
        let from = detour.head.right_middle().translated(detour.place_head());
        let to = Point::new(0., stop.size.height / 2.).translated(detour.place_stop(stop.size));
        vec![Snake::new(strands, [from, to]).to(Direction::Right).into()]
    }
}

type Lanes = (Option<usize>, Option<usize>);

impl Detour {
    fn enter(&self, strands: &[Strand], lanes: Lanes) -> Wire {
        let from =
            Point::new(self.head.left, self.head.leave.unwrap_or(0.)).translated(self.place_head());
        let to = self.then.entry().translated(self.place_then());
        let snake = Snake::new(strands, [from, to]).to(Direction::Down);
        cross_in_middle(snake, (from, to), lanes)
    }

    fn leave(&self, strands: &[Strand], (lanes, meeting): (Lanes, Meeting)) -> Option<Wire> {
        let from = self.then.exit()?.translated(self.place_then());
        let to = self.tail.entry().translated(self.place_tail());
        let end = match meeting {
            Meeting::Diamond => to,
            Meeting::Line => {
                Self::find_middle(self.tail, self.tail.width).translated(self.place_tail())
            }
        };
        let snake = Snake::new(strands, [from, end]).to(Direction::Down);
        Some(cross_in_middle(snake, (from, to), lanes))
    }

    fn join(
        &self,
        [head, then, tail]: [Tile; 3],
        (stop, note): (Option<Tile>, Option<Sheet>),
        wires: Vec<Wire>,
    ) -> Tile {
        let lane = head.lane_in;
        let mut lanes = then.lanes.clone();
        lanes.extend(lane);
        let lane_out = if stop.is_some() { then.lane_out } else { lane };
        let breaks = then
            .breaks
            .iter()
            .map(|place| place.translated(self.place_then()))
            .collect();
        let note = note.map(|note| {
            let x = self.place_head().x - note.width;
            Part::Ink(Rc::new(note.draw(None)), Point::new(x, 0.))
        });
        let mut parts: Vec<Part> = note.into_iter().collect();
        parts.push(Part::Tile(Rc::new(then), self.place_then()));
        parts.push(Part::Tile(Rc::new(head), self.place_head()));
        parts.push(match stop {
            Some(stop) => {
                let at = self.place_stop(stop.size);
                Part::Tile(Rc::new(stop), at)
            }
            None => Part::Tile(Rc::new(tail), self.place_tail()),
        });
        let tile = Tile {
            size: self.measure(),
            parts,
            lanes,
            breaks,
            lane_in: lane,
            lane_out,
            ..Tile::default()
        };
        tile.with_wires(wires)
    }
}

/// Between lanes the arrow goes across half way down.
pub(super) fn cross_in_middle(snake: Snake, (from, to): (Point, Point), lanes: Lanes) -> Wire {
    let model = snake.clone();
    Wire::between(lanes, vec![snake.into()]).crossing(move |left, right| {
        let (from, to) = (
            Point::new(from.x + left, from.y),
            Point::new(to.x + right, to.y),
        );
        let middle = (from.y + to.y) / 2.;
        let points = [
            from,
            Point::new(from.x, middle),
            Point::new(to.x, middle),
            to,
        ];
        vec![model.clone().through(points).into()]
    })
}
