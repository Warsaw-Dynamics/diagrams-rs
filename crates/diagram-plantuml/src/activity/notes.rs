//! Notes beside steps, and groups around them.
//! Translated from PlantUML MIT svek/image/Opale, activitydiagram3/ftile/vcompact/FloatingNote, FtileNoteAlone, FtileWithNoteOpale, FtileWithNotes, FtileGroup. Copyright 2009-2024 Arnaud Roques.
use super::{
    canvas::{Canvas, Made, Mark, Owner, Pass, Picture},
    maker::{Maker, dress, find_style, set_padded},
    model::{Group, Hold, Looks, Note, Side, Step},
    outline::Header,
    tile::{Geometry, Part, Tile},
};
use crate::{
    kit::draw::look_of,
    klimt::as_java_does,
    scene::{Point, Rect, Segment},
    style::{Alignment, Style},
    text::{Label, Look},
};
use std::rc::Rc;

const FOLD: f64 = 10.;
const BEFORE: f64 = 6.;
const AFTER: f64 = 15.;
const ABOVE: f64 = 5.;
/// Between a note and what it stands beside.
const APART: f64 = 20.;

/// Where a note stands beside a higher tile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Level {
    Middle,
    Top,
}

/// Whether a note points at what it stands beside.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Pointing {
    Tip,
    Never,
}

/// A note with its text set.
pub(super) struct Sheet {
    label: Label,
    style: Style,
    pub width: f64,
    pub height: f64,
    link: Option<String>,
}

impl Sheet {
    /// With a tip that reaches `tip` beyond that side.
    pub fn draw(&self, tip: Option<(Side, f64)>) -> Picture {
        const HALF: f64 = 4.;
        let (width, height) = (self.width, self.height);
        let middle = height / 2.;
        let start = |least: f64| {
            let start = middle - HALF;
            if start < least {
                least
            } else {
                start.min(height - 2. * HALF)
            }
        };
        let mut corners = vec![(0., 0.)];
        if let Some((Side::Left, tip)) = tip {
            corners.extend([(0., start(0.)), (-tip, middle), (0., start(0.) + 2. * HALF)]);
        }
        corners.extend([(0., height), (width, height)]);
        if let Some((Side::Right, tip)) = tip {
            corners.extend([
                (width, start(FOLD) + 2. * HALF),
                (width + tip, middle),
                (width, start(FOLD)),
            ]);
        }
        corners.extend([(width, FOLD), (width - FOLD, 0.), (0., 0.)]);
        let fold = [
            (width - FOLD, 0.),
            (width - FOLD, FOLD),
            (width, FOLD),
            (width - FOLD, 0.),
        ];
        let link = self.link.clone().or(self.label.link());
        let mut picture = Picture::new(Owner {
            link,
            ..Owner::of_kind("note")
        });
        for corners in [&corners[..], &fold] {
            picture.push(Mark::path(
                Point::default(),
                close(corners),
                look_of(&self.style),
            ));
        }
        let label = self.label.stretched(BEFORE, AFTER);
        picture.write(Point::new(BEFORE, ABOVE), &label);
        picture
    }
}

fn close(corners: &[(f64, f64)]) -> Vec<Segment> {
    let points = corners.iter().map(|(x, y)| Point::new(*x, *y));
    let lines = points.enumerate().map(|(index, point)| match index {
        0 => Segment::MoveTo(point),
        _ => Segment::LineTo(point),
    });
    lines.chain([Segment::Close]).collect()
}

/// Notes of one side below each other, each with room around it.
#[derive(Default)]
struct Pile {
    notes: Vec<Sheet>,
    width: f64,
    height: f64,
}

impl Pile {
    const MARGIN: f64 = 10.;

    fn add(&mut self, sheet: Sheet) {
        self.width = self.width.max(sheet.width + 2. * Self::MARGIN);
        self.height += sheet.height + 2. * Self::MARGIN;
        self.notes.push(sheet);
    }

    fn list_parts(&self, at: Point) -> Vec<Part> {
        let mut y = at.y;
        let place = |sheet: &Sheet| {
            let (width, height) = (
                sheet.width + 2. * Self::MARGIN,
                sheet.height + 2. * Self::MARGIN,
            );
            let corner = Point::new(-Self::MARGIN, -Self::MARGIN);
            let mut picture = sheet.draw(None);
            picture.push(Mark::space(Rect::new(corner, width, height)));
            let place = Point::new(at.x + (self.width - sheet.width) / 2., y + Self::MARGIN);
            y += height;
            Part::Ink(Rc::new(picture), place)
        };
        self.notes.iter().map(place).collect()
    }
}

impl Maker<'_, '_> {
    pub fn set_note(&mut self, text: &str, (looks, side): (&Looks, Alignment)) -> Made<Sheet> {
        let style = dress(
            find_style(self.context, &["note"], &looks.stereotypes),
            looks,
        );
        let look = Look::tight(as_java_does(&style.font))
            .ruled(style.line_color)
            .on(side)
            .wrapped(style.maximum_width);
        let label = set_padded(self.context, text, &look)?;
        let (width, height) = (label.width + BEFORE + AFTER, label.height + 2. * ABOVE);
        Ok(Sheet {
            label,
            style,
            width,
            height,
            link: looks.link.clone(),
        })
    }

    /// A note before the first step.
    pub fn make_lone_note(&mut self, note: &Note, lane: Option<usize>) -> Made<Tile> {
        let side = self.find_side("defaulttextalignment", Alignment::Left);
        let sheet = self.set_note(&note.text, (&Looks::default(), side))?;
        let size = Geometry::centered(sheet.width, sheet.height);
        let leave = size.leave.filter(|_| note.hold == Hold::Attached);
        Ok(Tile::of_picture(
            sheet.draw(None),
            lane,
            Geometry { leave, ..size },
        ))
    }

