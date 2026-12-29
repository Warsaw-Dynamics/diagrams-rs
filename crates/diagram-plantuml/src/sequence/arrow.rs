//! The arrows of messages with their texts.
//! Translated from PlantUML MIT skin/rose/{AbstractComponentRoseArrow,ComponentRoseArrow} and skin/ArrowConfiguration.
//! Copyright 2009-2024 Arnaud Roques.
use super::{
    model::{Arrow, Body, Head, Mark, Message, Side, Tip},
    studio::{
        Habits, Heads, MessageSide, Replies, Studio, at, block_of, dashed, look_of_text, plain,
    },
};
use crate::{
    RenderError, draw,
    klimt::{Drawing, Paint, TextBlock},
    scene::Stroke,
    sketch::Point,
    style::{Alignment, Style, setting::Edges},
};

pub(super) const TIP_LENGTH: f64 = 10.;
pub(super) const TIP_HALF: f64 = 4.;
pub(super) const CROSS_GAP: f64 = 6.;
pub(super) const CIRCLE: f64 = 8.;
pub(super) const CIRCLE_LINE: f64 = 1.5;
/// Left and right of a text.
pub(super) const TEXT_SIDE: f64 = 7.;
/// Above and below the whole arrow.
pub(super) const ROW_MARGIN: f64 = 4.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum HeadShape {
    None,
    Filled(Side),
    Open(Side),
    Cross,
}

/// What is at one end of an arrow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Dressing {
    pub point: HeadShape,
    pub has_circle: bool,
}

impl Dressing {
    fn of(head: Head) -> Self {
        let point = match (head.mark, head.tip) {
            (Some(Mark::Cross), _) => HeadShape::Cross,
            (_, Some(Tip::Filled(side))) => HeadShape::Filled(side),
            (_, Some(Tip::Open(side))) => HeadShape::Open(side),
            _ => HeadShape::None,
        };
        Self {
            point,
            has_circle: head.mark == Some(Mark::Circle),
        }
    }

    fn side(self) -> Option<Side> {
        match self.point {
            HeadShape::Filled(side) | HeadShape::Open(side) => Some(side),
            HeadShape::Cross => Some(Side::Whole),
            HeadShape::None => None,
        }
    }
}

/// An arrow as it is drawn: `first` is its left end.
#[derive(Clone, Debug)]
pub(super) struct Config {
    pub first: Dressing,
    pub last: Dressing,
    slant: f64,
    pub body: Body,
    /// The document writes the target of the arrow first.
    pub is_reversed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Direction {
    Right,
    Left,
    Both,
}

impl Config {
    pub fn of(message: &Message) -> Self {
        let Arrow {
            start,
            finish,
            body,
            ..
        } = message.arrow;
        Self {
            first: Dressing::of(start),
            last: Dressing::of(finish),
            slant: f64::from(start.slant) + f64::from(finish.slant),
            body,
            is_reversed: message.reversed,
        }
    }

    pub fn turned(self) -> Self {
        Self {
            first: self.last,
            last: self.first,
            ..self
        }
    }

    fn direction(&self) -> Direction {
        match (self.first.point, self.last.point) {
            (HeadShape::None, last) if last != HeadShape::None => Direction::Right,
            (first, HeadShape::None) if first != HeadShape::None => Direction::Left,
            _ => Direction::Both,
        }
    }

    /// How much lower the left and the right end are.
    fn slants(&self) -> (f64, f64) {
        let first = matches!(self.last.point, HeadShape::None | HeadShape::Cross);
        let last = matches!(
            self.first.point,
            HeadShape::None | HeadShape::Cross | HeadShape::Filled(_)
        );
        (
            if first { self.slant } else { 0. },
            if last { self.slant } else { 0. },
        )
    }

    /// Which half of the heads is drawn.
    pub fn side(&self) -> Side {
        self.last
            .side()
            .or(self.first.side())
            .unwrap_or(Side::Whole)
    }

