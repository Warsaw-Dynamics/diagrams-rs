//! Loops with their test below the steps.
//! Translated from PlantUML MIT activitydiagram3/InstructionRepeat, activitydiagram3/ftile/vcompact/FtileFactoryDelegatorRepeat, FtileRepeat. Copyright 2009-2024 Arnaud Roques.
use super::{
    branches::{Test, cross_in_middle, is_first},
    canvas::Made,
    maker::{Column, Creole, Maker, TestLook},
    model::{Looks, Repeat, Step},
    nodes::{Diamond, DiamondShape, POINT},
    snake::{Snake, Strand, TagPlace},
    tile::{Arrow, Exit, Geometry, Part, Tile, Wire},
    worm::Direction,
};
use crate::{scene::Point, style::Style, text::Label};
use std::rc::Rc;

type Lanes = (Option<usize>, Option<usize>);

struct Loop {
    entry: Geometry,
    inner: Geometry,
    test: Geometry,
    back: Option<Geometry>,
    /// The width of the test's text when that stands beside the diamond.
    words: f64,
    side: TagPlace,
}

/// The way back from the test to the start.
struct Return<'r> {
    arrow: &'r Arrow,
    label: Option<Label>,
    strands: &'r [Strand],
}

impl Maker<'_, '_> {
    pub fn make_repeat(&mut self, repeated: &Repeat, step: &Step) -> Made<Tile> {
        let block = self.make_block(&repeated.block)?;
        let inner = Tile {
            link_out: self.resolve(&repeated.last),
            ..block
        };
        let start = self.make_test(&fill_only(&step.looks), step.lane);
        let looks = &repeated.test_looks;
        let looks = if looks.fill.is_none() && looks.stereotypes.is_empty() {
            &step.looks
        } else {
            looks
        };
        let lane = match self.tests {
            TestLook::Hexagon => repeated.lane_out,
            _ => step.lane,
        };
        let end = self.make_test(&fill_only(looks), lane);
        let entry = match &repeated.entry {
            Some(text) => {
                let looks = Looks {
                    fill: Some(start.style.background.clone()),
                    ..step.looks.clone()
                };
                self.make_action((repeated.entry_shape, text), &looks, step.lane)?
            }
            None => Diamond::new(DiamondShape::Bare, start.paint.clone(), start.lane).into_tile(),
        };
        let back_lane = repeated
            .backward
            .as_ref()
            .and_then(|backward| backward.lane);
        let back = self.make_backward(repeated.backward.as_ref(), back_lane)?;
        let is_back_before = back.is_some()
            && back_lane
                .zip(repeated.lane_out)
                .is_some_and(|(back, out)| back < out);
        let (test, words) =
            self.make_repeat_test(repeated, (&end, is_back_before.then_some(Direction::Left)))?;
        let place = Loop {
            entry: entry.size,
            inner: inner.size,
            test: test.size,
            back: back.as_ref().map(|back| back.size),
            words,
            side: TagPlace::Beside(self.side),
        };
        let mut wires = self.link_inner(&place, (&entry, &inner, &test))?;
        let ways = repeated.back.each_ref().map(|link| self.resolve(link));
        wires.extend(match &back {
            Some(back) => self.go_over(&place, (&test, back, &entry), &ways)?,
            None => vec![self.go_back(&place, (step.lane, repeated.lane_out, &inner), &ways[0])?],
        });
        let breaks: Vec<Exit> = inner
            .breaks
            .iter()
            .map(|at| at.translated(place.place_inner()))
            .collect();
        let tile = Tile {
            breaks,
            ..place
                .join([Some(inner), Some(entry), Some(test), back])
                .with_wires(wires)
        };
        let tile = Tile {
            lane_in: step.lane,
            ..tile
        };
        self.end_breaks(tile, (&end, step.lane))
    }

    /// The test, and how wide its words are when they stand beside it.
    fn make_repeat_test(
        &mut self,
        repeated: &Repeat,
        (test, back): (&Test, Option<Direction>),
    ) -> Made<(Tile, f64)> {
        let is_hexagon = self.tests == TestLook::Hexagon;
        if is_hexagon && repeated.is_final && repeated.test.is_none() {
            return Ok((Tile::in_lane(None, Geometry::centered(0., 0.)), 0.));
        }
        let style = if is_hexagon { &test.style } else { &self.arrow };
        let style = Style {
            maximum_width: None,
            ..style.clone()
        };
        let words = self.set_question(repeated.test.as_deref(), &style)?;
        if self.tests == TestLook::TextOutside {
            let width = words.as_ref().map_or(0., |words| words.width);
            let diamond = Diamond::new(DiamondShape::Bare, test.paint.clone(), test.lane);
            return Ok((
                Diamond {
                    east: words,
                    ..diamond
                }
                .into_tile(),
                width,
            ));
        }
        let yes = self.set_label(repeated.yes.as_deref(), Creole::Full)?;
        let south = self.set_label(repeated.out.as_deref(), Creole::Full)?;
        let (west, east) = if back.is_some() {
            (yes, None)
        } else {
            (None, yes)
        };
        let diamond = Diamond {
            south,
            west,
            east,
            ..self.make_diamond(test, words)
        };
        Ok((diamond.into_tile(), 0.))
    }

