//! The drawings at both ends of a lifeline, one for each kind of participant.
//! Translated from PlantUML MIT skin/rose/ComponentRose{Participant,Actor,Boundary,Control,Entity,Queue,Database}, skin/Actor* and svek.
//! Copyright 2009-2024 Arnaud Roques.
use super::{
    model::{Kind, Participant},
    studio::{Studio, area, at, block_of, look_of_text, plain},
};
use crate::{
    RenderError, draw,
    klimt::{Drawing, Paint, TextBlock},
    scene::{Segment, Stroke},
    sketch::Point,
    style::{Style, setting::Shown},
    text::Label,
};
use std::f64::consts::SQRT_2;

const COPY_OFFSET: f64 = 4.;
const SPOT_RADIUS: f64 = 11.;
const SPOT_GAP: f64 = 6.;
/// On both sides of a text below a symbol.
const TEXT_SIDE: f64 = 3.;

/// Which end of the lifeline a drawing is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Position {
    Top,
    Bottom,
}

/// Both drawings of a participant, which have the same size.
#[derive(Clone, Debug)]
pub(super) struct Head {
    pub width: f64,
    pub height: f64,
    top: Drawing,
    bottom: Drawing,
}

impl Head {
    pub fn set(
        studio: &mut Studio<'_, '_>,
        participant: &Participant,
    ) -> Result<Self, RenderError> {
        let style = studio.marked_style(&[participant.kind.name()], &participant.stereotype.names);
        let style = match &participant.color {
            Some(color) => Style {
                background: color.clone(),
                ..style
            },
            None => style,
        };
        let text = set_name(studio, participant, &style)?;
        Ok(match participant.kind {
            Kind::Participant | Kind::Collections => Self::boxed(participant.kind, text, &style),
            Kind::Queue => Self::same(draw_queue(text, &draw::paint(&style))),
            kind => Self::with_symbol(draw_symbol(studio, kind, &style), text),
        })
    }

    pub fn drawing(&self, position: Position) -> &Drawing {
        match position {
            Position::Top => &self.top,
            Position::Bottom => &self.bottom,
        }
    }

    fn same(block: TextBlock) -> Self {
        Self {
            width: block.width,
            height: block.height,
            bottom: block.drawing.clone(),
            top: block.drawing,
        }
    }

    fn boxed(kind: Kind, text: TextBlock, style: &Style) -> Self {
        let (padding, margin) = (style.padding, style.margin);
        let offset = if kind == Kind::Collections {
            COPY_OFFSET
        } else {
            0.
        };
        let inner = text.width.max(style.minimum_width.unwrap_or(0.));
        let (width, height) = (
            inner + padding.left + padding.right,
            text.height + padding.top + padding.bottom,
        );
        let mut drawing = Drawing::default();
        let mut add_box = |x: f64, y: f64| {
            drawing.rect(
                area(margin.left + x, margin.top + y, width, height),
                style.round_corner,
                draw::paint(style),
            );
        };
        if kind == Kind::Collections {
            add_box(offset, 0.);
        }
        add_box(0., offset);
        let spare = crate::klimt::place_beside(style.align, inner - text.width);
        let corner = at(
            margin.left + padding.left + spare,
            margin.top + offset + padding.top,
        );
        drawing.add(text.drawing, corner);
        Self::same(TextBlock {
            drawing,
            width: width + margin.left + margin.right + style.shadowing + offset,
            height: height + margin.top + margin.bottom + style.shadowing + 1. + offset,
        })
    }

    fn with_symbol(symbol: TextBlock, text: TextBlock) -> Self {
        let text_width = text.width + 2. * TEXT_SIDE;
        let width = symbol.width.max(text_width);
        let (symbol_x, text_x) = ((width - symbol.width) / 2., (width - text_width) / 2.);
        let place = |symbol_y: f64, text_y: f64| {
            let mut drawing = Drawing::default();
            drawing.add(text.drawing.clone(), at(text_x, text_y));
            drawing.add(symbol.drawing.clone(), at(symbol_x, symbol_y));
            drawing
        };
        Self {
            width,
            height: symbol.height + text.height,
            top: place(0., symbol.height),
            bottom: place(text.height, 0.),
        }
    }
}

