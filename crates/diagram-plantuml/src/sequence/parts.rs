//! Notes, frames, dividers and the other parts that no lifeline or arrow draws.
//! Translated from PlantUML MIT skin/rose/ComponentRose{Note,NoteBox,NoteHexagonal,GroupingHeader,GroupingElse,Reference,Divider,DelayText,Destroy,Englober}.
//! Copyright 2009-2024 Arnaud Roques.
use super::{
    model::{BoxGroup, Frame, Note, NoteShape, Place, Reference},
    sections::{Sections, Span},
    studio::{Studio, area, at, block_of, dashed, look_of_text, no_label, plain},
};
use crate::{
    RenderError, draw,
    klimt::{Drawing, Paint, TextBlock},
    scene::{Brush, Segment, Stroke},
    sketch::Rect,
    style::{Alignment, Style, setting::Edges},
    text::Label,
};

const FOLD: f64 = 10.;
const NOTE_MARGIN: f64 = 5.;
/// The slanted corner of the tab of a frame.
const TAB_CUT: f64 = 10.;
pub(super) const CROSS: f64 = 18.;

/// A sheet, box or hexagon with a text.
#[derive(Clone, Debug)]
pub(super) struct NotePart {
    pub link: Option<String>,
    shape: NoteShape,
    text: Sections,
    side: Option<Alignment>,
    padding: Edges,
    paint: Paint,
    corner: f64,
    pub width: f64,
    pub height: f64,
}

impl NotePart {
    pub fn set(studio: &mut Studio<'_, '_>, note: &Note) -> Result<Self, RenderError> {
        let names: &[&str] = match note.shape {
            NoteShape::Folded => &["note"],
            NoteShape::Hexagon => &["note", "hnote"],
            NoteShape::Rectangle => &["note", "rnote"],
        };
        let style = studio.marked_style(names, &note.stereotype.names);
        let text = match note.shape {
            NoteShape::Folded => Sections::cut(studio, &note.text, &style)?,
            _ => Sections::whole(studio, &note.text, &style)?,
        };
        let side = studio.habits.note_side;
        let (padding, side) = match (note.shape, note.place) {
            (NoteShape::Folded, Place::OverSeveral(..) | Place::Across) => {
                let left = if side == Some(Alignment::Center) {
                    15.
                } else {
                    6.
                };
                (pad(5., (15., left)), side.or(Some(Alignment::Center)))
            }
            (NoteShape::Folded, _) if side == Some(Alignment::Center) => {
                (pad(5., (15., 15.)), side)
            }
            (NoteShape::Folded, _) => (pad(5., (15., 6.)), side),
            (NoteShape::Hexagon, _) => (pad(4., (12., 12.)), None),
            (NoteShape::Rectangle, _) => (pad(4., (4., 4.)), None),
        };
        let shadow = if note.shape == NoteShape::Folded {
            style.shadowing
        } else {
            0.
        };
        Ok(Self {
            link: note.link.clone().or_else(|| text.link()),
            shape: note.shape,
            paint: draw::filled(draw::paint(&style), note.color.clone()),
            corner: style.round_corner,
            width: text.width + padding.left + padding.right + 2. * NOTE_MARGIN + shadow,
            height: text.height + padding.top + padding.bottom + 2. * NOTE_MARGIN + shadow,
            text,
            side,
            padding,
        })
    }

    /// The same note as a sheet, whatever its shape was.
    pub fn as_sheet(note: &Note) -> Note {
        Note {
            shape: NoteShape::Folded,
            ..note.clone()
        }
    }

    /// The note stretched to `width`.
    pub fn draw(&self, width: f64) -> Drawing {
        let spare = width - self.width;
        let padding = self.padding;
        let text_width = self.text.width + padding.left + padding.right;
        let inner = if spare > 0. {
            width - 2. * NOTE_MARGIN
        } else {
            text_width
        }
        .trunc();
        let height = (self.text.height + padding.top + padding.bottom).trunc();
        let mut drawing = Drawing::default();
        self.draw_paper(&mut drawing, (inner, height));
        let x = match self.side {
            Some(Alignment::Left) => padding.left,
            Some(Alignment::Right) => width - text_width,
            _ => padding.left + spare / 2.,
        };
        let span = match self.shape {
            NoteShape::Folded => Span {
                left: -x,
                right: text_width - x,
            },
            _ => Span {
                left: -padding.left,
                right: self.text.width + padding.right,
            },
        };
        drawing.add(self.text.draw(span), at(x, padding.top));
        let mut whole = Drawing::default();
        whole.add(drawing, at(NOTE_MARGIN, NOTE_MARGIN));
        whole
    }