    pub fn add_notes(
        &mut self,
        tile: Tile,
        notes: &[Note],
        (pointing, level): (Pointing, Level),
    ) -> Made<Tile> {
        match notes {
            [] => Ok(tile),
            [note] => self.add_note(tile, note, (pointing, level)),
            _ => self.pile_notes(tile, notes, level),
        }
    }

    fn add_note(
        &mut self,
        tile: Tile,
        note: &Note,
        (pointing, level): (Pointing, Level),
    ) -> Made<Tile> {
        let side = self.find_note_side();
        let sheet = self.set_note(&note.text, (&note.looks, side))?;
        let height = sheet.height.max(tile.size.height);
        let width = tile.size.width + sheet.width + APART;
        let y = match level {
            Level::Middle => (height - sheet.height) / 2.,
            Level::Top => 0.,
        };
        let (x, inner, tip) = match note.side {
            Side::Left => (0., sheet.width + APART, Side::Right),
            Side::Right => (width - sheet.width, 0., Side::Left),
        };
        let has_tip = pointing == Pointing::Tip && note.hold == Hold::Attached;
        let picture = sheet.draw(has_tip.then_some((tip, APART)));
        let part = Part::Note(note.lane, Rc::new(picture), Point::new(x, y));
        let inner = Point::new(inner, (height - tile.size.height) / 2.);
        let mut lanes = tile.lanes.clone();
        lanes.extend(note.lane);
        Ok(Tile {
            lanes,
            ..surround(tile, (vec![part], inner), (width, height))
        })
    }

    pub fn pile_notes(&mut self, tile: Tile, notes: &[Note], level: Level) -> Made<Tile> {
        let mut piles = [Pile::default(), Pile::default()];
        let side = self.find_side("defaulttextalignment", Alignment::Left);
        for note in notes {
            let looks = Looks {
                stereotypes: Vec::new(),
                ..note.looks.clone()
            };
            let sheet = self.set_note(&note.text, (&looks, side))?;
            piles[usize::from(note.side == Side::Right)].add(sheet);
        }
        let [left, right] = piles;
        let height = left.height.max(right.height).max(tile.size.height);
        let width = tile.size.width + left.width + right.width;
        let place = |own: f64| match level {
            Level::Middle => (height - own) / 2.,
            Level::Top => 0.,
        };
        let mut parts = left.list_parts(Point::new(0., place(left.height)));
        parts.extend(right.list_parts(Point::new(width - right.width, place(right.height))));
        let inner = Point::new(left.width, place(tile.size.height));
        Ok(surround(tile, (parts, inner), (width, height)))
    }

    pub fn make_group(&mut self, group: &Group, step: &Step) -> Made<Tile> {
        const SIDE: f64 = 10.;
        const FOOT: f64 = 20.;
        let inner = self.make_block(&group.block)?;
        let inner = match step.notes.is_empty() {
            true => inner,
            false => self.pile_notes(inner, &step.notes, Level::Middle)?,
        };
        let inner = inner.with_sides(SIDE, SIDE);
        let style = find_style(
            self.context,
            &["composite", group.symbol.name()],
            &step.looks.stereotypes,
        );
        let style = dress(style, &step.looks);
        let title = set_padded(
            self.context,
            &group.title,
            &Look::tight(as_java_does(&style.font)),
        )?;
        let right = self.find_right(&inner)?;
        let least = if right > inner.size.width {
            right + 5.
        } else {
            inner.size.width
        };
        let width = least.max(title.width + 20.);
        let top = (title.height + 20.).max(25.);
        let height = inner.size.height + top + FOOT;
        let mut picture = Picture::new(Owner {
            name: group.title.clone(),
            link: step.looks.link.clone(),
            ..Owner::of_kind("activity-partition")
        });
        let side = self.find_side("packagetitlealignment", Alignment::Center);
        let header = Header {
            symbol: group.symbol,
            title: &title,
            side,
            paint: look_of(&style),
            corner: style.round_corner,
        };
        header.draw(&mut picture, (width, height));
        picture.shade(style.shadowing);
        let part = Part::Ink(Rc::new(picture), Point::default());
        let at = Point::new((width - least) / 2., top);
        Ok(surround(inner, (vec![part], at), (width, height)))
    }

    /// How far to the right the tile reaches when it is drawn.
    fn find_right(&mut self, tile: &Tile) -> Made<f64> {
        let look = self.find_arrow_look();
        let mut canvas = Canvas::new(&look);
        canvas.draw_tile(
            (tile, Point::default()),
            Pass::Everything,
            self.context.budget,
        )?;
        canvas.flush(self.context.budget)?;
        Ok(canvas.find_limits().or_zero().max_x)
    }

    pub fn find_note_side(&self) -> Alignment {
        let side = self.find_side("defaulttextalignment", Alignment::Left);
        self.find_side("notetextalignment", side)
    }
}

/// `tile` at a place among other parts.
fn surround(tile: Tile, (mut parts, at): (Vec<Part>, Point), (width, height): (f64, f64)) -> Tile {
    let size = Geometry {
        width,
        height,
        ..tile.size.translated(at)
    };
    let around = Tile {
        size,
        lanes: tile.lanes.clone(),
        lane_in: tile.lane_in,
        lane_out: tile.lane_out,
        link_in: tile.link_in.clone(),
        ..Tile::default()
    };
    parts.push(Part::Tile(Rc::new(tile), at));
    Tile { parts, ..around }
}