    /// From the start to the steps and from there to the test.
    fn link_inner(
        &mut self,
        place: &Loop,
        (entry, inner, test): (&Tile, &Tile, &Tile),
    ) -> Made<Vec<Wire>> {
        let label = self.set_label(inner.link_in.label.as_deref(), Creole::Simple)?;
        let from = Point::new(entry.size.left, entry.size.leave.unwrap_or(0.))
            .translated(place.place_entry());
        let to = inner.size.entry().translated(place.place_inner());
        let strands = inner.link_in.strands_or(&self.strands);
        let snake = Snake::new(strands, turn_halfway(from, to))
            .to(Direction::Down)
            .tagged(label.as_ref(), place.side);
        let mut wires = vec![cross_in_middle(
            snake,
            (from, to),
            (entry.lane_out, inner.lane_in),
        )];
        let label = self.set_label(inner.link_out.label.as_deref(), Creole::Simple)?;
        if let Some(exit) = inner.size.exit() {
            let from = exit.translated(place.place_inner());
            let to = test.size.entry().translated(place.place_test());
            let last = Snake::new(inner.link_out.strands_or(&self.strands), [from, to])
                .to(Direction::Down);
            let last = last.tagged(label.as_ref(), place.side);
            wires.push(leave_inner(
                last,
                (from, to),
                (inner.lane_out, test.lane_in),
            ));
        }
        Ok(wires)
    }

    /// Over the action on the way back.
    fn go_over(
        &mut self,
        place: &Loop,
        (test, back, entry): (&Tile, &Tile, &Tile),
        ways: &[Arrow; 2],
    ) -> Made<Vec<Wire>> {
        let first = self.set_label(ways[0].label.as_deref(), Creole::Simple)?;
        let second = self.set_label(ways[1].label.as_deref(), Creole::Full)?;
        let up = Return {
            arrow: &ways[0],
            label: first,
            strands: &self.strands,
        };
        let over = Return {
            arrow: &ways[1],
            label: second,
            strands: &self.strands,
        };
        Ok(vec![
            place.enter_back(up, (test.lane_out, back.lane_in)),
            place.leave_back(over, (back.lane_out, entry.lane_in)),
        ])
    }

    fn go_back(
        &mut self,
        place: &Loop,
        (lane, out, inner): (Option<usize>, Option<usize>, &Tile),
        way: &Arrow,
    ) -> Made<Wire> {
        let label = self.set_label(way.label.as_deref(), Creole::Simple)?;
        let back = Return {
            arrow: way,
            label,
            strands: &self.strands,
        };
        let end = if self.tests == TestLook::Hexagon {
            out
        } else {
            lane
        };
        Ok(if lane.is_some() && lane != out {
            place.return_between(back, (end, lane))
        } else if is_first(lane, &inner.lanes) {
            place.return_left(back, (end, lane))
        } else {
            place.return_right(back, (end, lane))
        })
    }

    /// A diamond below the loop where every `break` leads.
    fn end_breaks(&mut self, tile: Tile, (test, lane): (&Test, Option<usize>)) -> Made<Tile> {
        const SIDE: f64 = 10.;
        if tile.breaks.is_empty() {
            return Ok(tile);
        }
        let breaks = tile.list_breaks();
        let mut column = Column::default();
        column.add(
            tile.with_sides(SIDE, 0.).with_breaks_of(&breaks),
            None,
            self,
        );
        let end = Diamond::new(DiamondShape::Bare, test.paint.clone(), lane).into_tile();
        let size = end.size;
        column.add(end, None, self);
        let tile = column.finish();
        let place = Point::new(
            tile.size.left - size.left,
            tile.size.height - size.height / 2.,
        );
        let wires = tile.breaks.iter().enumerate().map(|(index, exit)| {
            let mut points = vec![exit.at, Point::new(0., exit.at.y)];
            let head = if index == 0 {
                Direction::Right
            } else {
                Direction::Left
            };
            if index == 0 {
                points.extend([Point::new(0., place.y), place]);
            }
            Wire::between(
                (exit.lane, lane),
                vec![Snake::new(&self.strands, points).to(head).into()],
            )
        });
        let wires: Vec<Wire> = wires.collect();
        Ok(tile.with_wires(wires).without_breaks())
    }
}

