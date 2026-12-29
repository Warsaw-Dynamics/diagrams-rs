//! Loops with their test above the steps.
//! Translated from PlantUML MIT activitydiagram3/InstructionWhile, activitydiagram3/ftile/vcompact/FtileFactoryDelegatorWhile, FtileWhile. Copyright 2009-2024 Arnaud Roques.
use super::{
    branches::{Test, keep_room},
    canvas::Made,
    maker::{Creole, Maker, TestLook},
    model::{Backward, Looks, Step, While},
    nodes::{Diamond, POINT},
    notes::{Level, Pointing},
    snake::{ArrowLook, Snake, Strand, TagPlace, draw_head},
    tile::{Arrow, Geometry, Line, Part, Tile, Wire},
    worm::{Direction, Merge},
};
use crate::{
    klimt::Paint,
    scene::{Point, Stroke},
    style::Style,
    text::Label,
};
use std::rc::Rc;

struct Loop {
    head: Geometry,
    inner: Geometry,
    finish: Option<Geometry>,
    /// The action on the way back.
    back: Option<Geometry>,
    /// The height of the text on the way back.
    label: f64,
}

impl Maker<'_, '_> {
    pub fn make_backward(
        &mut self,
        backward: Option<&Backward>,
        lane: Option<usize>,
    ) -> Made<Option<Tile>> {
        let Some(backward) = backward else {
            return Ok(None);
        };
        let tile = self.make_action((backward.shape, &backward.text), &backward.looks, lane)?;
        self.add_notes(tile, &backward.notes, (Pointing::Tip, Level::Middle))
            .map(Some)
    }

    pub fn make_while(&mut self, repeated: &While, step: &Step) -> Made<Tile> {
        let inner = self.make_block(&repeated.block)?;
        let looks = Looks {
            fill: step.looks.fill.clone(),
            ..Looks::default()
        };
        let test = self.make_test(&looks, step.lane);
        let out = self.resolve(&repeated.out);
        let head = self.make_while_test(repeated, (&test, &out))?.into_tile();
        let finish = repeated
            .finish
            .as_ref()
            .map(|finish| self.make_step(finish))
            .transpose()?;
        let back = self.make_backward(repeated.backward.as_ref(), step.lane)?;
        let links = repeated.back.each_ref().map(|link| self.resolve(link));
        let labels = [
            self.set_label(links[0].label.as_deref(), Creole::Full)?,
            self.set_label(links[1].label.as_deref(), Creole::Full)?,
        ];
        let place = Loop {
            head: head.size,
            inner: inner.size,
            finish: finish.as_ref().map(|tile| tile.size),
            back: back.as_ref().map(|tile| tile.size),
            label: labels[0].as_ref().map_or(0., |label| label.height),
        };
        let lane = step.lane;
        let mut wires = self.link_back(&place, (&inner, lane), (&links, &labels));
        wires.push(match place.finish {
            None => Wire::between((lane, None), place.leave(out.strands_or(&self.strands))),
            Some(finish) => {
                let to = finish.entry().translated(place.place_finish());
                let from = place.find_side(0.);
                let points = [from, Point::new(to.x, from.y), to];
                let snake = Snake::new(out.strands_or(&self.strands), points).to(Direction::Down);
                let end = repeated.finish.as_ref().and_then(|step| step.lane);
                Wire::between((lane, end), vec![snake.into()])
            }
        });
        wires.extend(inner.breaks.iter().map(|exit| {
            let from = exit.at.translated(place.place_inner());
            let snake =
                Snake::new(&self.strands, [from, Point::new(POINT, from.y)]).to(Direction::Left);
            Wire::between((exit.lane, None), vec![snake.into()])
        }));
        Ok(place
            .join([Some(inner), Some(head), finish, back], lane)
            .with_wires(wires))
    }