    pub fn is_dotted(&self) -> bool {
        matches!(self.body, Body::Dashed | Body::Dotted)
    }
}

/// The colours and lines of an arrow.
#[derive(Clone, Debug)]
pub(super) struct Ink {
    /// The style's own line.
    pub line: Option<Stroke>,
    pub head: Paint,
    pub open: Option<Stroke>,
    pub cross: Option<Stroke>,
    pub circle: Paint,
    pub heads: Heads,
}

impl Ink {
    pub fn of(style: &Style, heads: Heads) -> Self {
        let line = draw::stroke(style);
        let color = line.as_ref().map(|stroke| stroke.brush.clone());
        Self {
            head: Paint {
                fill: color,
                stroke: plain(&line, 1.),
            },
            open: plain(&line, style.line_thickness),
            cross: plain(&line, 2.),
            circle: Paint {
                fill: draw::visible(style.background.clone()),
                stroke: plain(&line, CIRCLE_LINE),
            },
            line,
            heads,
        }
    }
}

/// The text of a message behind its number.
pub(super) fn set_message(
    studio: &mut Studio<'_, '_>,
    message: &Message,
    style: &Style,
) -> Result<TextBlock, RenderError> {
    let longest = style.maximum_width.or(studio.habits.longest_message);
    let Habits {
        message_padding,
        message_margin,
        message_side,
        ..
    } = studio.habits;
    let lines_side = match message_side {
        MessageSide::Fixed(_) => style.align,
        _ => Alignment::Left,
    };
    let look = look_of_text(style).on(lines_side).wrapped(longest);
    let text = match &message.number {
        None => block_of(
            &studio
                .text(&message.text, look)?
                .stretched(TEXT_SIDE, TEXT_SIDE),
        ),
        Some(number) => {
            let gap = Edges {
                right: 4.,
                ..Edges::default()
            };
            let number = block_of(&studio.text(number, look.clone())?).with_margin(gap);
            let words = if message.text.is_empty() {
                " "
            } else {
                &message.text
            };
            number.beside(
                block_of(&studio.typeset(words, look)?.stretched(TEXT_SIDE, TEXT_SIDE)),
                0.5,
            )
        }
    };
    if message_padding == Edges::default() && message_margin == Edges::default() {
        return Ok(text);
    }
    Ok(text
        .with_margin(message_padding)
        .with_margin(message_margin))
}

/// The style of a message with its own colour.
pub(super) fn style_message(studio: &Studio<'_, '_>, message: &Message) -> Style {
    let style = studio.marked_style(&["arrow"], &message.stereotype.names);
    let line_color = message.arrow.color.map_or(style.line_color, Into::into);
    Style {
        line_color,
        ..style
    }
}

/// An arrow between two places.
#[derive(Clone, Debug)]
pub(super) struct Straight {
    text: TextBlock,
    pub config: Config,
    ink: Ink,
    dash: Option<Stroke>,
    side: Alignment,
    is_below: bool,
}

impl Straight {
    pub fn set(
        studio: &mut Studio<'_, '_>,
        message: &Message,
        config: Config,
    ) -> Result<Self, RenderError> {
        let style = style_message(studio, message);
        let text = set_message(studio, message, &style)?;
        let ink = Ink::of(&style, studio.habits.heads);
        let dash = match config.is_dotted() && style.line_style.is_empty() {
            true => dashed(&ink.line, style.line_thickness),
            false => ink.line.clone(),
        };
        Ok(Self {
            text,
            side: choose_side(studio.habits.message_side, &config),
            is_below: studio.habits.replies == Replies::Below && config.is_reversed,
            config,
            ink,
            dash,
        })
    }

    /// The same arrow in the other direction or without its text.
    pub fn bare(&self, config: Config) -> Self {
        Self {
            text: TextBlock::empty(0., 0.),
            config,
            ..self.clone()
        }
    }

    fn text_height(&self) -> f64 {
        self.text.height + 2.
    }

    pub fn width(&self) -> f64 {
        self.text.width + 2. * TEXT_SIDE + TIP_LENGTH
    }

    pub fn height(&self) -> f64 {
        let (first, last) = self.config.slants();
        self.text_height() + TIP_HALF + 2. * ROW_MARGIN + first + last
    }