    fn draw_paper(&self, drawing: &mut Drawing, (width, height): (f64, f64)) {
        match self.shape {
            NoteShape::Folded => draw_sheet(drawing, (width, height), (self.corner, &self.paint)),
            NoteShape::Rectangle => {
                drawing.rect(area(0., 0., width, height), self.corner, self.paint.clone())
            }
            NoteShape::Hexagon => {
                let middle = (height / 2.).trunc();
                let corners = [
                    at(10., 0.),
                    at(width - 10., 0.),
                    at(width, middle),
                    at(width - 10., height),
                    at(10., height),
                    at(0., middle),
                    at(10., 0.),
                ];
                drawing.polygon(&corners, self.paint.clone());
            }
        }
    }
}

const fn pad(down: f64, (right, left): (f64, f64)) -> Edges {
    Edges {
        top: down,
        right,
        bottom: down,
        left,
    }
}

/// Straight lines through `points`.
fn trace(points: &[(f64, f64)]) -> Vec<Segment> {
    let segment = |(index, (x, y)): (usize, &(f64, f64))| match index {
        0 => Segment::MoveTo(at(*x, *y)),
        _ => Segment::LineTo(at(*x, *y)),
    };
    points.iter().enumerate().map(segment).collect()
}

/// A quarter of a circle or less, as arcs are turned into curves.
fn arc(from: (f64, f64), corner: (f64, f64), to: (f64, f64)) -> Segment {
    const BEND: f64 = 0.552_284_749_830_793_6;
    let toward = |start: (f64, f64)| {
        at(
            start.0 + (corner.0 - start.0) * BEND,
            start.1 + (corner.1 - start.1) * BEND,
        )
    };
    Segment::CubicTo {
        control1: toward(from),
        control2: toward(to),
        to: at(to.0, to.1),
    }
}

/// `Opale`: a sheet with a folded corner.
fn draw_sheet(drawing: &mut Drawing, (width, height): (f64, f64), (corner, paint): (f64, &Paint)) {
    let round = corner / 2.;
    let fold = width - FOLD;
    let paper = if round == 0. {
        trace(&[
            (0., 0.),
            (0., height),
            (width, height),
            (width, FOLD),
            (fold, 0.),
            (0., 0.),
        ])
    } else {
        [
            trace(&[(0., round), (0., height - round)]),
            vec![
                arc((0., height - round), (0., height), (round, height)),
                Segment::LineTo(at(width - round, height)),
            ],
            vec![arc(
                (width - round, height),
                (width, height),
                (width, height - round),
            )],
            vec![
                Segment::LineTo(at(width, FOLD)),
                Segment::LineTo(at(fold, 0.)),
                Segment::LineTo(at(round, 0.)),
            ],
            vec![arc((round, 0.), (0., 0.), (0., round))],
        ]
        .concat()
    };
    drawing.path(paper, paint.clone());
    let ear = if round == 0. {
        trace(&[(fold, 0.), (fold, FOLD), (width, FOLD), (fold, 0.)])
    } else {
        let start = trace(&[(fold, 0.), (fold, FOLD - round / 2.)]);
        let end = trace(&[(width, FOLD), (fold, 0.)]).split_off(1);
        let bend = arc(
            (fold, FOLD - round / 2.),
            (fold, FOLD),
            (fold + round / 2., FOLD),
        );
        [start, vec![bend, Segment::LineTo(at(width, FOLD))], end].concat()
    };
    drawing.path(ear, paint.clone());
}

/// A rectangle that is round at the top, at the bottom or at both.
pub(super) fn draw_rounded(
    drawing: &mut Drawing,
    bounds: Rect,
    (corner, ends, paint): (f64, (bool, bool), Paint),
) {
    let round = corner / 2.;
    let (width, height) = (bounds.width, bounds.height);
    let outline = match ends {
        _ if round == 0. => return drawing.rect(bounds, 0., paint),
        (true, true) => return drawing.rect(bounds, corner, paint),
        (false, false) => return drawing.rect(bounds, 0., paint),
        (true, false) => [
            trace(&[(round, 0.), (width - round, 0.)]),
            vec![
                arc((width - round, 0.), (width, 0.), (width, round)),
                Segment::LineTo(at(width, height)),
            ],
            vec![
                Segment::LineTo(at(0., height)),
                Segment::LineTo(at(0., round)),
            ],
            vec![arc((0., round), (0., 0.), (round, 0.))],
        ],
        (false, true) => [
            trace(&[(0., 0.), (width, 0.), (width, height - round)]),
            vec![arc(
                (width, height - round),
                (width, height),
                (width - round, height),
            )],
            vec![
                Segment::LineTo(at(round, height)),
                arc((round, height), (0., height), (0., height - round)),
            ],
            vec![Segment::LineTo(at(0., 0.))],
        ],
    };
    let mut piece = Drawing::default();
    piece.path(outline.concat(), paint);
    drawing.add(piece, at(bounds.x, bounds.y));
}

