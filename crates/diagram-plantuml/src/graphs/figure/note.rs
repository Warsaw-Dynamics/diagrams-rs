//! Notes with a folded corner and, beside one element, a spike that points at it.
//! Geometry follows PlantUML MIT Opale and EntityImageNote. Copyright 2009-2024 Arnaud Roques.
use super::{Artist, Drawn, Figure};
use crate::{
    graphs::{
        block::{Bend, Block, arc, go, path, rect, to},
        body::Content,
        look::{Dress, paint},
        model::{Entity, MemberNote},
        syntax::Side,
        typeset::Manner,
    },
    scene::{Segment, Shape},
    style::{Alignment, sheet::Style},
};

const FOLD: f64 = 10.;
const HALF_SPIKE: f64 = 4.;

/// Below each note on a member.
pub(in crate::graphs) const TIP_GAP: f64 = 10.;

/// The text of a note with its margins, still without paper.
#[derive(Clone, Debug)]
pub(in crate::graphs) struct Sheet {
    pub text: Block,
    pub style: Style,
}

/// Points from a side of the note to something outside it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::graphs) struct Spike {
    pub side: Side,
    /// Where on that side it starts.
    pub root: f64,
    pub tip: (f64, f64),
}

impl Artist<'_, '_> {
    pub(super) fn draw_floating_note(&mut self, entity: &Entity) -> Drawn<Figure> {
        let (text, style) = self.set_note(&entity.body, entity)?;
        Ok(Figure::boxed(draw_plain_note(text, &style)))
    }

    /// The text of a note with its margins, and the style of its paper.
    fn set_note(&mut self, lines: &[String], entity: &Entity) -> Drawn<(Block, Style)> {
        let style = self.note_style(entity);
        let text = self.typesetter.set_body(
            &lines.join("\n"),
            (&Manner::of(&style), &style),
            Content::Text,
        )?;
        Ok((text.framed([5., 15., 5., 6.]), style))
    }

    pub fn note_style(&self, entity: &Entity) -> Style {
        let style =
            Dress::read(&entity.colors, &entity.outlines).wear(self.style(&["note"], entity));
        // The style of notes has a rounding that PlantUML does not use.
        Style {
            round_corner: self.typesetter.look.number("roundcorner").unwrap_or(0.),
            ..style
        }
    }

    /// Notes on members, for the time being without spikes.
    pub(super) fn draw_tips(&mut self, entity: &Entity) -> Drawn<Figure> {
        let notes = entity.tips.iter().map(|tip| self.set_tip(tip));
        let tips = notes.collect::<Drawn<Vec<_>>>()?;
        let width = tips.iter().map(|tip| tip.text.width).fold(0., f64::max);
        let height = tips.iter().map(|tip| tip.text.height + TIP_GAP).sum();
        Ok(Figure {
            tips,
            ..Figure::boxed(Block::space(width, height))
        })
    }

    fn set_tip(&mut self, tip: &MemberNote) -> Drawn<Sheet> {
        let names = [self.diagram_name(), "note"];
        let style = self.typesetter.look.style(&names, &tip.stereotypes);
        let style = Style {
            round_corner: 0.,
            ..Dress::read(&tip.colors, &[]).wear(style)
        };
        let text = self.typesetter.set_body(
            &tip.lines.join("\n"),
            (&Manner::of(&style), &style),
            Content::Text,
        )?;
        Ok(Sheet {
            text: text.framed([5., 15., 5., 6.]),
            style,
        })
    }

    /// The text of a transition between its two halves.
    pub(super) fn draw_transition_label(&mut self, entity: &Entity) -> Drawn<Figure> {
        const MARGIN: f64 = 4.;
        let style = self.style(&["arrow"], entity);
        let manner = Manner::of(&style).aligned(Alignment::Center);
        let text = self
            .typesetter
            .set(&entity.title, &manner)?
            .padded(MARGIN, MARGIN);
        // PlantUML draws a box that nobody sees.
        let frame = rect(0., 0., (text.width, text.height), Default::default());
        Ok(Figure::boxed(text.over([frame])))
    }

