//! A player whose states are levels. Translated from PlantUML MIT timingdiagram.graphic.PanelsRobust.
//! Copyright 2009-2024 Arnaud Roques.
use super::{
    build::{Change, Constraint, Look},
    lane::{Lane, Panel},
    time::Instant,
};
use crate::{
    RenderError,
    kit::draw::{Sketch, Words, area, draw_box, draw_line, fill_of, stroke_of},
    scene::{Brush, Style as Paint},
    sketch::{Element, Point, Shape},
    style::Style,
};

type Ends = [(f64, f64); 2];

const LEVEL_HEIGHT: f64 = 20.;
const INITIAL_WIDTH: f64 = 40.;
/// Between the lines of two states that hold together.
const HATCH: f64 = 5.;
const MOST_LINES: usize = 5000;
const LEAST_TOP: f64 = 10.;
const BOTTOM: f64 = 18.;

pub(super) struct Robust<'m> {
    lane: Lane<'m>,
    /// From the lowest to the highest.
    levels: Vec<(String, Words)>,
    changes: Vec<(&'m Change, Option<Words>, Style)>,
    level_height: f64,
}

impl<'m> Robust<'m> {
    pub fn measure(sketch: &mut Sketch<'_, '_>, lane: Lane<'m>) -> Result<Self, RenderError> {
        let track = lane.track;
        let given = track.labels.iter().rev().map(|(_, label)| label.as_str());
        let initial = track.initial.iter().flat_map(Change::states).take(1);
        let shown = track.changes.iter();
        let shown = shown.filter(|change| change.look() != Look::Hidden);
        let used = shown.flat_map(Change::states);
        let mut levels: Vec<(String, Words)> = Vec::new();
        let given_count = track.labels.len();
        for (index, state) in given.chain(initial).chain(used).enumerate() {
            if index < given_count || levels.iter().all(|(known, _)| known != state) {
                let words = sketch.words(state, &lane.style)?;
                levels.push((state.to_owned(), words));
            }
        }
        let changes = track.changes.iter().map(|change| {
            let comment = change.comment.as_deref();
            let comment = comment.map(|comment| sketch.words(comment, &lane.style));
            let style = sketch.repaint(&lane.style, change.color.as_deref());
            Ok((change, comment.transpose()?, style))
        });
        let changes = changes.collect::<Result<Vec<_>, RenderError>>()?;
        let steps = levels.len().saturating_sub(1);
        let level_height = match track.height {
            Some(height) if steps > 0 => (f64::from(height) / steps as f64).floor(),
            _ => LEVEL_HEIGHT,
        };
        Ok(Self {
            lane,
            levels,
            changes,
            level_height,
        })
    }

    /// An unknown state is one step below the lowest.
    fn level_of(&self, state: &str) -> f64 {
        let index = self.levels.iter().position(|(known, _)| known == state);
        let steps = index.map_or(self.levels.len(), |index| self.levels.len() - 1 - index);
        steps as f64 * self.level_height
    }

    /// One state, or the one before `time` and the one from then on.
    fn states_at(&self, time: Instant) -> Vec<&str> {
        let next = self
            .changes
            .partition_point(|(change, ..)| change.at < time);
        let state = |index: usize| {
            self.changes
                .get(index)
                .map(|(change, ..)| change.state.as_str())
        };
        let initial = self.lane.track.initial.as_ref();
        let before = next.checked_sub(1).and_then(state);
        let is_change = self
            .changes
            .get(next)
            .is_some_and(|(change, ..)| change.at == time);
        if is_change {
            let before = before.or(initial.map(|change| change.state.as_str()));
            return before.into_iter().chain(state(next)).collect();
        }
        before.or(state(0)).into_iter().collect()
    }

    /// The highest line a constraint has to pass.
    fn level_under(&self, constraint: &Constraint) -> f64 {
        let level = |time: Instant| {
            let states = self.states_at(time);
            states.last().map_or(0., |state| self.level_of(state))
        };
        let between = self.changes.iter().map(|(change, ..)| change.at);
        let between = between.filter(|at| (constraint.from < *at) && (*at < constraint.to));
        between.map(level).fold(level(constraint.from), f64::min)
    }

    fn top(&self) -> f64 {
        let height = self
            .lane
            .constraints_height(|constraint| self.level_under(constraint));
        height.max(LEAST_TOP)
    }

    fn widest_label(&self) -> f64 {
        self.levels
            .iter()
            .map(|(_, words)| words.width)
            .fold(0., f64::max)
    }

    fn draw_levels(&self, origin: Point, left: f64) -> Element {
        let width = self.left_width();
        let gap = if left > width + 5. { 5. } else { 0. };
        let x = origin.x - width - gap;
        let labels = self.levels.iter().map(|(state, words)| {
            let y = origin.y + self.level_of(state) - words.height / 2. + 1.;
            words.at(Point::new(x, y))
        });
        Element {
            owner: self.lane.track.code.clone(),
            shapes: labels.collect(),
            ..Element::new("", "timing-levels")
        }
    }

    fn list_levels(&self, change: &Change) -> Vec<f64> {
        change.states().map(|state| self.level_of(state)).collect()
    }

    /// From the time of the change at `index` until the next one.
    fn span(&self, index: usize) -> (f64, f64) {
        let place =
            |(change, ..): &(&Change, Option<Words>, Style)| self.lane.rule.place(change.at);
        let end = self
            .changes
            .get(index + 1)
            .map_or(self.lane.rule.width(), place);
        (place(&self.changes[index]), end)
    }