/// The name with its stereotypes above or below it, and a spot beside both.
fn set_name(
    studio: &mut Studio<'_, '_>,
    participant: &Participant,
    style: &Style,
) -> Result<TextBlock, RenderError> {
    let label = match studio.context.parameter("sequenceparticipant") {
        Some(value) if value.eq_ignore_ascii_case("underline") => underline(&participant.label),
        _ => participant.label.clone(),
    };
    let name = studio.text(&label, look_of_text(style))?;
    let marks = &participant.stereotype;
    let is_plain = marks.names.is_empty() && marks.spot.is_none();
    if is_plain || style.show_stereotype == Shown::No || studio.context.hides("stereotype") {
        return Ok(stretch(&name, style));
    }
    let name = stretch(&name, style);
    let marked = set_marks(studio, participant, style)?;
    let is_last = studio
        .context
        .parameter("stereotypeposition")
        .is_some_and(|place| place.eq_ignore_ascii_case("bottom"));
    let text = match (marks.names.is_empty(), is_last) {
        (true, _) => name,
        (_, false) => marked.above(name, style.align),
        (_, true) => name.above(marked, style.align),
    };
    match marks.spot {
        Some(spot) => add_spot(studio, (spot, style), text),
        None => Ok(text),
    }
}

/// The name with rules that reach the edges of the box around it.
fn stretch(name: &Label, style: &Style) -> TextBlock {
    let spare = style.minimum_width.unwrap_or(0.) - name.width;
    let left = crate::klimt::place_beside(style.align, spare.max(0.));
    block_of(&name.stretched(
        style.padding.left + left,
        style.padding.right + spare.max(0.) - left,
    ))
}

fn underline(text: &str) -> String {
    let lines: Vec<_> = text
        .split('\n')
        .map(|line| format!("<u>{line}</u>"))
        .collect();
    lines.join("\n")
}

fn set_marks(
    studio: &mut Studio<'_, '_>,
    participant: &Participant,
    style: &Style,
) -> Result<TextBlock, RenderError> {
    let marks = &participant.stereotype.names;
    let own = studio.marked_style(&[participant.kind.name(), "stereotype"], marks);
    let quotes = find_guillemets(studio);
    let lines: Vec<_> = marks.iter().map(|name| quote(name, &quotes)).collect();
    let look = look_of_text(&own).on(style.align);
    Ok(block_of(&studio.text(&lines.join("\n"), look)?))
}

/// Puts a name between guillemets, which take the place of one space on each side.
fn quote(name: &str, quotes: &Quotes) -> String {
    match quotes {
        // The brackets are escaped, as they are no markup here.
        Quotes::Brackets => format!("~<~<{name}>>"),
        Quotes::Pair(open, close) => {
            let name = name.strip_prefix(' ').unwrap_or(name);
            let name = name.strip_suffix(' ').unwrap_or(name);
            format!("{open}{name}{close}")
        }
    }
}

/// What stands around stereotypes.
enum Quotes {
    Brackets,
    Pair(String, String),
}

fn find_guillemets(studio: &Studio<'_, '_>) -> Quotes {
    let pair = |open: &str, close: &str| Quotes::Pair(open.to_owned(), close.to_owned());
    match studio.context.parameter("guillemet") {
        Some(value) if value.eq_ignore_ascii_case("false") || value == "<< >>" => Quotes::Brackets,
        Some(value) if value.eq_ignore_ascii_case("none") => pair("", ""),
        Some(value) => value
            .split_once(' ')
            .map_or_else(|| pair("«", "»"), |(open, close)| pair(open, close)),
        None => pair("«", "»"),
    }
}

fn add_spot(
    studio: &mut Studio<'_, '_>,
    ((letter, color), style): ((char, crate::style::Color), &Style),
    text: TextBlock,
) -> Result<TextBlock, RenderError> {
    let font = crate::style::Font {
        family: crate::creole::MONOSPACED.into(),
        size: 17,
        weight: 700,
        color: crate::style::Color(0),
        ..Default::default()
    };
    let letter = studio.typeset(&letter.to_string(), crate::text::Look::tight(font))?;
    let mut drawing = Drawing::default();
    drawing.circle(
        at(SPOT_RADIUS, SPOT_RADIUS),
        SPOT_RADIUS,
        draw::solid(color.into()).with_stroke(Stroke::solid(style.line_color, 1.)),
    );
    drawing.text(
        at(
            SPOT_RADIUS - letter.width / 2.,
            SPOT_RADIUS - letter.height / 2.,
        ),
        &letter,
    );
    let left = 2. * SPOT_RADIUS + SPOT_GAP;
    let (width, height) = (left + text.width, text.height.max(2. * SPOT_RADIUS));
    drawing.add(text.drawing, at(left, 0.));
    Ok(TextBlock {
        drawing,
        width,
        height,
    })
}