    /// The distance of the line from the top.
    pub fn contact(&self) -> f64 {
        if self.is_below {
            ROW_MARGIN
        } else {
            self.text_height() + ROW_MARGIN
        }
    }

    /// Where activations that start with this arrow begin.
    pub fn start(&self) -> f64 {
        self.contact() + self.config.slants().1
    }

    /// Where further targets of the message have their arrows.
    pub fn line_top(&self) -> f64 {
        if self.is_below {
            0.
        } else {
            self.text_height() - 2.
        }
    }

    /// The arrow `width` long; `shift` is where its text starts, or how much room it leaves at the end.
    pub fn draw(&self, width: f64, shift: f64) -> Drawing {
        let mut drawing = Drawing::default();
        if self.config.body == Body::Hidden {
            return drawing;
        }
        let line_y = if self.is_below {
            0.
        } else {
            self.text_height()
        };
        let text_y = if self.is_below { 1. } else { 0. };
        let (first, last) = self.config.slants();
        self.draw_left(&mut drawing, at(1., line_y + first), width);
        self.draw_right(&mut drawing, at(width - 2., line_y + last), width);
        self.draw_line(&mut drawing, line_y, width);
        drawing.add(
            self.text.drawing.clone(),
            at(self.text_x(width, shift), text_y),
        );
        let mut whole = Drawing::default();
        whole.add(drawing, at(0., ROW_MARGIN));
        whole
    }

    fn text_x(&self, width: f64, shift: f64) -> f64 {
        let spare = width - shift.abs() - self.text.width;
        let direction = self.config.direction();
        let x = match self.side {
            Alignment::Center => spare / 2.,
            Alignment::Right if direction == Direction::Right => spare - TEXT_SIDE - TIP_LENGTH,
            Alignment::Right => spare - TEXT_SIDE,
            Alignment::Left if direction == Direction::Right => TEXT_SIDE,
            Alignment::Left => TEXT_SIDE + TIP_LENGTH,
        };
        x + shift.max(0.)
    }

    fn draw_line(&self, drawing: &mut Drawing, y: f64, width: f64) {
        let start = cut_start(self.config.first);
        let end = width - 1. - cut_end(self.config.last);
        let (first, last) = self.config.slants();
        let points = if first != 0. {
            [at(end, y), at(0., y + first)]
        } else if last != 0. {
            [at(start, y), at(width - 2., y + last)]
        } else {
            [at(start, y), at(end, y)]
        };
        drawing.line(&points, self.dash.clone());
    }

    fn draw_left(&self, drawing: &mut Drawing, tip: Point, width: f64) {
        let end = self.config.first;
        let mut tip = tip;
        if end.has_circle {
            let corner = at(
                tip.x - CIRCLE / 2. - CIRCLE_LINE,
                tip.y - CIRCLE / 2. - CIRCLE_LINE / 2.,
            );
            drawing.ellipse(
                crate::sketch::Rect::new(corner, CIRCLE, CIRCLE),
                self.ink.circle.clone(),
            );
            if end.point != HeadShape::Cross {
                tip.x += CIRCLE / 2. + CIRCLE_LINE;
            }
        }
        let turn = (-self.config.slants().0).atan2(width);
        draw_point(drawing, (tip, 1., turn), (end.point, &self.ink));
    }

