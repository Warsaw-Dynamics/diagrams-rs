//! The bar of a task, cut where the task pauses.
//! Translated from PlantUML MIT gantt.draw.RectangleTask, gantt.draw.PathUtils and
//! sequencediagram.graphic.Segment. Copyright 2009-2024 Arnaud Roques.
use crate::{
    kit::draw::{area, draw_box, draw_line, fill_box, is_visible},
    scene::{self, Brush, Path, Segment, Stroke},
    sketch::{Point, Shape},
};

/// How near two places have to be to count as one.
const SAME: f64 = 0.001;
/// How far the control points of a quarter circle stand from its ends, by its radius.
const ARC: f64 = 0.552_284_749_830_793_6;
/// The room between a segment and the dots that lead to the next one.
const DOT_GAP: f64 = 3.;

/// From left to right.
type Span = (f64, f64);

pub(super) struct Bar {
    /// Between pauses, from left to right.
    pub segments: Vec<Span>,
    pub top: f64,
    pub height: f64,
    /// The diameter of its corners.
    pub round: f64,
    /// In percent.
    pub completion: f64,
    pub look: scene::Style,
    pub undone: Brush,
    pub opens: Opens,
}

/// The sides on which the task goes on outside the printed period.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Opens {
    pub left: bool,
    pub right: bool,
}

/// How much of a segment is done.
#[derive(Clone, Copy)]
enum Done {
    All,
    Nothing,
    Until(f64),
}

#[derive(Clone, Copy)]
enum Side {
    Left,
    Right,
}

/// What is left of `bar` without `pauses`, which stand from left to right.
pub(super) fn cut((from, to): Span, pauses: &[Span]) -> Vec<Span> {
    if from >= to {
        return vec![(from, from + 1.)];
    }
    let mut parts = Vec::new();
    let mut start = from;
    for (pause, resume) in pauses {
        if (pause - start).abs() < SAME {
            start = *resume;
        } else if *pause > to {
            break;
        } else if *pause >= start && *resume <= to {
            parts.push((start, *pause));
            start = *resume;
        }
    }
    parts.extend((start < to).then_some((start, to)));
    parts
}

impl Bar {
    pub fn draw(&self) -> Vec<Shape> {
        match self.segments[..] {
            [] => Vec::new(),
            _ if self.round == 0. => self.draw_angular(),
            [segment] => self.draw_rounded(segment),
            _ => self.draw_rounded_parts(),
        }
    }

    fn draw_angular(&self) -> Vec<Shape> {
        let lengths = self.segments.iter().map(|(from, to)| to - from);
        let total: f64 = lengths.sum();
        let limit = match self.completion {
            100. => total,
            completion => total * completion / 100.,
        };
        if let (
            [segment],
            Opens {
                left: false,
                right: false,
            },
        ) = (&self.segments[..], self.opens)
        {
            return self.draw_whole(*segment, limit);
        }
        let mut shapes = Vec::new();
        let mut current = 0.;
        for (index, (from, to)) in self.segments.iter().enumerate() {
            let next = current + (to - from);
            let done = match limit {
                limit if limit >= next => Done::All,
                limit if current >= limit => Done::Nothing,
                limit => Done::Until(limit - current),
            };
            shapes.extend(self.draw_part(index, done));
            shapes.extend(self.draw_edges(index));
            current = next;
        }
        shapes.extend(self.draw_dots());
        shapes
    }

    fn draw_whole(&self, (from, to): Span, limit: f64) -> Vec<Shape> {
        let done = match limit {
            _ if self.completion == 100. => Done::All,
            0. => Done::Nothing,
            limit => Done::Until(limit),
        };
        let outline = scene::Style {
            fill: None,
            ..self.look.clone()
        };
        let bounds = area(from, self.top, to - from, self.height);
        let fills = self.fill((from, to - from), done);
        fills
            .into_iter()
            .chain([draw_box(bounds, 0., outline)])
            .collect()
    }

    /// The inside of a segment; all but the last one reach 1 px into the pause.
    fn draw_part(&self, index: usize, done: Done) -> Vec<Shape> {
        let (from, to) = self.segments[index];
        let reach = if index == self.segments.len() - 1 {
            0.
        } else {
            1.
        };
        self.fill((from, to - from + reach), done)
    }

    fn fill(&self, (x, width): (f64, f64), done: Done) -> Vec<Shape> {
        let paint = |x: f64, width: f64, brush: Option<Brush>| {
            let brush = brush.filter(|brush| width > 0. && is_visible(brush))?;
            Some(fill_box(area(x, self.top, width, self.height), brush))
        };
        let (own, undone) = (self.look.fill.clone(), Some(self.undone.clone()));
        let parts = match done {
            Done::All => [paint(x, width, own), None],
            Done::Nothing => [paint(x, width, undone), None],
            Done::Until(middle) => [
                paint(x, middle, own),
                paint(x + middle, width - middle, undone),
            ],
        };
        parts.into_iter().flatten().collect()
    }

    fn draw_edges(&self, index: usize) -> Vec<Shape> {
        let (from, to) = self.segments[index];
        let is_first = index == 0 && !self.opens.left;
        let is_last = index == self.segments.len() - 1 && !self.opens.right;
        let outline = scene::Style {
            fill: None,
            ..self.look.clone()
        };
        match (is_first, is_last) {
            (true, _) => vec![self.draw_end((from, to), Side::Left, outline)],
            (_, true) => vec![self.draw_end((from, to), Side::Right, outline)],
            _ => self.draw_rules((from, to), self.look.stroke.clone()),
        }
    }