fn draw_symbol(studio: &Studio<'_, '_>, kind: Kind, style: &Style) -> TextBlock {
    let paint = draw::paint(style);
    match kind {
        Kind::Boundary => draw_boundary(&paint),
        Kind::Control => draw_control(&paint),
        Kind::Entity => draw_entity(&paint),
        Kind::Database => draw_cylinder(&paint),
        _ => match studio.context.parameter("actorstyle") {
            Some(name) if name.eq_ignore_ascii_case("awesome") => {
                draw_bust(&paint, style.line_thickness)
            }
            Some(name) if name.eq_ignore_ascii_case("hollow") => draw_hollow_man(&paint, style),
            _ => draw_stickman(&paint, style),
        },
    }
}

fn outline(paint: &Paint) -> Paint {
    Paint {
        fill: None,
        ..paint.clone()
    }
}

/// Separate strokes; each list starts with a jump.
fn strokes(lines: &[&[Point]]) -> Vec<Segment> {
    let line = |points: &&[Point]| {
        let points: Vec<_> = points.to_vec();
        points
            .into_iter()
            .enumerate()
            .map(|(index, point)| match index {
                0 => Segment::MoveTo(point),
                _ => Segment::LineTo(point),
            })
    };
    lines.iter().flat_map(line).collect()
}

pub(super) fn curve(control1: Point, control2: Point, to: Point) -> Segment {
    Segment::CubicTo {
        control1,
        control2,
        to,
    }
}

fn draw_stickman(paint: &Paint, style: &Style) -> TextBlock {
    let line = style.line_thickness;
    let limb = |x: f64, y: f64| at(13. + line + x, 16. + line + y);
    let mut block = TextBlock::empty(26. + 2. * line, 58. + 2. * line + style.shadowing + 1.);
    block
        .drawing
        .circle(at(13. + line, 8. + line), 8., paint.clone());
    let limbs = strokes(&[
        &[limb(0., 0.), limb(0., 27.)],
        &[limb(-13., 8.), limb(13., 8.)],
        &[limb(0., 27.), limb(-13., 42.)],
        &[limb(0., 27.), limb(13., 42.)],
    ]);
    block.drawing.path(limbs, outline(paint));
    block
}

fn draw_hollow_man(paint: &Paint, style: &Style) -> TextBlock {
    const HEAD: f64 = 9.;
    const WIDTH: f64 = 25.;
    const HEIGHT: f64 = 21.;
    const ARM: f64 = 5.;
    const BODY: f64 = 6.;
    let line = style.line_thickness;
    let center = WIDTH / 2. + line;
    let leg = BODY * SQRT_2;
    let hip = HEIGHT - (WIDTH + leg - BODY) / 2.;
    let half = [
        (WIDTH / 2., 0.),
        (WIDTH / 2., ARM),
        (BODY / 2., ARM),
        (BODY / 2., hip),
        (WIDTH / 2., HEIGHT - leg / 2.),
        (WIDTH / 2. - leg / 2., HEIGHT),
    ];
    let point = |x: f64, y: f64| at(center + x, HEAD + line + 2. + y);
    let left = half.iter().map(|(x, y)| point(-x, *y));
    let right = half.iter().rev().map(|(x, y)| point(*x, *y));
    let crotch = point(0., HEIGHT - (WIDTH / 2. - leg / 2.));
    let outline: Vec<_> = left
        .chain([crotch])
        .chain(right)
        .chain([point(-WIDTH / 2., 0.)])
        .collect();
    let mut block = TextBlock::empty(
        WIDTH + 2. * line,
        HEAD + 2. + HEIGHT + 2. * line + style.shadowing,
    );
    block
        .drawing
        .circle(at(center, HEAD / 2. + line), HEAD / 2., paint.clone());
    let segments = strokes(&[&outline])
        .into_iter()
        .chain([Segment::Close])
        .collect();
    block.drawing.path(segments, paint.clone());
    block
}

