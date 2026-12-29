//! Players that are high or low. Translated from PlantUML MIT timingdiagram.graphic.PanelsBinary and
//! timingdiagram.graphic.PanelsClock. Copyright 2009-2024 Arnaud Roques.
use super::{
    build::Change,
    lane::{Lane, MARGIN, Panel},
    syntax::{Edge, Rhythm},
    time::Instant,
};
use crate::{
    RenderError,
    kit::draw::{Sketch, Words, draw_line, stroke_of},
    sketch::{Element, Point, Shape},
};

const HEIGHT: f64 = 30.;
const LEFT: f64 = 5.;
/// Between the lines of a state that is both high and low.
const HATCH: f64 = 5.;
const MOST_LINES: usize = 5000;
const MOST_PERIODS: usize = 1000;

type Ends = [(f64, f64); 2];

pub(super) struct Binary<'m> {
    lane: Lane<'m>,
    comments: Vec<Option<Words>>,
}

impl<'m> Binary<'m> {
    pub fn measure(sketch: &mut Sketch<'_, '_>, lane: Lane<'m>) -> Result<Self, RenderError> {
        let comments = lane.track.changes.iter().map(|change| {
            let comment = change.comment.as_deref();
            let comment = comment.map(|comment| sketch.words(comment, &lane.style));
            comment.transpose()
        });
        let comments = comments.collect::<Result<_, _>>()?;
        Ok(Self { lane, comments })
    }

    /// Of the highest line.
    fn top(&self) -> f64 {
        MARGIN + self.lane.constraints_height(|_| 0.) + self.lane.notes_height(Edge::Top)
    }

    fn size(&self) -> f64 {
        self.lane.track.height.map_or(HEIGHT, f64::from)
    }

    fn drop(&self) -> f64 {
        self.size() - 2. * MARGIN
    }

    fn draw_wave(&self, origin: Point) -> Vec<Shape> {
        let Some(stroke) = stroke_of(&self.lane.style) else {
            return Vec::new();
        };
        let initial = self.lane.track.initial.as_ref();
        let mut last: Vec<&str> = initial.map_or(vec!["0"], |change| change.states().collect());
        let mut lines: Vec<Ends> = Vec::new();
        let mut x = 0.;
        for change in &self.lane.track.changes {
            let next = self.lane.rule.place(change.at);
            lines.extend(self.list_lines(&last, (x, next)));
            let states: Vec<&str> = change.states().collect();
            if states != last {
                lines.push(self.upright(next));
            }
            (x, last) = (next, states);
        }
        lines.extend(self.list_lines(&last[..1], (x, self.lane.rule.width())));
        let place = |(x, y): (f64, f64)| Point::new(origin.x + x, origin.y + y);
        lines
            .into_iter()
            .map(|ends| draw_line(&ends.map(place), stroke.clone()))
            .collect()
    }

    fn upright(&self, x: f64) -> Ends {
        [(x, self.top()), (x, self.top() + self.drop())]
    }

    /// One state is a line at its level, two are a hatch.
    fn list_lines(&self, states: &[&str], (from, to): (f64, f64)) -> Vec<Ends> {
        if let [state] = states {
            let y = if *state == "1" {
                self.top()
            } else {
                self.top() + self.drop()
            };
            return vec![[(from, y), (to, y)]];
        }
        let count = (((to - from) / HATCH).ceil().max(0.) as usize).min(MOST_LINES);
        (0..count)
            .map(|index| self.upright(from + index as f64 * HATCH))
            .collect()
    }

    fn draw_changes(&self, origin: Point) -> Vec<Element> {
        let changes = self.lane.track.changes.iter().zip(&self.comments);
        let draw = |(change, comment): (&Change, &Option<Words>)| {
            let x = origin.x + self.lane.rule.place(change.at) + 2.;
            let comment = comment.as_ref();
            let text = comment.map(|words| words.at(Point::new(x, origin.y + self.top())));
            self.lane
                .element(Some(change.at), &change.state, text.into_iter().collect())
        };
        changes.map(draw).collect()
    }
}