/// The head of a group.
#[derive(Clone, Debug)]
pub(super) struct GroupPart {
    title: Label,
    comment: Label,
    tab: Paint,
    line: Option<Stroke>,
    pub fill: Option<Brush>,
    pub corner: f64,
    /// Reaches from edge to edge of the diagram.
    pub is_partition: bool,
    pub width: f64,
    pub height: f64,
}

impl GroupPart {
    pub fn set(studio: &mut Studio<'_, '_>, frame: &Frame) -> Result<Self, RenderError> {
        let style = studio.style(&["group"]);
        let header = studio.style(&["groupHeader"]);
        let nested = studio.style(&["group", "header"]);
        let header = merge_header(header, (&style, nested));
        let title = match frame.title.is_empty() {
            true => studio.text(&frame.comment, look_of_text(&header))?,
            false => studio.text(&frame.title, look_of_text(&header))?,
        };
        let comment = match frame.comment.is_empty() || frame.title.is_empty() {
            true => no_label(),
            false => set_comment(studio, &frame.comment, &style)?,
        };
        let extra = if comment.lines.is_empty() {
            0.
        } else {
            15. + comment.width
        };
        Ok(Self {
            width: title.width + 45. + extra,
            height: title.height + 2. + (comment.height - 15.).max(0.),
            tab: draw::filled(draw::paint(&header), frame.header.clone()),
            line: draw::stroke(&style),
            fill: choose_fill(frame, &style),
            corner: style.round_corner,
            is_partition: false,
            title,
            comment,
        })
    }

    pub fn set_partition(studio: &mut Studio<'_, '_>, frame: &Frame) -> Result<Self, RenderError> {
        let style = studio.style(&["partition"]);
        let header = studio.style(&["partition", "header"]);
        let title = studio.text(&frame.title, look_of_text(&header).on(Alignment::Left))?;
        Ok(Self {
            width: title.width,
            height: title.height + 8.,
            tab: Paint::default(),
            line: draw::stroke(&style),
            fill: choose_fill(frame, &style),
            corner: style.round_corner,
            is_partition: true,
            title,
            comment: no_label(),
        })
    }

    pub fn draw(&self, (width, height): (f64, f64)) -> Drawing {
        let mut drawing = Drawing::default();
        let border = Paint {
            fill: None,
            stroke: self.line.clone(),
        };
        if self.is_partition {
            put(
                &mut drawing,
                &self.title,
                ((width - self.title.width) / 2., 4.),
            );
            drawing.rect(area(0., 0., width, height), self.corner, border);
            return drawing;
        }
        let tab = (self.title.width + 45., self.title.height + 2.);
        drawing.path(trace_tab(tab, self.corner), self.tab.clone());
        drawing.rect(area(0., 0., width, height), self.corner, border);
        put(&mut drawing, &self.title, (15., 1.));
        put(&mut drawing, &self.comment, (15. + tab.0, 2.));
        drawing
    }
}

fn put(drawing: &mut Drawing, label: &Label, (x, y): (f64, f64)) {
    if !label.lines.is_empty() {
        drawing.text(at(x, y), label);
    }
}

fn choose_fill(frame: &Frame, style: &Style) -> Option<Brush> {
    draw::visible(
        frame
            .background
            .clone()
            .unwrap_or_else(|| style.background.clone()),
    )
}

/// The header with what the nested style changes about the style around it.
fn merge_header(header: Style, (outer, nested): (&Style, Style)) -> Style {
    fn pick<T: PartialEq + Clone>(outer: &T, nested: T, header: T) -> T {
        if nested == *outer { header } else { nested }
    }
    Style {
        background: pick(&outer.background, nested.background, header.background),
        line_color: pick(&outer.line_color, nested.line_color, header.line_color),
        line_thickness: pick(
            &outer.line_thickness,
            nested.line_thickness,
            header.line_thickness,
        ),
        font: pick(&outer.font, nested.font, header.font),
        ..header
    }
}

