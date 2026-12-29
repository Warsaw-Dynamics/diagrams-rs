//! The arrows of messages from a participant to itself.
//! Translated from PlantUML MIT skin/rose/ComponentRoseSelfArrow.
//! Copyright 2009-2024 Arnaud Roques.
use super::{
    arrow::{
        CIRCLE, CIRCLE_LINE, CROSS_GAP, Config, HeadShape, Ink, ROW_MARGIN, TEXT_SIDE, TIP_HALF,
        TIP_LENGTH, draw_cross, find_barbs, find_corners, set_message, style_message,
    },
    model::{Body, Message, Side},
    studio::{Studio, area, at, dashed},
};
use crate::{
    RenderError,
    klimt::{Drawing, TextBlock},
    scene::Stroke,
};

const WIDTH: f64 = 45.;
const RIGHT: f64 = WIDTH - 3.;
const DROP: f64 = 13.;
const STEP: f64 = 5.;

/// An arrow that leaves a lifeline and comes back to it.
#[derive(Clone, Debug)]
pub(super) struct Loop {
    text: TextBlock,
    pub config: Config,
    ink: Ink,
    line: Option<Stroke>,
}

/// How active the participant is where the arrow leaves.
#[derive(Clone, Copy, Debug)]
pub(super) struct Depth {
    pub level: usize,
    /// How much further left the arrow comes back.
    pub shift: f64,
}

/// Where the ends of the arrow are.
struct Ends {
    first: f64,
    last: f64,
}

impl Loop {
    pub fn set(studio: &mut Studio<'_, '_>, message: &Message) -> Result<Self, RenderError> {
        let style = style_message(studio, message);
        let config = Config::of(message);
        let ink = Ink::of(&style, studio.habits.heads);
        let line = if config.is_dotted() {
            dashed(&ink.line, style.line_thickness)
        } else {
            ink.open.clone()
        };
        Ok(Self {
            text: set_message(studio, message, &style)?,
            config,
            ink,
            line,
        })
    }

    fn text_height(&self) -> f64 {
        self.text.height + 2.
    }

    pub fn width(&self) -> f64 {
        (self.text.width + 2. * TEXT_SIDE).max(WIDTH + 5.)
    }

    /// The width of the drawing itself.
    pub fn drawn_width(&self) -> f64 {
        let text = if self.text.width == 0. {
            0.
        } else {
            TEXT_SIDE + self.text.width
        };
        text.max(RIGHT)
    }

    pub fn height(&self) -> f64 {
        self.text_height() + TIP_HALF + DROP + 2. * ROW_MARGIN
    }

    pub fn contact(&self) -> f64 {
        (self.text_height() + self.text_height() + DROP) / 2.
    }

    pub fn start(&self) -> f64 {
        self.text_height() + ROW_MARGIN
    }

    pub fn end(&self) -> f64 {
        self.text_height() + DROP + ROW_MARGIN
    }

    pub fn draw(&self, depth: Depth) -> Drawing {
        let mut drawing = Drawing::default();
        if self.config.body == Body::Hidden {
            return drawing;
        }
        match self.config.is_reversed {
            true => self.draw_left(&mut drawing, depth),
            false => self.draw_right(&mut drawing, depth),
        }
        drawing.add(self.text.drawing.clone(), at(TEXT_SIDE, 0.));
        let mut whole = Drawing::default();
        whole.add(drawing, at(0., ROW_MARGIN));
        whole
    }

    fn draw_circle(&self, drawing: &mut Drawing, x: f64, y: f64) {
        let corner = at(
            x - CIRCLE / 2. - CIRCLE_LINE,
            y - CIRCLE / 2. - CIRCLE_LINE / 2.,
        );
        drawing.ellipse(
            area(corner.x, corner.y, CIRCLE, CIRCLE),
            self.ink.circle.clone(),
        );
    }

    fn draw_right(&self, drawing: &mut Drawing, depth: Depth) {
        let top = self.text_height();
        let ends = self.round_right_ends(drawing, depth);
        let Ends { first, last } = ends;
        let short = if matches!(self.config.last.point, HeadShape::Open(_)) {
            last - 1.
        } else {
            last
        };
        drawing.line(&[at(first, top), at(RIGHT, top)], self.line.clone());
        drawing.line(&[at(RIGHT, top), at(RIGHT, top + DROP)], self.line.clone());
        drawing.line(
            &[at(short, top + DROP), at(RIGHT, top + DROP)],
            self.line.clone(),
        );
        match self.config.first.point {
            HeadShape::Open(_) => self.draw_first_barbs(drawing, at(first, top)),
            shape => self.draw_right_point(drawing, shape, at(first, top)),
        }
        self.draw_right_point(drawing, self.config.last.point, at(last, top + DROP));
    }

    /// Draws the circles and finds where the line starts and ends behind them.
    fn round_right_ends(&self, drawing: &mut Drawing, depth: Depth) -> Ends {
        let top = self.text_height();
        let Config { first, last, .. } = self.config;
        let mut ends = Ends {
            first: depth.shift.min(0.),
            last: if depth.shift > 0. { -depth.shift } else { 1. },
        };
        if first.has_circle {
            self.draw_circle(drawing, ends.first + 1., top);
            ends.first += CIRCLE / 2. + CIRCLE_LINE + 1.;
            ends.first -= if first.point == HeadShape::None {
                CIRCLE_LINE + 1.
            } else {
                0.
            };
        }
        if last.has_circle {
            self.draw_circle(drawing, ends.last, top + DROP);
            ends.last += CIRCLE / 2. + CIRCLE_LINE;
        }
        ends.first += if first.point == HeadShape::Cross {
            2. * CROSS_GAP
        } else {
            0.
        };
        ends.last += if last.point == HeadShape::Cross {
            2. * CROSS_GAP
        } else {
            0.
        };
        ends
    }