impl Panel for Binary<'_> {
    fn left_width(&self) -> f64 {
        LEFT
    }

    fn height(&self) -> f64 {
        self.top() - MARGIN + self.size() + self.lane.notes_height(Edge::Bottom)
    }

    fn project(&self, time: Instant) -> Option<[Point; 2]> {
        Some([Point::new(self.lane.rule.place(time), self.top()); 2])
    }

    fn draw(&self, origin: Point, _: f64) -> Vec<Element> {
        let down = |distance: f64| Point::new(origin.x, origin.y + distance);
        let constraints = down(self.lane.constraints_height(|_| 0.));
        let below = down(self.top() - MARGIN + self.size() - MARGIN / 2.);
        [self.lane.wave(self.draw_wave(origin))]
            .into_iter()
            .chain(self.draw_changes(origin))
            .chain(self.lane.draw_constraints(constraints, 2.5, |_| 0.))
            .chain(self.lane.draw_notes(down(MARGIN), Edge::Top))
            .chain(self.lane.draw_notes(below, Edge::Bottom))
            .collect()
    }
}

pub(super) struct Clock<'m> {
    lane: Lane<'m>,
    period: f64,
    pulse: f64,
    offset: f64,
}

impl<'m> Clock<'m> {
    pub fn new(lane: Lane<'m>, rhythm: Rhythm) -> Self {
        let period = rhythm.period.value();
        let pulse = rhythm.pulse.value();
        Self {
            lane,
            period,
            pulse: if pulse > 0. { pulse } else { period / 2. },
            offset: rhythm.offset.value(),
        }
    }

    fn is_high(&self, time: f64) -> bool {
        self.period > 0.
            && time >= self.offset
            && (time - self.offset).rem_euclid(self.period) < self.pulse
    }

    /// A line at `y` that ends with the axis.
    fn level(&self, (from, to): (f64, f64), y: f64) -> Ends {
        let place = |time: f64| self.lane.rule.place_value(time);
        [(place(from), y), (place(to).min(self.lane.rule.width()), y)]
    }

    fn list_lines(&self) -> Vec<Ends> {
        let (high, low) = (MARGIN, self.height() - MARGIN);
        let end = self.lane.rule.width();
        let upright = |time: f64| {
            let x = self.lane.rule.place_value(time);
            (x <= end).then_some([(x, high), (x, low)])
        };
        let before = (self.offset != 0.).then(|| self.level((0., self.offset), low));
        let mut lines: Vec<Ends> = before.into_iter().collect();
        let mut time = self.offset;
        let mut next = upright(time);
        let halves = [(self.pulse, high), (self.period - self.pulse, low)];
        for (length, y) in halves.into_iter().cycle().take(2 * MOST_PERIODS) {
            let Some(step) = next else {
                return lines;
            };
            lines.extend([step, self.level((time, time + length), y)]);
            time += length;
            next = upright(time);
        }
        lines.extend(next);
        lines
    }
}

impl Panel for Clock<'_> {
    fn left_width(&self) -> f64 {
        LEFT
    }

    fn height(&self) -> f64 {
        self.lane.track.height.map_or(HEIGHT, f64::from)
    }

    fn project(&self, time: Instant) -> Option<[Point; 2]> {
        let y = if self.is_high(time.value()) {
            MARGIN
        } else {
            self.height() - MARGIN
        };
        Some([Point::new(self.lane.rule.place(time), y); 2])
    }

    fn draw(&self, origin: Point, _: f64) -> Vec<Element> {
        let place = |(x, y): (f64, f64)| Point::new(origin.x + x, origin.y + y);
        let lines = stroke_of(&self.lane.style).map(|stroke| {
            let lines = self.list_lines().into_iter();
            lines
                .map(|ends| draw_line(&ends.map(place), stroke.clone()))
                .collect()
        });
        vec![self.lane.wave(lines.unwrap_or_default())]
    }
}