    /// The lines of the change at `index` until the next one.
    fn draw_change(&self, index: usize, origin: Point) -> Element {
        let (change, comment, style) = &self.changes[index];
        let (from, to) = self.span(index);
        let levels: Vec<f64> = self
            .list_levels(change)
            .into_iter()
            .map(|level| origin.y + level)
            .collect();
        let ends = (origin.x + from, origin.x + to);
        let lines = match change.look() {
            Look::Hidden => Vec::new(),
            _ => self.draw_levels_between(ends, &levels, fill_of(style)),
        };
        let comment = comment
            .as_ref()
            .map(|words| words.at(Point::new(ends.0 + 2., levels[0] - words.height)));
        let name: Vec<&str> = change.states().collect();
        let shapes = lines.into_iter().chain(comment).collect();
        self.lane.element(Some(change.at), &name.join(","), shapes)
    }

    /// A line on each level, and a hatched box between two.
    fn draw_levels_between(
        &self,
        (from, to): (f64, f64),
        levels: &[f64],
        fill: Option<Brush>,
    ) -> Vec<Shape> {
        let stroke = stroke_of(&self.lane.style);
        let hatch = match levels {
            [first, second] => {
                let (top, bottom) = (first.min(*second), first.max(*second));
                let look = Paint {
                    fill,
                    stroke: stroke.clone(),
                };
                let sheet = draw_box(area(from, top, to - from, bottom - top), 0., look);
                let count = (((to - from) / HATCH).ceil() as usize).min(MOST_LINES);
                let uprights = (0..count).map(|index| from + index as f64 * HATCH);
                let line = |x: f64| {
                    Some(draw_line(
                        &[Point::new(x, top), Point::new(x, bottom)],
                        stroke.clone()?,
                    ))
                };
                [sheet]
                    .into_iter()
                    .chain(uprights.filter_map(line))
                    .collect()
            }
            _ => Vec::new(),
        };
        let line = |y: &f64| {
            Some(draw_line(
                &[Point::new(from, *y), Point::new(to, *y)],
                stroke.clone()?,
            ))
        };
        hatch
            .into_iter()
            .chain(levels.iter().filter_map(line))
            .collect()
    }

    /// The initial state and all vertical lines, which have no length between equal states.
    fn draw_steps(&self, origin: Point) -> Vec<Shape> {
        let Some(stroke) = stroke_of(&self.lane.style) else {
            return Vec::new();
        };
        let steps = self.changes.windows(2).filter_map(|pair| {
            let [before, after] = [pair[0].0, pair[1].0];
            let is_shown = before.look() != Look::Hidden && after.look() != Look::Hidden;
            is_shown.then(|| self.find_step(before, after))
        });
        let place = |(x, y): (f64, f64)| Point::new(origin.x + x, origin.y + y);
        let lines = self.list_initial_lines().into_iter().chain(steps);
        lines
            .map(|ends| draw_line(&ends.map(place), stroke.clone()))
            .collect()
    }

    fn find_step(&self, before: &Change, after: &Change) -> Ends {
        let levels = [self.list_levels(before), self.list_levels(after)].concat();
        let x = self.lane.rule.place(after.at);
        let top = levels.iter().copied().fold(f64::INFINITY, f64::min);
        let bottom = levels.iter().copied().fold(0., f64::max);
        [(x, top), (x, bottom)]
    }

    fn list_initial_lines(&self) -> Vec<Ends> {
        let (Some(initial), Some((first, ..))) = (&self.lane.track.initial, self.changes.first())
        else {
            return Vec::new();
        };
        let (x, before) = (
            self.lane.rule.place(first.at),
            self.level_of(&initial.state),
        );
        vec![
            [(-INITIAL_WIDTH, before), (x, before)],
            [(x, self.level_of(&first.state)), (x, before)],
        ]
    }
}

impl Panel for Robust<'_> {
    fn left_width(&self) -> f64 {
        let initial = if self.lane.track.initial.is_some() {
            INITIAL_WIDTH
        } else {
            0.
        };
        self.widest_label() + initial
    }

    fn height(&self) -> f64 {
        self.top() + self.levels.len().saturating_sub(1) as f64 * self.level_height + BOTTOM
    }

    fn project(&self, time: Instant) -> Option<[Point; 2]> {
        let states = self.states_at(time);
        let place = |state: &&str| {
            Point::new(
                self.lane.rule.place(time),
                self.level_of(state) + self.top(),
            )
        };
        Some([place(states.first()?), place(states.last()?)])
    }

    fn draw(&self, origin: Point, left: f64) -> Vec<Element> {
        let origin = Point::new(origin.x, origin.y + self.top());
        if self.changes.is_empty() {
            return vec![self.draw_levels(origin, left)];
        }
        let constraints =
            self.lane
                .draw_constraints(Point::new(origin.x, origin.y - 5.), 2.5, |constraint| {
                    self.level_under(constraint)
                });
        [self.draw_levels(origin, left)]
            .into_iter()
            .chain((0..self.changes.len()).map(|index| self.draw_change(index, origin)))
            .chain([self.lane.wave(self.draw_steps(origin))])
            .chain(constraints)
            .collect()
    }
}
