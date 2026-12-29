//! Lifelines and the boxes on them where participants are active.
//! Translated from PlantUML MIT sequencediagram/teoz/{MutingLine,LiveBoxes,LiveBoxesDrawer} and skin/rose/{ComponentRoseLine,ComponentRoseActiveLine}.
//! Copyright 2009-2024 Arnaud Roques.
use super::{
    lives::Step,
    model::Shades,
    parts::draw_end,
    spaces::{LEVEL, Space, Stage},
    studio::{Studio, area, at},
};
use crate::{
    draw,
    klimt::{Drawing, Paint},
    scene::{Brush, Stroke},
    style::Style,
};

pub(super) const WIDTH: f64 = 10.;

/// From one height to another.
type Rows = (f64, f64);

/// What happened to the lifelines, drawn around x = 0.
pub(super) struct LifeDrawing {
    pub line: Drawing,
    pub bars: Vec<Drawing>,
    pub ends: Vec<Drawing>,
}

struct Inks {
    line: Option<Stroke>,
    muted: Option<Stroke>,
    bar: Style,
    end: Option<Stroke>,
}

impl Inks {
    fn of(studio: &Studio<'_, '_>, marks: &[String]) -> Self {
        Self {
            line: draw::stroke(&studio.marked_style(&["lifeLine"], marks)),
            muted: draw::stroke(&studio.marked_style(&["lifeLine", "delay"], marks)),
            bar: studio.marked_style(&["activationBox"], marks),
            end: draw::stroke(&studio.style(&["lifeLine", "destroy"])),
        }
    }
}

/// Draws the life of the participant in `space` down to `bottom`; the delays are sorted.
pub(super) fn draw_life(
    (studio, marks): (&Studio<'_, '_>, &[String]),
    (stage, space): (&Stage<'_>, &Space),
    (delays, bottom): (&[Rows], f64),
) -> LifeDrawing {
    let inks = Inks::of(studio, marks);
    let mut line = Drawing::default();
    for range in space.find_ranges(bottom) {
        draw_line(&mut line, range, (&inks, delays));
    }
    let steps = space
        .lives
        .find_steps(&stage.history, (space.first_start(), bottom));
    let mut life = LifeDrawing {
        line,
        bars: Vec::new(),
        ends: Vec::new(),
    };
    let deepest = steps.iter().map(|step| step.level).max().unwrap_or(0);
    for level in 1..=deepest {
        draw_level(&mut life, (&steps, level), (&inks, delays));
    }
    let ends = steps.iter().filter(|step| step.level == 0 && step.is_end);
    life.ends
        .extend(ends.map(|step| draw_end(at(0., step.y), inks.end.clone())));
    life
}

/// A lifeline that is dotted while a delay passes.
fn draw_line(drawing: &mut Drawing, (start, end): Rows, (inks, delays): (&Inks, &[Rows])) {
    let mut piece = |(from, to): Rows, stroke: &Option<Stroke>| {
        if from != to {
            drawing.line(&[at(0., from), at(0., to)], stroke.clone());
        }
    };
    let mut y = start;
    for (from, to) in delays
        .iter()
        .filter(|(from, to)| *from >= start && *to <= end)
    {
        piece((y, *from), &inks.line);
        piece((*from, *to), &inks.muted);
        y = *to;
    }
    piece((y, end), &inks.line);
}

fn draw_level(
    life: &mut LifeDrawing,
    (steps, level): (&[Step], usize),
    (inks, delays): (&Inks, &[Rows]),
) {
    let x = (level - 1) as f64 * LEVEL;
    let mut open: Option<Step> = None;
    for (index, step) in steps.iter().enumerate() {
        let is_last = index + 1 == steps.len();
        match open {
            None if step.level == level => open = Some(*step),
            Some(start) if is_last || step.level < level => {
                let pieces = cut((start.y, step.y), delays);
                let bar = draw_bar(&pieces, (&inks.bar, start.shades));
                let mut moved = Drawing::default();
                moved.add(bar, at(x, 0.));
                life.bars.push(moved);
                if step.level > 0 && step.is_end {
                    life.ends.push(draw_end(at(x, step.y), inks.end.clone()));
                }
                open = None;
            }
            _ => {}
        }
    }
}

/// The parts of a range that no delay covers.
fn cut((start, end): Rows, delays: &[Rows]) -> Vec<Rows> {
    let mut start = start;
    let mut pieces = Vec::new();
    for (from, to) in delays {
        if (from - start).abs() < 0.001 {
            start = *to;
        } else if *from > end {
            break;
        } else if *from > start && *to < end {
            pieces.push((start, *from));
            start = *to;
        }
    }
    pieces.push((start, end));
    pieces
}

fn draw_bar(pieces: &[Rows], (style, shades): (&Style, Shades)) -> Drawing {
    let background = shades.fill.map_or_else(
        || style.background.clone(),
        |color| Brush::Solid(color.into()),
    );
    let line_color = shades.line.map_or(style.line_color, Into::into);
    // PlantUML forgets the style's thickness here.
    let paint = draw::paint(&Style {
        background,
        line_color,
        line_thickness: 1.,
        ..style.clone()
    });
    let mut drawing = Drawing::default();
    if let [(top, bottom)] = pieces {
        if bottom > top {
            drawing.rect(area(-WIDTH / 2., *top, WIDTH, bottom - top), 0., paint);
        }
        return drawing;
    }
    for (index, piece) in pieces.iter().enumerate() {
        if piece.1 > piece.0 {
            draw_open_piece(&mut drawing, *piece, &paint);
        }
        let edges = [
            (index == 0).then_some(piece.0),
            (index + 1 == pieces.len()).then_some(piece.1),
        ];
        for y in edges.into_iter().flatten().filter(|_| piece.1 > piece.0) {
            drawing.line(
                &[at(-WIDTH / 2., y), at(WIDTH / 2., y)],
                paint.stroke.clone(),
            );
        }
    }
    drawing
}

/// The sides of a box that goes on beyond a delay.
fn draw_open_piece(drawing: &mut Drawing, (top, bottom): Rows, paint: &Paint) {
    let edge = paint.fill.clone().zip(paint.stroke.clone());
    let edge = edge.map(|(brush, stroke)| Stroke { brush, ..stroke });
    let ground = Paint {
        fill: paint.fill.clone(),
        stroke: edge,
    };
    drawing.rect(area(-WIDTH / 2., top, WIDTH, bottom - top), 0., ground);
    for x in [-WIDTH / 2., WIDTH / 2.] {
        drawing.line(&[at(x, top), at(x, bottom)], paint.stroke.clone());
    }
}