fn draw_bust(paint: &Paint, line: f64) -> TextBlock {
    let point = |x: f64, y: f64| at(27. + line + x, 32. + line + y);
    let bend = |a: (f64, f64), b: (f64, f64), c: (f64, f64)| {
        curve(point(a.0, a.1), point(b.0, b.1), point(c.0, c.1))
    };
    let shoulders = vec![
        Segment::MoveTo(point(0., 4.)),
        bend((4., 4.), (7., 4.), (11., 0.)),
        bend((19., 0.), (27., 8.), (27., 16.)),
        Segment::LineTo(point(27., 20.)),
        bend((27., 24.), (23., 28.), (19., 28.)),
        Segment::LineTo(point(-19., 28.)),
        bend((-23., 28.), (-27., 24.), (-27., 20.)),
        Segment::LineTo(point(-27., 16.)),
        bend((-27., 8.), (-19., 0.), (-11., 0.)),
        bend((-7., 4.), (-4., 4.), (0., 4.)),
        Segment::Close,
    ];
    let mut block = TextBlock::empty(54. + 2. * line, 60. + 2. * line);
    block
        .drawing
        .circle(at(27. + line, 16. + line), 16., paint.clone());
    block.drawing.path(shoulders, paint.clone());
    block
}

fn draw_boundary(paint: &Paint) -> TextBlock {
    let mut block = TextBlock::empty(49., 32.);
    let lines = strokes(&[&[at(4., 4.), at(4., 28.)], &[at(4., 16.), at(21., 16.)]]);
    block.drawing.path(lines, outline(paint));
    block.drawing.circle(at(33., 16.), 12., paint.clone());
    block
}

fn draw_control(paint: &Paint) -> TextBlock {
    let mut block = TextBlock::empty(32., 32.);
    block.drawing.circle(at(16., 16.), 12., paint.clone());
    let tip = Paint {
        fill: paint
            .stroke
            .as_ref()
            .map(|stroke: &Stroke| stroke.brush.clone()),
        stroke: plain(&paint.stroke, 1.),
    };
    let corners =
        [(0., 0.), (6., -5.), (4., 0.), (6., 5.), (0., 0.)].map(|(x, y)| at(12. + x, 4. + y));
    block.drawing.polygon(&corners, tip);
    block
}

fn draw_entity(paint: &Paint) -> TextBlock {
    let mut block = TextBlock::empty(32., 32.);
    block.drawing.circle(at(16., 16.), 12., paint.clone());
    block
        .drawing
        .line(&[at(4., 30.), at(28., 30.)], paint.stroke.clone());
    block
}

fn draw_cylinder(paint: &Paint) -> TextBlock {
    let (width, height) = (36., 46.);
    let half = width / 2.;
    let mut block = TextBlock::empty(width, height);
    let body = vec![
        Segment::MoveTo(at(0., 10.)),
        curve(at(0., 0.), at(half, 0.), at(half, 0.)),
        curve(at(half, 0.), at(width, 0.), at(width, 10.)),
        Segment::LineTo(at(width, height - 10.)),
        curve(at(width, height), at(half, height), at(half, height)),
        curve(at(half, height), at(0., height), at(0., height - 10.)),
        Segment::LineTo(at(0., 10.)),
    ];
    let rim = vec![
        Segment::MoveTo(at(0., 10.)),
        curve(at(0., 20.), at(half, 20.), at(half, 20.)),
        curve(at(half, 20.), at(width, 20.), at(width, 10.)),
    ];
    block.drawing.path(body, paint.clone());
    block.drawing.path(rim, outline(paint));
    block.drawing.space(area(width, height, 10., 10.));
    block
}

fn draw_queue(text: TextBlock, paint: &Paint) -> TextBlock {
    const CAP: f64 = 5.;
    let (width, height) = (text.width + 20., text.height + 10.);
    let (middle, right) = (height / 2., width - CAP);
    let mut block = TextBlock::empty(width, height);
    let body = vec![
        Segment::MoveTo(at(CAP, 0.)),
        Segment::LineTo(at(right, 0.)),
        curve(at(width, 0.), at(width, middle), at(width, middle)),
        curve(at(width, middle), at(width, height), at(right, height)),
        Segment::LineTo(at(CAP, height)),
        curve(at(0., height), at(0., middle), at(0., middle)),
        curve(at(0., middle), at(0., 0.), at(CAP, 0.)),
    ];
    let inner = right - CAP;
    let rim = vec![
        Segment::MoveTo(at(right, 0.)),
        curve(at(inner, 0.), at(inner, middle), at(inner, middle)),
        curve(at(inner, middle), at(inner, height), at(right, height)),
    ];
    block.drawing.path(body, paint.clone());
    block.drawing.path(rim, outline(paint));
    block.drawing.add(text.drawing, at(CAP, CAP));
    block
}