fn set_comment(
    studio: &mut Studio<'_, '_>,
    comment: &str,
    style: &Style,
) -> Result<Label, RenderError> {
    studio.text(
        &format!("~[{comment}]"),
        look_of_text(style).on(Alignment::Left),
    )
}

/// The corner of a frame that has its title.
fn trace_tab((width, height): (f64, f64), corner: f64) -> Vec<Segment> {
    let round = corner / 2.;
    let end = [
        (width, 0.),
        (width, height - TAB_CUT),
        (width - TAB_CUT, height),
        (0., height),
        (0., round),
    ];
    let start = [(round, 0.)];
    let points: Vec<_> = start.into_iter().chain(end).collect();
    let mut segments = trace(&points);
    if round > 0. {
        segments.push(arc((0., round), (0., 0.), (round, 0.)));
    }
    segments
}

/// The line between two rows of a frame.
#[derive(Clone, Debug)]
pub(super) struct ElsePart {
    comment: Label,
    line: Option<Stroke>,
    pub fill: Option<Brush>,
    pub width: f64,
    pub height: f64,
}

impl ElsePart {
    pub fn set(studio: &mut Studio<'_, '_>, frame: &Frame) -> Result<Self, RenderError> {
        let style = studio.style(&["group"]);
        let comment = match frame.comment.is_empty() {
            true => no_label(),
            false => set_comment(studio, &frame.comment, &style)?,
        };
        Ok(Self {
            width: comment.width + 10.,
            height: comment.height + 6.,
            line: dashed(&draw::stroke(&style), 1.),
            fill: frame.background.clone(),
            comment,
        })
    }

    pub fn draw(&self, width: f64) -> Drawing {
        let mut drawing = Drawing::default();
        drawing.line(&[at(0., 1.), at(width, 1.)], self.line.clone());
        put(&mut drawing, &self.comment, (5., 3.));
        drawing
    }
}

/// `ref over`: a frame around a text.
#[derive(Clone, Debug)]
pub(super) struct ReferencePart {
    title: Label,
    label: Label,
    tab: Paint,
    paint: Paint,
    corner: f64,
    shadow: f64,
    side: Alignment,
    pub link: Option<String>,
    pub width: f64,
    pub height: f64,
}

impl ReferencePart {
    const SIDE: f64 = 2.;
    const PADDING: f64 = 4.;
    const FOOT: f64 = 5.;

    pub fn set(studio: &mut Studio<'_, '_>, reference: &Reference) -> Result<Self, RenderError> {
        let style = studio.style(&["reference"]);
        let header = studio.style(&["referenceHeader"]);
        let nested = studio.style(&["reference", "header"]);
        let header = merge_header(header, (&style, nested));
        let title = studio.text("ref", look_of_text(&header).on(Alignment::Left))?;
        let label = studio.text(&reference.text, look_of_text(&style))?;
        let widest = (label.width + 2. * Self::PADDING).max(title.width + 45.);
        Ok(Self {
            width: widest + 2. * Self::SIDE + style.shadowing,
            height: label.height + 2. * Self::PADDING + title.height + 2. + Self::FOOT,
            tab: draw::filled(draw::paint(&header), reference.header.clone()),
            paint: draw::filled(draw::paint(&style), reference.background.clone()),
            corner: style.round_corner,
            shadow: style.shadowing,
            side: style.align,
            link: reference.link.clone().or_else(|| label.link()),
            title,
            label,
        })
    }

    pub fn draw(&self, width: f64) -> Drawing {
        let mut drawing = Drawing::default();
        let tab = (
            (self.title.width + 45.).trunc(),
            (self.title.height + 2.).trunc(),
        );
        let bounds = area(
            Self::SIDE,
            0.,
            width - 2. * Self::SIDE - self.shadow,
            self.height - Self::FOOT,
        );
        drawing.rect(bounds, self.corner, self.paint.clone());
        let mut corner = Drawing::default();
        corner.path(trace_tab(tab, self.corner), self.tab.clone());
        drawing.add(corner, at(Self::SIDE, 0.));
        put(&mut drawing, &self.title, (15., 2.));
        let x = match self.side {
            Alignment::Center => (width - self.label.width) / 2.,
            Alignment::Right => width - self.label.width - Self::PADDING - Self::SIDE,
            Alignment::Left => Self::PADDING + Self::SIDE,
        };
        put(&mut drawing, &self.label, (x, Self::PADDING + tab.1));
        drawing
    }
}