    /// A line along the top and one along the bottom.
    fn draw_rules(&self, (from, to): Span, stroke: Option<Stroke>) -> Vec<Shape> {
        let Some(stroke) = stroke else {
            return Vec::new();
        };
        let rule = |y: f64| draw_line(&[Point::new(from, y), Point::new(to, y)], stroke.clone());
        vec![rule(self.top), rule(self.top + self.height)]
    }

    fn draw_dots(&self) -> Vec<Shape> {
        let stroke = self
            .look
            .stroke
            .clone()
            .map(|stroke| Stroke::solid(stroke.brush, 1.).with_dash([2., 3.]));
        let gaps = self
            .segments
            .windows(2)
            .map(|pair| (pair[0].1 + DOT_GAP, pair[1].0 - DOT_GAP));
        let visible = gaps.filter(|(from, to)| to > from);
        visible
            .flat_map(|gap| self.draw_rules(gap, stroke.clone()))
            .collect()
    }

    fn draw_rounded(&self, (from, to): Span) -> Vec<Shape> {
        let bounds = area(from, self.top, to - from, self.height);
        if self.completion == 100. || self.completion == 0. {
            let look = self.look_of(if self.completion == 0. {
                Done::Nothing
            } else {
                Done::All
            });
            return vec![match self.opens {
                Opens {
                    left: true,
                    right: false,
                } => self.draw_end((from, to), Side::Right, look),
                Opens {
                    left: false,
                    right: true,
                } => self.draw_end((from, to), Side::Left, look),
                _ => draw_box(bounds, self.round / 2., look),
            }];
        }
        let middle = from + (to - from) * self.completion / 100.;
        let inside = |done: Done| scene::Style {
            stroke: None,
            ..self.look_of(done)
        };
        vec![
            self.draw_end((from, middle), Side::Left, inside(Done::All)),
            self.draw_end((middle, to), Side::Right, inside(Done::Nothing)),
            draw_box(
                bounds,
                self.round / 2.,
                scene::Style {
                    fill: None,
                    ..self.look.clone()
                },
            ),
        ]
    }

    fn look_of(&self, done: Done) -> scene::Style {
        match done {
            Done::Nothing => scene::Style {
                fill: Some(self.undone.clone()).filter(is_visible),
                ..self.look.clone()
            },
            _ => self.look.clone(),
        }
    }

    fn draw_rounded_parts(&self) -> Vec<Shape> {
        let last = self.segments.len() - 1;
        let mut shapes = vec![self.draw_end(self.segments[0], Side::Left, self.look.clone())];
        for index in 1..last {
            let (from, to) = self.segments[index];
            let done = match (to - from) * self.completion / 100. {
                0. => Done::Nothing,
                width => Done::Until(width),
            };
            shapes.extend(self.draw_part(index, done));
            shapes.extend(self.draw_rules((from, to), self.look.stroke.clone()));
        }
        shapes.push(self.draw_end(self.segments[last], Side::Right, self.look.clone()));
        shapes.extend(self.draw_dots());
        shapes
    }

    /// A box without its other side.
    fn draw_end(&self, (from, to): Span, side: Side, style: scene::Style) -> Shape {
        let radius = self.round / 2.;
        let (top, bottom) = (self.top, self.top + self.height);
        // Clockwise: up on the left side, down on the right one.
        let (outer, inner, turn, first, last) = match side {
            Side::Left => (from, to, radius, bottom, top),
            Side::Right => (to, from, -radius, top, bottom),
        };
        let mut segments = vec![
            Segment::MoveTo(Point::new(inner, first)),
            Segment::LineTo(Point::new(outer + turn, first)),
        ];
        segments.extend(turn_corner(
            (outer + turn, first),
            (outer, first - turn),
            (outer, first),
        ));
        segments.push(Segment::LineTo(Point::new(outer, last + turn)));
        segments.extend(turn_corner(
            (outer, last + turn),
            (outer + turn, last),
            (outer, last),
        ));
        segments.push(Segment::LineTo(Point::new(inner, last)));
        Shape::Drawn(scene::Shape::Path(Path { segments, style }))
    }
}

/// A quarter circle; nothing when both ends stand in the corner.
fn turn_corner(from: (f64, f64), to: (f64, f64), corner: (f64, f64)) -> Option<Segment> {
    let toward =
        |(x, y): (f64, f64)| Point::new(x + (corner.0 - x) * ARC, y + (corner.1 - y) * ARC);
    (from != to).then(|| Segment::CubicTo {
        control1: toward(from),
        control2: toward(to),
        to: Point::new(to.0, to.1),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_cut_a_bar_at_its_pauses() {
        // given
        let bar = (2., 60.);
        // when
        let parts = cut(bar, &[(-16., 0.), (16., 32.), (32., 48.), (64., 80.)]);
        // then
        assert_eq!(parts, [(2., 16.), (48., 60.)]);
    }

    #[test]
    fn should_keep_a_sliver_of_a_bar_without_length() {
        // given
        let bar = (5., 5.);
        // when
        let parts = cut(bar, &[]);
        // then
        assert_eq!(parts, [(5., 6.)]);
    }
}
