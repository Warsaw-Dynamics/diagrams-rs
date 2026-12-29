//! A player whose states stand in a ribbon. Translated from PlantUML MIT timingdiagram.graphic.PanelsState.
//! Copyright 2009-2024 Arnaud Roques.
use super::{
    build::{Change, Course, Look, look_of as look_of_state},
    lane::{Lane, Panel},
    syntax::Edge,
    time::Instant,
};
use crate::{
    RenderError,
    kit::draw::{Sketch, Words, draw_line, draw_polygon, look_of, stroke_of},
    scene::{self as display, Path, Stroke, Style as Paint},
    sketch::{Element, Point, Shape},
    style::Style,
};

const HEIGHT: f64 = 24.;
const LEAST_TOP: f64 = 5.;
const BOTTOM: f64 = 10.;
/// Beside the text of a state.
const MARGIN: f64 = 12.;
/// How far the ends of a state are pointed.
const POINT: f64 = 12.;

pub(super) struct Ribbon<'m> {
    lane: Lane<'m>,
    initial: Option<(&'m Change, Words, Style)>,
    changes: Vec<Piece<'m>>,
}

struct Piece<'m> {
    change: &'m Change,
    words: Words,
    comment: Option<Words>,
    style: Style,
}

/// Where a state begins or ends.
#[derive(Clone, Copy, PartialEq, Eq)]
enum End {
    Closed,
    /// The state goes on outside the picture.
    Open,
}

impl<'m> Ribbon<'m> {
    pub fn measure(sketch: &mut Sketch<'_, '_>, lane: Lane<'m>) -> Result<Self, RenderError> {
        let track = lane.track;
        let mut read = |change: &'m Change| {
            let comment = change.comment.as_deref();
            let comment = comment.map(|comment| sketch.words(comment, &lane.style));
            Ok::<_, RenderError>(Piece {
                change,
                words: sketch.words(&change.state, &lane.style)?,
                comment: comment.transpose()?,
                style: sketch.repaint(&lane.style, change.color.as_deref()),
            })
        };
        let changes = track.changes.iter().map(&mut read);
        let changes = changes.collect::<Result<Vec<_>, _>>()?;
        let initial = track.initial.as_ref().map(read).transpose()?;
        // The colours of the first change hold before it too.
        let below = changes.first().map_or(&lane.style, |piece| &piece.style);
        let initial = initial.map(|piece| {
            let style = sketch.repaint(below, piece.change.color.as_deref());
            (piece.change, piece.words, style)
        });
        Ok(Self {
            initial,
            changes,
            lane,
        })
    }

    fn ribbon_height(&self) -> f64 {
        self.lane.track.height.map_or(HEIGHT, f64::from)
    }

    fn constraints_height(&self) -> f64 {
        self.lane.constraints_height(|_| 0.).max(LEAST_TOP)
    }

    fn comments_height(&self) -> f64 {
        let comments = self
            .changes
            .iter()
            .filter_map(|piece| piece.comment.as_ref());
        comments.map(|words| words.height).fold(0., f64::max)
    }

    fn ribbon_top(&self) -> f64 {
        self.constraints_height() + self.comments_height() + self.lane.notes_height(Edge::Top)
    }

    /// The line of a state between two places that has no ribbon.
    fn draw_flat(&self, (from, to): (f64, f64), top: f64, style: &Style) -> Vec<Shape> {
        let middle = top + self.ribbon_height() / 2.;
        let line = [Point::new(from, middle), Point::new(to, middle)];
        stroke_of(style)
            .map(|stroke| draw_line(&line, stroke))
            .into_iter()
            .collect()
    }

    /// The ribbon of a state between two places, without its text.
    fn draw_ribbon(&self, ends: [(f64, End); 2], top: f64, style: &Style) -> Vec<Shape> {
        let bottom = top + self.ribbon_height();
        let point = match self.lane.track.kind {
            Course::Rectangle => 0.,
            _ => POINT,
        };
        // Each end from its upper to its lower corner.
        let corners = |(x, end): (f64, End), inwards: f64| match end {
            End::Closed if point > 0. => vec![
                Point::new(x + inwards * point, top),
                Point::new(x, top + self.ribbon_height() / 2.),
                Point::new(x + inwards * point, bottom),
            ],
            _ => vec![Point::new(x, top), Point::new(x, bottom)],
        };
        let (left, right) = (corners(ends[0], 1.), corners(ends[1], -1.));
        // From the upper left corner clockwise.
        let around: Vec<Point> = left[..1]
            .iter()
            .chain(&right)
            .chain(left[1..].iter().rev())
            .copied()
            .collect();
        let look = look_of(style);
        match ends.map(|(_, end)| end) {
            [End::Closed, End::Closed] => vec![draw_polygon(&around, look)],
            [End::Open, _] => {
                let edge: Vec<Point> = left[..1]
                    .iter()
                    .chain(&right)
                    .chain(left.last())
                    .copied()
                    .collect();
                vec![draw_inside(&around, &look), draw_open(&edge, look)]
            }
            [_, End::Open] => {
                let edge: Vec<Point> = right[..1]
                    .iter()
                    .chain(&left)
                    .chain(right.last())
                    .copied()
                    .collect();
                vec![draw_inside(&around, &look), draw_open(&edge, look)]
            }
        }
    }

    /// The initial state of a player without changes: a ribbon without ends.
    fn draw_single(&self, (from, to): (f64, f64), top: f64) -> Vec<Shape> {
        let bottom = top + self.ribbon_height();
        let around =
            [(from, top), (to, top), (to, bottom), (from, bottom)].map(|(x, y)| Point::new(x, y));
        let look = look_of(&self.lane.style);
        let edge = |y: f64| {
            Some(draw_line(
                &[Point::new(from, y), Point::new(to, y)],
                look.stroke.clone()?,
            ))
        };
        [draw_inside(&around, &look)]
            .into_iter()
            .chain([top, bottom].into_iter().filter_map(edge))
            .collect()
    }

    fn draw_initial(&self, origin: Point) -> Option<Element> {
        let (change, words, style) = self.initial.as_ref()?;
        let next = self.changes.first();
        let end = next.map_or(self.lane.rule.width(), |piece| {
            self.lane.rule.place(piece.change.at)
        });
        let places = (origin.x - self.left_width(), origin.x + end);
        let look = look_of_state(&change.state);
        let ribbon = match (look, next) {
            (Look::Flat, None) => self.draw_flat(places, origin.y, &self.lane.style),
            (Look::Flat, Some(next)) => self.draw_flat(places, origin.y, &next.style),
            (_, None) => self.draw_single(places, origin.y),
            _ => self.draw_ribbon(
                [(places.0, End::Open), (places.1, End::Closed)],
                origin.y,
                style,
            ),
        };
        let y = origin.y + self.ribbon_height() / 2. - words.height / 2.;
        let text =
            (look != Look::Flat).then(|| words.at(Point::new(origin.x - MARGIN - words.width, y)));
        let shapes = ribbon.into_iter().chain(text).collect();
        Some(self.lane.element(None, &change.state, shapes))
    }

    fn draw_piece(&self, index: usize, origin: Point) -> Element {
        let piece = &self.changes[index];
        let from = origin.x + self.lane.rule.place(piece.change.at);
        let next = self.changes.get(index + 1);
        let end = next.map_or(self.lane.rule.width(), |next| {
            self.lane.rule.place(next.change.at)
        });
        let to = origin.x + end;
        let last = next.map_or(End::Open, |_| End::Closed);
        let look = piece.change.look();
        let ribbon = match look {
            Look::Hidden => Vec::new(),
            Look::Flat => self.draw_flat((from, to), origin.y, &piece.style),
            _ => self.draw_ribbon([(from, End::Closed), (to, last)], origin.y, &piece.style),
        };
        let words = &piece.words;
        let x = match last {
            End::Closed => f64::midpoint(from, to) - words.width / 2.,
            End::Open => from + MARGIN,
        };
        let y = origin.y + self.ribbon_height() / 2. - words.height / 2.;
        let text = (look == Look::Named).then(|| words.at(Point::new(x, y)));
        let comment = piece.comment.as_ref();
        let comment =
            comment.map(|words| words.at(Point::new(from + MARGIN, origin.y - words.height)));
        let shapes = ribbon.into_iter().chain(text).chain(comment).collect();
        self.lane
            .element(Some(piece.change.at), &piece.change.state, shapes)
    }
}

