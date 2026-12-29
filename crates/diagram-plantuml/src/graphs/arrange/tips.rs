//! Notes on fields and methods: below each other in one node, each with a spike to its member.
//! Follows PlantUML MIT EntityImageTips. Copyright 2009-2024 Arnaud Roques.
use super::{Arrangement, places::Places};
use crate::{
    graphs::{
        block::Block,
        figure::{Figure, Sheet, Spike, TIP_GAP, draw_note},
        syntax::Side,
    },
    scene::Point,
};

/// The element that notes belong to, seen from the corner of the notes.
struct Subject<'a> {
    figure: &'a Figure,
    left: f64,
    top: f64,
    /// The side of the notes that looks at it.
    side: Side,
}

impl Arrangement<'_> {
    pub(super) fn draw_tips(
        &self,
        (index, figure): (usize, &Figure),
        corner: Point,
        places: &Places,
    ) -> Block {
        let subject = self.find_tip_subject(index, corner, places);
        let entity = &self.diagram.entities[index];
        let mut top = 0.;
        let mut block = Block::space(figure.block.width, figure.block.height);
        for (note, sheet) in entity.tips.iter().zip(&figure.tips) {
            let spike = subject
                .as_ref()
                .and_then(|subject| subject.aim(&note.member, (top, sheet.text.height)));
            block = block.with(draw_sheet(sheet, spike).at(0., top));
            top += sheet.text.height + TIP_GAP;
        }
        block
    }

    fn find_tip_subject(
        &self,
        index: usize,
        corner: Point,
        places: &Places,
    ) -> Option<Subject<'_>> {
        let ties = self.ties.iter().map(|(tie, _)| tie);
        let mut around = ties.filter(|tie| tie.tail == index || tie.head == index);
        let tie = around.next()?;
        let is_after = tie.head == index;
        let other = if is_after { tie.tail } else { tie.head };
        let figure = self.nodes.get(&other)?;
        let centre = places.nodes.get(&other)?;
        let left = centre.x - figure.block.width / 2. - corner.x;
        Some(Subject {
            figure,
            left,
            top: centre.y - figure.block.height / 2. - corner.y,
            side: if is_after || left < 0. {
                Side::Left
            } else {
                Side::Right
            },
        })
    }
}

impl Subject<'_> {
    /// The spike of a note that starts at `top`.
    fn aim(&self, member: &str, (top, height): (f64, f64)) -> Option<Spike> {
        let anchor = self.figure.find_anchor(member)?;
        let x = match self.side {
            Side::Left => self.left + anchor.reach.1,
            _ => self.left + anchor.reach.0,
        };
        Some(Spike {
            side: self.side,
            root: height / 2.,
            tip: (x, self.top + anchor.y - top),
        })
    }
}

fn draw_sheet(sheet: &Sheet, spike: Option<Spike>) -> Block {
    let size = (sheet.text.width, sheet.text.height);
    sheet
        .text
        .clone()
        .over(draw_note(size, spike, &sheet.style))
}