    fn make_while_test(&mut self, repeated: &While, (test, out): (&Test, &Arrow)) -> Made<Diamond> {
        let style = Style {
            maximum_width: None,
            ..test.style.clone()
        };
        let words = self.set_question(Some(&repeated.test), &style)?;
        let yes = self.set_label(repeated.yes.as_deref(), Creole::Full)?;
        let west = self.set_label(out.label.as_deref(), Creole::Full)?;
        let diamond = Diamond {
            west,
            ..self.make_diamond(test, words)
        };
        Ok(match self.tests {
            TestLook::TextOutside => Diamond {
                south: yes,
                ..diamond
            },
            _ => Diamond {
                north: yes,
                ..diamond
            },
        })
    }

    /// Into the steps and back to the test.
    fn link_back(
        &self,
        place: &Loop,
        (inner, lane): (&Tile, Option<usize>),
        (links, labels): (&[Arrow; 2], &[Option<Label>; 2]),
    ) -> Vec<Wire> {
        let strands = links[0].strands_or(&self.strands);
        if inner.size.width == 0. || inner.size.height == 0. {
            let lines = place.return_from(place.find_head_exit(), (strands, None));
            return vec![Wire::between((lane, lane), lines)];
        }
        let mut wires = vec![place.enter(
            inner.link_in.strands_or(&self.strands),
            (lane, inner.lane_in),
        )];
        let exit = inner
            .size
            .exit()
            .map(|exit| exit.translated(place.place_inner()));
        let Some(back) = place.back else {
            wires.extend(exit.map(|from| {
                let lines = place.return_from(from, (strands, labels[0].as_ref()));
                let wire = Wire::between((inner.lane_out, lane), lines);
                wire.crossing(place.return_across((from, strands.to_vec()), self.find_arrow_look()))
            }));
            return wires;
        };
        let at = place.place_back(back);
        wires.extend(exit.map(|from| {
            let to = Point::new(back.left, back.leave.unwrap_or(0.)).translated(at);
            let y = place.find_bottom(from.y) + POINT;
            let points = [from, Point::new(from.x, y), Point::new(to.x, y), to];
            let snake = Snake::new(strands, points)
                .to(Direction::Up)
                .tagged(labels[0].as_ref(), TagPlace::Bottom);
            Wire::between(
                (inner.lane_out, lane),
                vec![snake.into(), keep_room(from.x, y)],
            )
        }));
        let (from, to) = (
            back.entry().translated(at),
            place.find_side(place.head.width),
        );
        let snake = Snake::new(
            links[1].strands_or(&self.strands),
            [from, Point::new(from.x, to.y), to],
        );
        let snake = snake
            .to(Direction::Left)
            .tagged(labels[1].as_ref(), TagPlace::Beside(self.side));
        wires.push(Wire::between((lane, lane), vec![snake.into()]));
        wires
    }
}

impl Loop {
    fn finish_width(&self) -> f64 {
        self.finish.map_or(0., |finish| finish.width)
    }

    fn measure(&self) -> Geometry {
        let all = self.head.above(self.inner);
        let before = self.finish_width() + 2. * POINT;
        let height = all.height + 4. * POINT + self.label;
        Geometry {
            width: before + all.width + POINT + self.back.map_or(0., |back| back.width),
            height,
            left: before + all.left,
            enter: self.head.enter,
            leave: Some(height),
        }
    }

    fn place_head(&self) -> Point {
        Point::new(self.measure().left - self.head.left, 0.)
    }

    fn place_inner(&self) -> Point {
        let size = self.measure();
        let space = size.height - self.head.height - self.inner.height - self.label;
        Point::new(size.left - self.inner.left, self.head.height + space / 2.)
    }

    fn place_back(&self, back: Geometry) -> Point {
        let size = self.measure();
        Point::new(size.width - back.width, (size.height - back.height) / 2.)
    }

    fn half(&self) -> f64 {
        (self.head.leave.unwrap_or(0.) - self.head.enter) / 2.
    }

    fn place_finish(&self) -> Point {
        let x = (self.place_inner().x - POINT).min(self.place_head().x);
        Point::new(x - self.finish_width(), (3. * self.half()).max(4. * POINT))
    }