    /// A note on a link.
    pub fn draw_link_note(&mut self, lines: &[String], colors: &[String]) -> Drawn<Block> {
        let names = [self.diagram_name(), "note"];
        let style = Dress::read(colors, &[]).wear(self.typesetter.look.style::<&str>(&names, &[]));
        let style = Style {
            round_corner: 0.,
            ..style
        };
        let text = self.typesetter.set_body(
            &lines.join("\n"),
            (&Manner::of(&style), &style),
            Content::Text,
        )?;
        let text = text.framed([5., 15., 5., 6.]);
        // Its paper has whole pixels.
        let paper = draw_note((text.width.trunc(), text.height.trunc()), None, &style);
        Ok(text.over(paper))
    }
}

fn draw_plain_note(text: Block, style: &Style) -> Block {
    let mut paper = draw_note((text.width, text.height), None, style);
    // PlantUML forgets the style's line for the fold of a note without a spike.
    let plain = Style {
        line_thickness: 1.,
        line_style: [].into(),
        ..style.clone()
    };
    paper.pop();
    paper.push(draw_fold(text.width, &plain));
    text.over(paper)
}

/// The paper of a note.
pub(in crate::graphs) fn draw_note(
    size: (f64, f64),
    spike: Option<Spike>,
    style: &Style,
) -> Vec<Shape> {
    let (width, height) = size;
    let radius = style.round_corner / 2.;
    let bend = |from, end| arc(from, end, (radius, Bend::Counterclockwise));
    let spike_at = |side| {
        spike_on(side, spike, size)
            .into_iter()
            .map(|(x, y)| to(x, y))
    };
    let mut outline = vec![go(0., radius)];
    outline.extend(spike_at(Side::Left));
    outline.extend([
        to(0., height - radius),
        bend((0., height - radius), (radius, height)),
    ]);
    outline.extend(spike_at(Side::Bottom));
    outline.extend([
        to(width - radius, height),
        bend((width - radius, height), (width, height - radius)),
    ]);
    outline.extend(spike_at(Side::Right));
    outline.extend([to(width, FOLD), to(width - FOLD, 0.)]);
    outline.extend(spike_at(Side::Top));
    // PlantUML draws it as a path that ends where it starts, not as a polygon.
    outline.extend([
        to(radius, 0.),
        bend((radius, 0.), (0., radius)),
        Segment::Close,
    ]);
    vec![path(outline, paint(style)), draw_fold(width, style)]
}

fn draw_fold(width: f64, style: &Style) -> Shape {
    let radius = style.round_corner / 4.;
    let left = width - FOLD;
    let bend = arc(
        (left, FOLD - radius),
        (left + radius, FOLD),
        (radius, Bend::Counterclockwise),
    );
    let outline = vec![
        go(left, 0.),
        to(left, FOLD - radius),
        bend,
        to(width, FOLD),
        to(left, 0.),
        Segment::Close,
    ];
    path(outline, paint(style))
}

/// The three corners of the spike in counterclockwise order, when it is on this side.
fn spike_on(side: Side, spike: Option<Spike>, (width, height): (f64, f64)) -> Vec<(f64, f64)> {
    let Some(spike) = spike.filter(|spike| spike.side == side) else {
        return Vec::new();
    };
    let farthest = if side == Side::Top {
        width - FOLD
    } else {
        width
    };
    let nearest = if side == Side::Right { FOLD } else { 0. };
    // Where the spike begins; the order matters for tiny notes.
    let along_x = (spike.root - HALF_SPIKE).min(farthest).max(0.) + HALF_SPIKE;
    let along_y = (spike.root - HALF_SPIKE)
        .min(height - 2. * HALF_SPIKE)
        .max(nearest)
        + HALF_SPIKE;
    match side {
        Side::Top => vec![
            (along_x + HALF_SPIKE, 0.),
            spike.tip,
            (along_x - HALF_SPIKE, 0.),
        ],
        Side::Right => vec![
            (width, along_y + HALF_SPIKE),
            spike.tip,
            (width, along_y - HALF_SPIKE),
        ],
        Side::Bottom => vec![
            (along_x - HALF_SPIKE, height),
            spike.tip,
            (along_x + HALF_SPIKE, height),
        ],
        Side::Left => vec![
            (0., along_y - HALF_SPIKE),
            spike.tip,
            (0., along_y + HALF_SPIKE),
        ],
    }
}