fn fill_only(looks: &Looks) -> Looks {
    Looks {
        fill: looks.fill.clone(),
        stereotypes: looks.stereotypes.clone(),
        ..Looks::default()
    }
}

fn turn_halfway(from: Point, to: Point) -> Vec<Point> {
    if from.x == to.x {
        return vec![from, to];
    }
    let middle = (from.y + to.y) / 2.;
    vec![
        from,
        Point::new(from.x, middle),
        Point::new(to.x, middle),
        to,
    ]
}

/// To another lane in two arrows, of which the second has the head and the text.
fn leave_inner(snake: Snake, (from, to): (Point, Point), lanes: Lanes) -> Wire {
    let last = snake.clone();
    let first = Snake::new(&snake.strands, []);
    Wire::between(lanes, vec![snake.into()]).crossing(move |left, right| {
        let (from, to) = (
            Point::new(from.x + left, from.y),
            Point::new(to.x + right, to.y),
        );
        let middle = (from.y + to.y) / 2.;
        let turn = Point::new(to.x, middle);
        vec![
            first
                .clone()
                .through([from, Point::new(from.x, middle), turn])
                .into(),
            last.clone().through([turn, to]).into(),
        ]
    })
}

impl Return<'_> {
    fn draw(&self, points: Vec<Point>, (head, side): (Direction, TagPlace)) -> Snake {
        let snake = Snake::new(self.arrow.strands_or(self.strands), points).to(head);
        snake.tagged(self.label.as_ref(), side)
    }
}

impl Loop {
    fn left(&self) -> f64 {
        self.inner
            .left
            .max(self.entry.width / 2.)
            .max(self.test.width / 2.)
    }

    fn right(&self) -> f64 {
        self.inner
            .right()
            .max(self.entry.width / 2.)
            .max(self.test.width / 2.)
    }

    fn measure(&self) -> Geometry {
        let width = (self.left() + self.right()).max(self.words + 2. * POINT);
        let width = width + self.back.map_or(0., |back| back.width) + 2. * POINT;
        let height = self.entry.height + self.inner.height + self.test.height + 8. * POINT;
        Geometry {
            width,
            height,
            left: self.left(),
            enter: 0.,
            leave: Some(height),
        }
    }

    fn place_entry(&self) -> Point {
        Point::new(self.left() - self.entry.width / 2., 0.)
    }

    fn place_inner(&self) -> Point {
        let space =
            self.measure().height - self.entry.height - self.test.height - self.inner.height;
        Point::new(
            self.left() - self.inner.left,
            self.entry.height + space / 2.,
        )
    }

    fn place_test(&self) -> Point {
        Point::new(
            self.left() - self.test.width / 2.,
            self.measure().height - self.test.height,
        )
    }

    fn place_back(&self, back: Geometry) -> Point {
        let size = self.measure();
        Point::new(size.width - back.width, (size.height - back.height) / 2.)
    }

    /// The left ends of the test and of the start, at half their height.
    fn find_sides(&self) -> (Point, Point) {
        let test = Point::new(0., self.test.height / 2.).translated(self.place_test());
        let entry = Point::new(0., self.entry.height / 2.).translated(self.place_entry());
        (test, entry)
    }

    fn join(&self, tiles: [Option<Tile>; 4]) -> Tile {
        let back = self
            .back
            .map_or(Point::default(), |back| self.place_back(back));
        let places = [
            self.place_inner(),
            self.place_entry(),
            self.place_test(),
            back,
        ];
        let lanes = tiles
            .iter()
            .flatten()
            .flat_map(|tile| tile.lanes.iter().copied())
            .collect();
        let lane_out = tiles[2].as_ref().and_then(|test| test.lane_out);
        let parts = tiles
            .into_iter()
            .zip(places)
            .filter_map(|(tile, at)| Some(Part::Tile(Rc::new(tile?), at)));
        Tile {
            size: self.measure(),
            parts: parts.collect(),
            lanes,
            lane_out,
            ..Tile::default()
        }
    }

    fn enter_back(&self, back: Return<'_>, lanes: Lanes) -> Wire {
        let size = self.back.unwrap_or_default();
        let to = Point::new(size.left, size.leave.unwrap_or(0.)).translated(self.place_back(size));
        let (from, width) = (self.find_sides().0, self.test.width);
        let place = move |from: Point, to: Point| {
            let x = if to.x < from.x + width / 2. {
                from.x
            } else {
                from.x + width
            };
            vec![Point::new(x, from.y), Point::new(to.x, from.y), to]
        };
        let snake = back.draw(place(from, to), (Direction::Up, self.side));
        let model = snake.clone();
        Wire::between(lanes, vec![snake.into()]).crossing(move |left, right| {
            let points = place(
                Point::new(from.x + left, from.y),
                Point::new(to.x + right, to.y),
            );
            vec![model.clone().through(points).into()]
        })
    }

