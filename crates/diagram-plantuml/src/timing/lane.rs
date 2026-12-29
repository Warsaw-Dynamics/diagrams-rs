//! What the pictures of all kinds of players share: their constraints and notes.
//! Translated from PlantUML MIT timingdiagram.graphic.Panels and timingdiagram.TimeConstraint.
//! Copyright 2009-2024 Arnaud Roques.
use super::{
    analog::Analog,
    build::{Constraint, Course, Note, Track},
    ribbon::Ribbon,
    robust::Robust,
    ruler::Rule,
    signal::{Binary, Clock},
    syntax::Edge,
    time::Instant,
};
use crate::{
    RenderError,
    kit::draw::{NOTE_MARGIN, Sketch, Words, draw_line, draw_note, draw_polygon, stroke_of},
    scene::{Stroke, Style as Look},
    sketch::{Element, Point, Shape},
    style::{Query, Style},
};

/// Above and below a wave.
pub(super) const MARGIN: f64 = 8.;
const CONSTRAINT_MARGIN: f64 = 5.;
const NOTE_GAP: f64 = 10.;

/// The picture of one player, whose times start at x = 0 and whose top is at y = 0.
pub(super) trait Panel {
    /// How much room it takes before its first time.
    fn left_width(&self) -> f64;
    fn height(&self) -> f64;
    /// Where a message may touch it at `time`.
    fn project(&self, time: Instant) -> Option<[Point; 2]>;
    /// `left` is the room before the first time that all players share.
    fn draw(&self, origin: Point, left: f64) -> Vec<Element>;
}

pub(super) fn measure<'m>(
    sketch: &mut Sketch<'_, '_>,
    track: &'m Track,
    rule: &'m Rule,
) -> Result<Box<dyn Panel + 'm>, RenderError> {
    let lane = Lane::measure(sketch, track, rule)?;
    Ok(match &track.kind {
        Course::Robust => Box::new(Robust::measure(sketch, lane)?),
        Course::Concise | Course::Rectangle => Box::new(Ribbon::measure(sketch, lane)?),
        Course::Binary => Box::new(Binary::measure(sketch, lane)?),
        Course::Analog(bounds) => Box::new(Analog::measure(sketch, lane, bounds.as_ref())?),
        Course::Clock(rhythm) => Box::new(Clock::new(lane, *rhythm)),
    })
}

