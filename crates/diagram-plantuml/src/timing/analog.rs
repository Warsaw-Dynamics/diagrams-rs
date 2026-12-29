//! A player whose value goes in slopes. Translated from PlantUML MIT timingdiagram.graphic.PanelsAnalog and
//! timingdiagram.TimeSeries. Copyright 2009-2024 Arnaud Roques.
use super::{
    lane::{Lane, MARGIN, Panel},
    time::Instant,
};
use crate::{
    RenderError,
    kit::draw::{Sketch, Words, draw_line, stroke_of},
    scene::Stroke,
    sketch::{Element, Point, Shape},
};

const HEIGHT: f64 = 100.;
const LEFT: f64 = 5.;
const MOST_MARKS: usize = 1000;

pub(super) struct Analog<'m> {
    lane: Lane<'m>,
    values: Vec<(Instant, f64)>,
    initial: f64,
    range: (f64, f64),
    /// The values written before the picture.
    marks: Vec<(f64, Words)>,
}

impl<'m> Analog<'m> {
    pub fn measure(
        sketch: &mut Sketch<'_, '_>,
        lane: Lane<'m>,
        bounds: Option<&(String, String)>,
    ) -> Result<Self, RenderError> {
        let value = |text: &str| text.parse::<f64>().unwrap_or(0.);
        let changes = lane.track.changes.iter();
        let values: Vec<_> = changes
            .map(|change| (change.at, value(&change.state)))
            .collect();
        let range = match bounds {
            Some((low, high)) => (value(low), value(high)),
            None => find_range(&values),
        };
        let decimals = bounds.map(|(low, high)| count_decimals(low).max(count_decimals(high)));
        let least = bounds.map_or(0, |(low, high)| {
            count_decimals(low).min(count_decimals(high))
        });
        let marks = list_marks(range, lane.track.ticks).into_iter().map(|mark| {
            let text = match decimals {
                Some(most) => write_decimal(mark, least, most),
                None => format!("{mark:?}"),
            };
            Ok((mark, sketch.words(&text, &lane.style)?))
        });
        let marks = marks.collect::<Result<_, RenderError>>()?;
        let first = lane
            .track
            .initial
            .as_ref()
            .map(|change| value(&change.state));
        Ok(Self {
            values,
            initial: first.unwrap_or(0.),
            range,
            marks,
            lane,
        })
    }

    fn top(&self) -> f64 {
        self.lane.constraints_height(|_| 0.)
    }

    fn size(&self) -> f64 {
        self.lane.track.height.map_or(HEIGHT, f64::from)
    }

    fn level_of(&self, value: f64) -> f64 {
        let (low, high) = self.range;
        let span = if high == low { 1. } else { high - low };
        let rise = (value - low) * (self.size() - 2. * MARGIN) / span;
        self.top() + self.size() - MARGIN - rise
    }

    fn value_at(&self, time: Instant) -> f64 {
        let next = self.values.partition_point(|(at, _)| *at < time);
        let before = next.checked_sub(1).map(|index| self.values[index]);
        match (before, self.values.get(next)) {
            (Some((from, low)), Some((to, high))) => {
                let share = (time.value() - from.value()) / (to.value() - from.value());
                low + (high - low) * share
            }
            (Some((_, value)), None) | (None, Some(&(_, value))) => value,
            (None, None) => self.initial,
        }
    }

    fn draw_marks(&self, origin: Point) -> Vec<Shape> {
        let marks = self.marks.iter().map(|(mark, words)| {
            let y = origin.y + self.level_of(*mark) - words.height / 2.;
            words.at(Point::new(origin.x - words.width - 2., y))
        });
        let stroke = Stroke::solid(self.lane.style.line_color, 0.5).with_dash(vec![3., 5.]);
        let has_lines = self.lane.track.ticks.is_some();
        let end = origin.x + self.lane.rule.width();
        let lines = self.marks.iter().filter(|_| has_lines).map(|(mark, _)| {
            let y = origin.y + self.level_of(*mark);
            draw_line(
                &[Point::new(origin.x, y), Point::new(end, y)],
                stroke.clone(),
            )
        });
        lines.chain(marks).collect()
    }
}

/// From the lowest to the highest value, 0 included.
fn find_range(values: &[(Instant, f64)]) -> (f64, f64) {
    let values = || values.iter().map(|(_, value)| *value);
    let low = values().fold(0., f64::min);
    let high = values().fold(0., f64::max);
    (low, if high == 0. { 10. } else { high })
}

/// The bounds, or the multiples of a number between them.
fn list_marks((low, high): (f64, f64), every: Option<i32>) -> Vec<f64> {
    let Some(every) = every.map(f64::from) else {
        return vec![low, high];
    };
    let first = (low / every).ceil();
    (0..MOST_MARKS)
        .map(|index| (first + index as f64) * every)
        .take_while(|mark| *mark <= high)
        .map(|mark| mark + 0.)
        .collect()
}

fn count_decimals(number: &str) -> usize {
    number
        .split_once('.')
        .map_or(0, |(_, decimals)| decimals.len())
        .min(10)
}

fn write_decimal(value: f64, least: usize, most: usize) -> String {
    let text = format!("{value:.most$}");
    let spare = text.len() - text.trim_end_matches('0').len();
    let kept = &text[..text.len() - spare.min(most - least)];
    kept.trim_end_matches('.').to_owned()
}

impl Panel for Analog<'_> {
    fn left_width(&self) -> f64 {
        let widths = self.marks.iter().map(|(_, words)| words.width);
        LEFT + widths.fold(0., f64::max)
    }

    fn height(&self) -> f64 {
        self.top() + self.size()
    }

    fn project(&self, time: Instant) -> Option<[Point; 2]> {
        let y = self.level_of(self.value_at(time));
        Some([Point::new(self.lane.rule.place(time), y); 2])
    }

    fn draw(&self, origin: Point, _: f64) -> Vec<Element> {
        let point = |x: f64, value: f64| Point::new(origin.x + x, origin.y + self.level_of(value));
        let slopes = self
            .values
            .iter()
            .map(|(at, value)| point(self.lane.rule.place(*at), *value));
        let last = self.values.last().map_or(self.initial, |(_, value)| *value);
        let points: Vec<Point> = [point(0., self.initial)]
            .into_iter()
            .chain(slopes)
            .chain([point(self.lane.rule.width(), last)])
            .collect();
        let stroke = stroke_of(&self.lane.style);
        let lines = points
            .windows(2)
            .filter_map(|ends| Some(draw_line(ends, stroke.clone()?)));
        let shapes = self.draw_marks(origin).into_iter().chain(lines).collect();
        let constraints = Point::new(origin.x, origin.y + self.top());
        [self.lane.wave(shapes)]
            .into_iter()
            .chain(self.lane.draw_constraints(constraints, 1., |_| 0.))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_write_marks_with_the_decimals_of_the_bounds() {
        for (value, least, most, expected) in [
            (-4.5, 1, 1, "-4.5"),
            (3., 1, 1, "3.0"),
            (3., 0, 2, "3"),
            (3.25, 0, 2, "3.25"),
            (10., 0, 0, "10"),
        ] {
            // when
            let text = write_decimal(value, least, most);
            // then
            assert_eq!(text, expected);
        }
    }

    #[test]
    fn should_mark_the_multiples_within_the_bounds() {
        // given
        let range = (-4.5, 6.5);
        // when
        let marks = list_marks(range, Some(3));
        // then
        assert_eq!(marks, [-3., 0., 3., 6.]);
        assert_eq!(list_marks((0., 1e12), Some(1)).len(), MOST_MARKS);
    }
}