/// `== title ==`
#[derive(Clone, Debug)]
pub(super) struct DividerPart {
    label: Label,
    is_empty: bool,
    paint: Paint,
    corner: f64,
    pub width: f64,
    pub height: f64,
}

impl DividerPart {
    const PADDING: f64 = 4.;

    pub fn set(studio: &mut Studio<'_, '_>, title: &str) -> Result<Self, RenderError> {
        let style = studio.style(&["separator"]);
        let label = studio.text(title, look_of_text(&style))?;
        Ok(Self {
            is_empty: title.is_empty(),
            paint: draw::paint(&style),
            corner: style.round_corner,
            width: label.width + 2. * Self::PADDING + 30.,
            height: label.height + 2. * Self::PADDING + 20.,
            label,
        })
    }

    pub fn draw(&self, width: f64) -> Drawing {
        const INDENT: f64 = 6.;
        let mut drawing = Drawing::default();
        self.draw_rails(&mut drawing, width);
        if self.is_empty {
            return drawing;
        }
        let text = (
            self.label.width + 2. * Self::PADDING,
            self.label.height + 2. * Self::PADDING,
        );
        let (x, y) = ((width - text.0 - INDENT) / 2., (self.height - text.1) / 2.);
        drawing.rect(
            area(x, y, text.0 + INDENT, text.1),
            self.corner,
            self.paint.clone(),
        );
        put(&mut drawing, &self.label, (x + INDENT, y + Self::PADDING));
        drawing
    }

    fn draw_rails(&self, drawing: &mut Drawing, width: f64) {
        let y = self.height / 2.;
        let ground = self.paint.fill.clone();
        let edge = ground.clone().map(|brush| Stroke {
            brush,
            width: 1.,
            dash: Vec::new(),
        });
        drawing.rect(
            area(0., y - 1., width, 3.),
            self.corner,
            Paint {
                fill: ground,
                stroke: edge,
            },
        );
        let thickness = self.paint.stroke.as_ref().map_or(0., |stroke| stroke.width) / 2.;
        for y in [y - 1., y + 2.] {
            drawing.line(
                &[at(0., y), at(width, y)],
                plain(&self.paint.stroke, thickness),
            );
        }
    }
}

/// `...text...`
pub(super) fn set_delay(studio: &mut Studio<'_, '_>, text: &str) -> Result<TextBlock, RenderError> {
    let style = studio.style(&["delay"]);
    let label = block_of(&studio.text(text, look_of_text(&style))?);
    let mut block = TextBlock::empty(label.width, label.height + 8. + 20.);
    let y = (block.height - label.height - 8.) / 2.;
    block.drawing.add(label.drawing, at(0., y + 4.));
    Ok(block)
}

/// The end of a life, around `at`.
pub(super) fn draw_end(center: crate::sketch::Point, stroke: Option<Stroke>) -> Drawing {
    let half = CROSS / 2.;
    let (left, right) = (center.x - half, center.x + half);
    let (top, bottom) = (center.y - half, center.y + half);
    let mut drawing = Drawing::default();
    drawing.line(&[at(left, top), at(right, bottom)], stroke.clone());
    drawing.line(&[at(left, bottom), at(right, top)], stroke);
    drawing
}

/// The title of a box around participants.
#[derive(Clone, Debug)]
pub(super) struct BoxPart {
    label: Label,
    paint: Paint,
    corner: f64,
    pub width: f64,
    pub height: f64,
}

impl BoxPart {
    pub fn set(studio: &mut Studio<'_, '_>, group: &BoxGroup) -> Result<Self, RenderError> {
        let style = studio.marked_style(&["box"], &group.stereotype.names);
        let label = studio.text(&group.title, look_of_text(&style))?;
        Ok(Self {
            width: label.width + 6.,
            height: label.height + 2. + 3.,
            paint: draw::filled(draw::paint(&style), group.color.clone()),
            corner: style.round_corner,
            label,
        })
    }

    pub fn draw(&self, (width, height): (f64, f64)) -> Drawing {
        let mut drawing = Drawing::default();
        drawing.rect(area(0., 0., width, height), self.corner, self.paint.clone());
        put(
            &mut drawing,
            &self.label,
            ((width - self.label.width) / 2., 0.),
        );
        drawing
    }
}