    fn draw_right_point(&self, drawing: &mut Drawing, point: HeadShape, tip: crate::scene::Point) {
        match point {
            HeadShape::None => {}
            HeadShape::Cross => draw_cross(drawing, at(CROSS_GAP, tip.y), self.ink.cross.clone()),
            HeadShape::Open(_) => self.draw_barbs(drawing, tip, 1.),
            HeadShape::Filled(_) => self.draw_head(drawing, tip, 1.),
        }
    }

    /// The upper half of a head is the outer one, which is below the line where the arrow leaves.
    fn draw_first_barbs(&self, drawing: &mut Drawing, tip: crate::scene::Point) {
        for y in find_barbs(self.config.side()) {
            drawing.line(
                &[tip, at(tip.x + TIP_LENGTH, tip.y - y)],
                self.ink.open.clone(),
            );
        }
    }

    fn draw_barbs(&self, drawing: &mut Drawing, tip: crate::scene::Point, way: f64) {
        for y in find_barbs(self.config.side()) {
            drawing.line(
                &[tip, at(tip.x + way * TIP_LENGTH, tip.y + y)],
                self.ink.open.clone(),
            );
        }
    }

    fn draw_head(&self, drawing: &mut Drawing, tip: crate::scene::Point, way: f64) {
        let side = self.config.side();
        let back = if side == Side::Whole { 0. } else { 1. };
        let corners = find_corners(side, way, self.ink.heads);
        let corners: Vec<_> = corners
            .into_iter()
            .map(|(x, y)| at(tip.x + x - back, tip.y + y))
            .collect();
        drawing.polygon(&corners, self.ink.head.clone());
    }

    fn draw_left(&self, drawing: &mut Drawing, depth: Depth) {
        let (top, width) = (self.text_height(), self.width());
        let Config { first, last, .. } = self.config;
        let mut ends = self.round_left_ends(drawing, depth);
        let is_whole = last.point == HeadShape::Filled(Side::Whole);
        ends.first += 1.;
        let left = width - RIGHT;
        let short = ends.last + if is_whole { 1. } else { 0. };
        drawing.line(
            &[at(left, top), at(left + RIGHT - ends.first, top)],
            self.line.clone(),
        );
        drawing.line(&[at(left, top), at(left, top + DROP)], self.line.clone());
        drawing.line(
            &[at(left, top + DROP), at(left + RIGHT - short, top + DROP)],
            self.line.clone(),
        );
        ends.last += if is_whole || matches!(last.point, HeadShape::Open(_)) {
            1.
        } else {
            0.
        };
        let cross = |x: f64, y: f64| at(width - x - CROSS_GAP / 2., y);
        match first.point {
            HeadShape::Cross => draw_cross(drawing, cross(ends.first, top), self.ink.cross.clone()),
            HeadShape::Filled(_) => self.draw_head(drawing, at(width, top), -1.),
            _ => {}
        }
        match last.point {
            HeadShape::None => {}
            HeadShape::Cross => draw_cross(
                drawing,
                cross(ends.last, top + DROP),
                self.ink.cross.clone(),
            ),
            HeadShape::Open(_) => self.draw_barbs(drawing, at(width - ends.last, top + DROP), -1.),
            HeadShape::Filled(_) => self.draw_head(drawing, at(width - ends.last, top + DROP), -1.),
        }
    }

    /// The distances of both ends from the right edge.
    fn round_left_ends(&self, drawing: &mut Drawing, depth: Depth) -> Ends {
        let (top, width) = (self.text_height(), self.width());
        let Config { first, last, .. } = self.config;
        let mut ends = place_left_ends(depth);
        if first.has_circle {
            self.draw_circle(drawing, width - ends.first + 1., top);
            ends.first += CIRCLE / 2. - CIRCLE_LINE;
            ends.first += if first.point == HeadShape::None {
                CIRCLE_LINE
            } else {
                0.
            };
        }
        if last.has_circle {
            self.draw_circle(drawing, width - ends.last + 2., top + DROP);
            ends.last += CIRCLE / 2. + CIRCLE_LINE;
        }
        let cross = CROSS_GAP
            + if depth.level > 0 {
                depth.level as f64 * STEP
            } else {
                CROSS_GAP
            };
        ends.first += if first.point == HeadShape::Cross {
            cross
        } else {
            0.
        };
        ends.last += if last.point == HeadShape::Cross {
            cross
        } else {
            0.
        };
        ends
    }
}

fn place_left_ends(Depth { level, shift }: Depth) -> Ends {
    let indent = level as f64 * STEP;
    let (first, last) = if shift < 0. {
        (0., if level > 0 { -indent } else { STEP })
    } else if shift > 0. {
        (
            if level > 1 { STEP - indent } else { 0. },
            if level == 1 { -STEP } else { 0. },
        )
    } else if level > 1 {
        (STEP - indent, STEP - indent)
    } else {
        (0., 0.)
    };
    Ends {
        first,
        last: 1. + last,
    }
}
