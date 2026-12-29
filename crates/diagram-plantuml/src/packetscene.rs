//! A packet as rows of fields under a ruler of bits.
//! Translated from PlantUML MIT packetdiag/{PacketDiagram,PacketBlock,PacketIndicator}.
//! Copyright 2009-2024 Arnaud Roques; kolulu23.
use super::{
    kit::{
        Input,
        draw::{Sketch, Words, area, draw_line, stroke_of, styled_box},
    },
    packet::{Direction, Fragment, Packet},
    parser,
    sketch::{Element, Frame, Point},
    style::Style,
};
use crate::RenderError;

const PAGE_MARGIN: f64 = 10.;
/// The width of a bit for each point of the font's size.
const BIT_SCALE: f64 = 3.;
/// Above and below the label of a field.
const LABEL_MARGIN: f64 = 10.;
const LONG_TICK: f64 = 32.;
const SHORT_TICK: f64 = 16.;
const MORE: &str = "...";

pub(super) fn draw(
    input: &Input<'_>,
    sketch: &mut Sketch<'_, '_>,
) -> Result<Vec<String>, RenderError> {
    let packet = parser::packet::parse(input.body.reborrow(), sketch.context.budget)?;
    let style = sketch.skin.find(&["packetdiagDiagram"]);
    let field = sketch.skin.find(&["packetdiagDiagram", "rectangle"]);
    let bit = f64::from(style.font.size) * BIT_SCALE;
    declare_fields(&packet, sketch)?;
    let ruler = Ruler::new(&packet, bit);
    let top = ruler.draw(sketch, &style)?;
    let grid = Grid {
        packet: &packet,
        bit,
        style: field,
    };
    let size = grid.draw(sketch, top)?;
    let width = size.0.max((ruler.bits + 1) as f64 * bit);
    sketch.scene.frame = Some(Frame::new(width, size.1, PAGE_MARGIN));
    Ok(Vec::new())
}

/// An element for each field, which its pieces refer to.
fn declare_fields(packet: &Packet, sketch: &mut Sketch<'_, '_>) -> Result<(), RenderError> {
    for (id, field) in packet.fields.iter().enumerate() {
        let budget = &mut *sketch.context.budget;
        budget.text(field.label.len() + 32)?;
        let element = Element {
            name: format!("{}-{}:{}", field.start, field.end, field.label),
            ..Element::new(format!("p{id}"), "packet-field")
        };
        sketch.scene.push(element, budget)?;
    }
    Ok(())
}

struct Ruler<'a> {
    packet: &'a Packet,
    bit: f64,
    /// As many as the first row has.
    bits: usize,
}

impl<'a> Ruler<'a> {
    fn new(packet: &'a Packet, bit: f64) -> Self {
        let first = packet
            .fragments
            .iter()
            .take_while(|fragment| fragment.row == 0);
        let bits = first.map(|fragment| fragment.width).sum::<usize>();
        Self {
            packet,
            bit,
            bits: bits.min(packet.config.columns),
        }
    }

    /// Returns where the rows start.
    fn draw(&self, sketch: &mut Sketch<'_, '_>, style: &Style) -> Result<f64, RenderError> {
        let long = if self.bits >= 4 {
            self.bits / 4
        } else {
            self.bits
        };
        let mut bottom = 0_f64;
        for index in 0..=self.bits {
            let value = match self.packet.config.direction {
                Direction::Rtl => self.bits - index,
                Direction::Ltr => index,
            };
            let number = sketch.plain_words(&value.to_string(), style)?;
            let lift = if value % long == 0 {
                0.
            } else {
                LONG_TICK - SHORT_TICK
            };
            let x = index as f64 * self.bit;
            let end = number.height + LONG_TICK;
            let ends = [Point::new(x, number.height + lift), Point::new(x, end)];
            bottom = bottom.max(end);
            let tick = stroke_of(style).map(|stroke| draw_line(&ends, stroke));
            let is_numbered = value % self.packet.config.interval == 0;
            let text = is_numbered.then(|| number.at(Point::new(x - number.width / 2., lift)));
            sketch.add_element(Element {
                name: value.to_string(),
                shapes: text.into_iter().chain(tick).collect(),
                ..Element::new(format!("pt{index}"), "packet-tick")
            })?;
        }
        Ok(bottom)
    }
}

struct Grid<'a> {
    packet: &'a Packet,
    bit: f64,
    style: Style,
}

impl Grid<'_> {
    /// Draws the rows from `top` and returns the right and the lower end.
    fn draw(&self, sketch: &mut Sketch<'_, '_>, top: f64) -> Result<(f64, f64), RenderError> {
        let (mut widest, mut y) = (0_f64, top);
        let rows = self.packet.fragments.chunk_by(|a, b| a.row == b.row);
        let starts = rows.scan(0, |start, row| {
            let first = *start;
            *start += row.len();
            Some((first, row))
        });
        for (first, row) in starts {
            let mut pieces: Vec<_> = row
                .iter()
                .enumerate()
                .map(|(at, piece)| (first + at, piece))
                .collect();
            if self.packet.config.direction == Direction::Rtl {
                pieces.reverse();
            }
            let tallest = row.iter().map(|piece| self.units(piece)).max().unwrap_or(1);
            let (mut x, mut height) = (0., 0.);
            for (id, piece) in pieces {
                let units = if self.packet.config.same_height {
                    tallest
                } else {
                    self.units(piece)
                };
                height = self.draw_piece(sketch, (id, piece, units), Point::new(x, y))?;
                x += piece.width as f64 * self.bit;
            }
            widest = widest.max(x);
            // The last piece alone decides where the next row starts.
            y += height;
        }
        Ok((widest, y))
    }

    fn units(&self, piece: &Fragment) -> usize {
        self.packet.fields[piece.field].height
    }

    /// Returns the height of the piece.
    fn draw_piece(
        &self,
        sketch: &mut Sketch<'_, '_>,
        (id, piece, units): (usize, &Fragment, usize),
        at: Point,
    ) -> Result<f64, RenderError> {
        let width = piece.width as f64 * self.bit;
        let label = &self.packet.fields[piece.field].label;
        let words = self.shorten(sketch, label, width)?;
        let wanted = (units * self.packet.config.node_height) as f64;
        let height = wanted.max(words.height + 2. * LABEL_MARGIN);
        let bounds = area(at.x, at.y, width, height);
        sketch.add_element(Element {
            owner: format!("p{}", piece.field),
            name: format!("{}:{}:{}", piece.row, piece.offset, piece.width),
            shapes: vec![styled_box(bounds, &self.style), words.centered(bounds)],
            ..Element::new(format!("pf{id}"), "packet-fragment")
        })?;
        Ok(height)
    }

    /// The label, or as much of its start as there is room for.
    fn shorten(
        &self,
        sketch: &mut Sketch<'_, '_>,
        label: &str,
        room: f64,
    ) -> Result<Words, RenderError> {
        if sketch.plain_words(label, &self.style)?.width < room {
            return sketch.words(label, &self.style);
        }
        let more = sketch.plain_words(MORE, &self.style)?.width;
        let ends: Vec<_> = label
            .char_indices()
            .map(|(at, ch)| at + ch.len_utf8())
            .collect();
        let cut = |index: usize| format!("{}{MORE}", &label[..ends[index]]);
        let (mut fits, mut above) = (0, ends.len());
        while fits + 1 < above {
            let middle = (fits + above) / 2;
            if sketch.plain_words(&cut(middle), &self.style)?.width + more < room {
                fits = middle;
            } else {
                above = middle;
            }
        }
        sketch.words(&cut(fits), &self.style)
    }
}