    /// At the middle of the test's height.
    fn find_side(&self, x: f64) -> Point {
        Point::new(x, self.head.enter + self.half()).translated(self.place_head())
    }

    fn find_head_exit(&self) -> Point {
        Point::new(self.head.left, self.head.leave.unwrap_or(0.)).translated(self.place_head())
    }

    fn find_bottom(&self, y: f64) -> f64 {
        y.max(self.place_inner().y + self.inner.height)
    }

    fn enter(&self, strands: &[Strand], lanes: (Option<usize>, Option<usize>)) -> Wire {
        let (from, to) = (
            self.find_head_exit(),
            self.inner.entry().translated(self.place_inner()),
        );
        let snake = Snake::new(strands, [from, to]).to(Direction::Down);
        let model = snake.clone().merging(Merge::Limited);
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

    fn return_from(&self, from: Point, (strands, label): (&[Strand], Option<&Label>)) -> Vec<Line> {
        let to = self.find_side(self.head.width);
        let (x, y) = (self.measure().width, self.find_bottom(from.y) + POINT);
        let points = [
            from,
            Point::new(from.x, y),
            Point::new(x, y),
            Point::new(x, to.y),
            to,
        ];
        let snake = Snake::new(strands, points)
            .to(Direction::Left)
            .emphasized(Direction::Up);
        vec![
            snake.tagged(label, TagPlace::Bottom).into(),
            keep_room(from.x, y),
        ]
    }

    fn return_across(
        &self,
        (from, strands): (Point, Vec<Strand>),
        look: ArrowLook,
    ) -> impl Fn(f64, f64) -> Vec<Line> + 'static {
        let (to, width) = (self.find_side(self.head.width), self.measure().width);
        let model = Snake::new(&strands, [])
            .to(Direction::Left)
            .merging(Merge::Limited);
        move |left, right| {
            let (from, to) = (
                Point::new(from.x + left, from.y),
                Point::new(to.x + right, to.y),
            );
            let (x, y) = (left.max(right) + width, from.y + POINT);
            let points = [
                from,
                Point::new(from.x, y),
                Point::new(x, y),
                Point::new(x, to.y),
                to,
            ];
            let mut lines = vec![model.clone().through(points).into(), keep_room(from.x, y)];
            lines.extend(strands.first().map(|strand| {
                let paint = Paint {
                    fill: Some(strand.color.into()),
                    stroke: Some(Stroke::solid(strand.color, 1.)),
                };
                let middle = Point::new(x, (from.y + to.y) / 2.);
                Line::from(draw_head(middle, Direction::Up, (look.heads, paint)))
            }));
            lines
        }
    }

    fn leave(&self, strands: &[Strand]) -> Vec<Line> {
        let (from, size) = (self.find_side(0.), self.measure());
        let points = [
            from,
            Point::new(POINT, from.y),
            Point::new(POINT, size.height),
        ];
        let down = Snake::new(strands, points)
            .merging(Merge::Limited)
            .emphasized(Direction::Down);
        let across = [
            Point::new(POINT, size.height),
            Point::new(size.left, size.height),
        ];
        vec![down.into(), Snake::new(strands, across).into()]
    }

    fn join(&self, tiles: [Option<Tile>; 4], lane: Option<usize>) -> Tile {
        let back = self
            .back
            .map_or(Point::default(), |back| self.place_back(back));
        let places = [
            self.place_inner(),
            self.place_head(),
            self.place_finish(),
            back,
        ];
        let lanes = tiles[0]
            .iter()
            .flat_map(|tile| tile.lanes.iter().copied())
            .chain(lane)
            .collect();
        let parts = tiles
            .into_iter()
            .zip(places)
            .filter_map(|(tile, at)| Some(Part::Tile(Rc::new(tile?), at)));
        Tile {
            size: self.measure(),
            parts: parts.collect(),
            lanes,
            lane_in: lane,
            lane_out: lane,
            ..Tile::default()
        }
    }
}