    fn leave_back(&self, back: Return<'_>, lanes: Lanes) -> Wire {
        let size = self.back.unwrap_or_default();
        let from = size.entry().translated(self.place_back(size));
        let (to, width) = (self.find_sides().1, self.entry.width);
        let points = vec![
            from,
            Point::new(from.x, to.y),
            Point::new(to.x + width, to.y),
        ];
        let snake = back.draw(points, (Direction::Left, self.side));
        let model = snake.clone();
        Wire::between(lanes, vec![snake.into()]).crossing(move |left, right| {
            let from = Point::new(from.x + left, from.y);
            let x = to.x + right;
            let x = if x < from.x { x + width } else { x };
            let head = if x < from.x {
                Direction::Left
            } else {
                Direction::Right
            };
            let points = [from, Point::new(from.x, to.y), Point::new(x, to.y)];
            vec![model.clone().through(points).to(head).into()]
        })
    }

    fn return_left(&self, back: Return<'_>, lanes: Lanes) -> Wire {
        let (from, to) = self.find_sides();
        let go = move |from: Point, x: f64, to: Point| {
            vec![from, Point::new(x, from.y), Point::new(x, to.y), to]
        };
        let snake = back
            .draw(go(from, -POINT, to), (Direction::Right, self.side))
            .emphasized(Direction::Up);
        let model = snake.clone().to(Direction::Left);
        let far = self.test.width / 2. + self.inner.width / 2. + POINT;
        Wire::between(lanes, vec![snake.into()]).crossing(move |left, right| {
            let (from, to) = (
                Point::new(from.x + left, from.y),
                Point::new(to.x + right, to.y),
            );
            vec![model.clone().through(go(from, from.x + far, to)).into()]
        })
    }

    fn return_right(&self, back: Return<'_>, lanes: Lanes) -> Wire {
        let (from, to) = self.find_sides();
        let from = Point::new(from.x + self.test.width, from.y);
        let width = self.entry.width;
        let end = Point::new(to.x + width, to.y);
        let x = self.measure().width - POINT;
        let go = move |from: Point, x: f64, to: Point| {
            vec![from, Point::new(x, from.y), Point::new(x, to.y), to]
        };
        let snake = back
            .draw(go(from, x, end), (Direction::Left, self.side))
            .emphasized(Direction::Up);
        let model = snake.clone();
        Wire::between(lanes, vec![snake.into()]).crossing(move |left, right| {
            let (from, to) = (
                Point::new(from.x + left, from.y),
                Point::new(to.x + right, to.y),
            );
            let is_before = from.x < to.x + width / 2.;
            let (to, head) = match is_before {
                true => (to, Direction::Right),
                false => (Point::new(to.x + width, to.y), Direction::Left),
            };
            vec![
                model
                    .clone()
                    .through(go(from, (from.x + to.x) / 2., to))
                    .to(head)
                    .into(),
            ]
        })
    }

    /// The test is in another lane than the start.
    fn return_between(&self, back: Return<'_>, lanes: Lanes) -> Wire {
        const NEAR: f64 = 10.;
        let (from, to) = self.find_sides();
        let (width, far) = (
            self.test.width,
            self.test.width / 2. + self.inner.width / 2. + POINT,
        );
        let entry = self.entry.width;
        let go = move |from: Point, to: Point| {
            let start = Point::new(from.x + width, from.y);
            let is_after = to.x + entry < start.x;
            let (x, to, head) = if is_after {
                let x = if width < far {
                    from.x + far
                } else {
                    start.x + NEAR
                };
                (x, Point::new(to.x + entry, to.y), Direction::Left)
            } else {
                (start.x / 4. + to.x * 3. / 4., to, Direction::Right)
            };
            (
                vec![start, Point::new(x, from.y), Point::new(x, to.y), to],
                head,
            )
        };
        let (points, head) = go(from, to);
        let snake = Snake::new(back.arrow.strands_or(back.strands), points)
            .to(head)
            .emphasized(Direction::Up);
        let model = snake.clone();
        Wire::between(lanes, vec![snake.into()]).crossing(move |left, right| {
            let (points, head) = go(
                Point::new(from.x + left, from.y),
                Point::new(to.x + right, to.y),
            );
            vec![model.clone().through(points).to(head).into()]
        })
    }
}