/// Fills an outline and paints its edge in the same colour.
fn draw_inside(around: &[Point], look: &Paint) -> Shape {
    let edge = look.stroke.as_ref().zip(look.fill.clone());
    let stroke = edge.map(|(stroke, brush)| Stroke {
        brush,
        ..stroke.clone()
    });
    draw_polygon(
        around,
        Paint {
            stroke,
            fill: look.fill.clone(),
        },
    )
}

/// An outline without its last side; its inside is filled all the same.
fn draw_open(points: &[Point], style: Paint) -> Shape {
    Shape::Drawn(display::Shape::Path(Path::polyline(points, style)))
}

impl Panel for Ribbon<'_> {
    fn left_width(&self) -> f64 {
        let initial = self.initial.as_ref();
        initial.map_or(0., |(_, words, _)| words.width + 2. * MARGIN)
    }

    fn height(&self) -> f64 {
        self.ribbon_top() + self.ribbon_height() + self.lane.notes_height(Edge::Bottom) + BOTTOM
    }

    fn project(&self, time: Instant) -> Option<[Point; 2]> {
        let x = self.lane.rule.place(time);
        let half = self.ribbon_height() / 2.;
        let middle = self.ribbon_top() + half;
        let is_change = self.changes.iter().any(|piece| piece.change.at == time);
        let reach = if is_change { 0. } else { half };
        Some([Point::new(x, middle - reach), Point::new(x, middle + reach)])
    }

    fn draw(&self, origin: Point, _: f64) -> Vec<Element> {
        let ribbon = Point::new(origin.x, origin.y + self.ribbon_top());
        let constraints = Point::new(origin.x, origin.y + self.constraints_height() / 2.);
        let below = ribbon.y - self.comments_height() + self.ribbon_height();
        let below = Point::new(origin.x, below);
        self.draw_initial(ribbon)
            .into_iter()
            .chain((0..self.changes.len()).map(|index| self.draw_piece(index, ribbon)))
            .chain(self.lane.draw_constraints(constraints, 1., |_| 0.))
            .chain(self.lane.draw_notes(origin, Edge::Top))
            .chain(self.lane.draw_notes(below, Edge::Bottom))
            .collect()
    }
}