pub(super) struct Lane<'m> {
    pub track: &'m Track,
    pub rule: &'m Rule,
    pub style: Style,
    constraints: Vec<(&'m Constraint, Words, Style)>,
    notes: Vec<(&'m Note, Words, Style)>,
}

impl<'m> Lane<'m> {
    fn measure(
        sketch: &mut Sketch<'_, '_>,
        track: &'m Track,
        rule: &'m Rule,
    ) -> Result<Self, RenderError> {
        let kind = match track.kind {
            Course::Robust => "robust",
            Course::Concise => "concise",
            Course::Rectangle => "rectangle",
            Course::Binary => "binary",
            Course::Analog(_) => "analog",
            Course::Clock(_) => "clock",
        };
        let query =
            Query::new(&["timingDiagram", kind]).with_stereotypes(track.stereotype.as_slice());
        let arrow = sketch.skin.find(&["timingDiagram", "constraintArrow"]);
        let constraints = track.constraints.iter().map(|constraint| {
            let color = constraint.color.as_deref();
            let style = Style {
                line_color: color
                    .and_then(|color| sketch.color(color))
                    .unwrap_or(arrow.line_color),
                ..arrow.clone()
            };
            Ok((constraint, sketch.words(&constraint.text, &style)?, style))
        });
        let constraints = constraints.collect::<Result<Vec<_>, RenderError>>()?;
        let notes = track.notes.iter().map(|note| {
            let query =
                Query::new(&["timingDiagram", "note"]).with_stereotypes(note.stereotype.as_slice());
            let style = sketch.skin.style(&query);
            Ok((note, sketch.words(&note.text, &style)?, style))
        });
        Ok(Self {
            track,
            rule,
            notes: notes.collect::<Result<Vec<_>, RenderError>>()?,
            constraints,
            style: sketch.skin.style(&query),
        })
    }

    /// The room above the picture for constraints, each of which stands at `level`.
    pub fn constraints_height(&self, level: impl Fn(&Constraint) -> f64) -> f64 {
        let heights = self
            .constraints
            .iter()
            .map(|(constraint, words, _)| words.height + CONSTRAINT_MARGIN - level(constraint));
        heights.fold(0., f64::max)
    }

    pub fn draw_constraints(
        &self,
        origin: Point,
        margin: f64,
        level: impl Fn(&Constraint) -> f64,
    ) -> Vec<Element> {
        let draw = |(constraint, words, style): &(&Constraint, Words, Style)| {
            let ends = [
                origin.x + self.rule.place(constraint.from) + margin,
                origin.x + self.rule.place(constraint.to) - margin,
            ];
            Element {
                name: format!("{}:{}", constraint.from, constraint.to),
                owner: self.track.code.clone(),
                shapes: draw_span(ends, origin.y + level(constraint), (words, style)),
                ..Element::new("", "timing-constraint")
            }
        };
        self.constraints.iter().map(draw).collect()
    }

    fn notes_at(&self, edge: Edge) -> impl Iterator<Item = &(&'m Note, Words, Style)> {
        self.notes
            .iter()
            .filter(move |(note, ..)| note.edge == edge)
    }

    pub fn notes_height(&self, edge: Edge) -> f64 {
        let heights = self
            .notes_at(edge)
            .map(|(_, words, _)| words.height + NOTE_MARGIN.1 + NOTE_GAP);
        heights.fold(0., f64::max)
    }

    pub fn draw_notes(&self, origin: Point, edge: Edge) -> Vec<Element> {
        let gap = match edge {
            Edge::Top => 0.,
            Edge::Bottom => NOTE_GAP / 2.,
        };
        let draw = |(note, words, style): &(&Note, Words, Style)| {
            let x = note.at.map_or(0., |time| self.rule.place(time));
            Element {
                owner: self.track.code.clone(),
                shapes: draw_note(Point::new(origin.x + x, origin.y + gap), words, style),
                ..Element::new("", "timing-note")
            }
        };
        self.notes_at(edge).map(draw).collect()
    }

    /// An element of the picture at `time`, or before the first one.
    pub fn element(&self, time: Option<Instant>, name: &str, shapes: Vec<Shape>) -> Element {
        let time = time.map_or_else(|| "initial".to_owned(), |time| time.to_string());
        Element {
            name: format!("{time}:{name}"),
            owner: self.track.code.clone(),
            shapes,
            ..Element::new("", "timing-change")
        }
    }

    pub fn wave(&self, shapes: Vec<Shape>) -> Element {
        Element {
            name: self.track.title.clone(),
            owner: self.track.code.clone(),
            shapes,
            ..Element::new("", "timing-wave")
        }
    }
}

/// An arrow with two heads, which point inwards when there is little room between them.
fn draw_span([left, right]: [f64; 2], y: f64, (words, style): (&Words, &Style)) -> Vec<Shape> {
    let Some(stroke) = stroke_of(style) else {
        return Vec::new();
    };
    let look = Look {
        fill: Some(style.line_color.into()),
        stroke: Some(Stroke::solid(style.line_color, 1.)),
    };
    let head = |tip: f64, side: f64| {
        let corners = [(8. * side, 4.), (8. * side, -4.), (0., 0.)];
        let corners = corners.map(|(dx, dy)| Point::new(tip + dx, y + dy));
        draw_polygon(&corners, look.clone())
    };
    let (gap, side) = if right - left > 20. {
        (3., 1.)
    } else {
        (-1., -1.)
    };
    let line = [Point::new(left + gap, y), Point::new(right - gap, y)];
    let at = Point::new(
        left + (right - left - words.width) / 2.,
        y - words.height - CONSTRAINT_MARGIN,
    );
    vec![
        draw_line(&line, stroke),
        head(left, side),
        head(right, -side),
        words.at(at),
    ]
}