    fn draw_right(&self, drawing: &mut Drawing, tip: Point, width: f64) {
        let end = self.config.last;
        let mut tip = tip;
        if end.has_circle {
            let corner = at(
                tip.x - CIRCLE / 2. + CIRCLE_LINE,
                tip.y - CIRCLE / 2. - CIRCLE_LINE / 2.,
            );
            drawing.ellipse(
                crate::sketch::Rect::new(corner, CIRCLE, CIRCLE),
                self.ink.circle.clone(),
            );
            tip.x -= CIRCLE / 2. + CIRCLE_LINE;
        }
        let turn = self.config.slants().1.atan2(width);
        draw_point(drawing, (tip, -1., turn), (end.point, &self.ink));
    }
}

/// How far from the left end the line starts.
fn cut_start(end: Dressing) -> f64 {
    let circle = match end.point {
        _ if !end.has_circle => 0.,
        HeadShape::None => CIRCLE / 2.,
        HeadShape::Cross => 0.,
        _ => CIRCLE / 2. + CIRCLE_LINE,
    };
    circle + cut_for_point(end.point)
}

fn cut_end(end: Dressing) -> f64 {
    let circle = match end.point {
        _ if !end.has_circle => 0.,
        HeadShape::None => CIRCLE / 2.,
        _ => CIRCLE / 2. + CIRCLE_LINE,
    };
    circle + cut_for_point(end.point)
}

fn cut_for_point(point: HeadShape) -> f64 {
    match point {
        HeadShape::Filled(Side::Whole) => TIP_LENGTH / 2.,
        HeadShape::Cross => 2. * CROSS_GAP,
        _ => 0.,
    }
}

fn choose_side(side: MessageSide, config: &Config) -> Alignment {
    let direction = config.direction();
    match (side, direction) {
        (MessageSide::Fixed(side), _) => side,
        (MessageSide::First, direction) => {
            match (direction == Direction::Left) == config.is_reversed {
                true => Alignment::Left,
                false => Alignment::Right,
            }
        }
        (_, Direction::Both) => Alignment::Center,
        (MessageSide::Direction, Direction::Right)
        | (MessageSide::ReverseDirection, Direction::Left) => Alignment::Left,
        _ => Alignment::Right,
    }
}

/// Where the point of an arrow is, on which side of it (1 or -1) its line is, and how the line is turned.
type Pose = (Point, f64, f64);

/// The point of an arrow that ends at `tip`.
fn draw_point(drawing: &mut Drawing, (tip, way, turn): Pose, (point, ink): (HeadShape, &Ink)) {
    let (sin, cos) = turn.sin_cos();
    let place = |x: f64, y: f64| at(tip.x + x * cos - y * sin, tip.y + x * sin + y * cos);
    match point {
        HeadShape::None => {}
        HeadShape::Filled(side) => {
            let corners = find_corners(side, way, ink.heads);
            let corners: Vec<_> = corners.into_iter().map(|(x, y)| place(x, y)).collect();
            drawing.polygon(&corners, ink.head.clone());
        }
        HeadShape::Open(side) => {
            for y in find_barbs(side) {
                drawing.line(&[tip, place(way * TIP_LENGTH, y)], ink.open.clone());
            }
        }
        HeadShape::Cross => {
            let left = if way > 0. {
                tip.x + CROSS_GAP
            } else {
                tip.x - CROSS_GAP - TIP_LENGTH
            };
            draw_cross(drawing, at(left, tip.y), ink.cross.clone());
        }
    }
}

/// How high above the tip the open ends of a head are, from top to bottom.
pub(super) fn find_barbs(side: Side) -> impl Iterator<Item = f64> {
    let upper = (side != Side::Lower).then_some(-TIP_HALF);
    let lower = (side != Side::Upper).then_some(TIP_HALF);
    upper.into_iter().chain(lower)
}

/// A cross as wide as an arrow head; `left` is the middle of its left edge.
pub(super) fn draw_cross(drawing: &mut Drawing, left: Point, stroke: Option<Stroke>) {
    let (top, bottom) = (left.y - TIP_LENGTH / 2., left.y + TIP_LENGTH / 2.);
    let right = left.x + TIP_LENGTH;
    drawing.line(&[at(left.x, top), at(right, bottom)], stroke.clone());
    drawing.line(&[at(left.x, bottom), at(right, top)], stroke);
}

/// The corners of a filled head around its tip.
pub(super) fn find_corners(side: Side, way: f64, heads: Heads) -> Vec<(f64, f64)> {
    let back = way * TIP_LENGTH;
    match side {
        Side::Upper => vec![(back, -TIP_HALF), (0., 0.), (back, 0.)],
        Side::Lower => vec![(back, 0.), (0., 0.), (back, TIP_HALF)],
        Side::Whole => {
            let notch = (heads == Heads::Notched).then_some((back - way * 4., 0.));
            [(back, -TIP_HALF), (0., 0.), (back, TIP_HALF)]
                .into_iter()
                .chain(notch)
                .collect()
        }
    }
}
