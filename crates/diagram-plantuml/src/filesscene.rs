//! The rows of a files diagram: folders, files and notes, each level further to the right.
//! Translated from PlantUML MIT filesdiagram/{FEntry,FilesListing}. Copyright 2009-2024 Arnaud Roques.
//! The icons are our own drawings in the place of PlantUML's emoji.
use super::{
    files::{Entry, Files, Kind},
    kit::{
        Input,
        draw::{NOTE_MARGIN, Sketch, Words, draw_note, draw_polygon},
    },
    parser,
    sketch::{Element, Frame, Point, Shape},
    style::Style,
};
use crate::{RenderError, scene};

const PAGE_MARGIN: f64 = 10.;
const INDENT: f64 = 21.;
const GAP: f64 = 2.;
/// The icons are drawn in a square of this side for a font of size 24.
const ICON: f64 = 36.;
/// How far an icon stands above the bottom of its row, in the same measure.
const LIFT: f64 = 3.;
const FONT_OF_ICON: f64 = 24.;

pub(super) fn draw(
    input: &Input<'_>,
    sketch: &mut Sketch<'_, '_>,
) -> Result<Vec<String>, RenderError> {
    let model = parser::files::parse(input.body.reborrow(), sketch.context.budget)?;
    draw_listing(&model, sketch)?;
    Ok(Vec::new())
}

fn draw_listing(model: &Files, sketch: &mut Sketch<'_, '_>) -> Result<(), RenderError> {
    let look = sketch.skin.find(&["filesDiagram"]);
    let note = sketch.skin.find(&["filesDiagram", "note"]);
    sketch.context.budget.charge(model.entries.len())?;
    let mut pending: Vec<_> = model.entries[0].children.iter().rev().copied().collect();
    let (mut width, mut y) = (0_f64, 0.);
    while let Some(id) = pending.pop() {
        let entry = &model.entries[id];
        let corner = Point::new((entry.depth - 1) as f64 * INDENT, y);
        let row = match entry.kind {
            Kind::Note => Row::of_note(sketch, entry, &note)?,
            _ => Row::of_entry(sketch, entry, &look)?,
        };
        width = width.max(corner.x + row.width);
        y += row.height + GAP;
        sketch.add_element(name_element((id, entry), row.draw(corner)))?;
        sketch.context.budget.charge(entry.children.len())?;
        pending.extend(entry.children.iter().rev().copied());
    }
    sketch.scene.frame = Some(Frame::new(width, y, PAGE_MARGIN));
    Ok(())
}

fn name_element((id, entry): (usize, &Entry), shapes: Vec<Shape>) -> Element {
    let kind = match entry.kind {
        Kind::File => "files-file",
        Kind::Note => "files-note",
        Kind::Folder | Kind::Root => "files-folder",
    };
    Element {
        name: entry.name.clone(),
        owner: format!("f{}", entry.parent),
        shapes,
        ..Element::new(format!("f{id}"), kind)
    }
}

/// What stands on one row and the room it takes.
struct Row<'a> {
    words: Words,
    style: &'a Style,
    icon: Option<Icon>,
    width: f64,
    height: f64,
}

impl<'a> Row<'a> {
    fn of_note(
        sketch: &mut Sketch<'_, '_>,
        entry: &Entry,
        style: &'a Style,
    ) -> Result<Self, RenderError> {
        let words = sketch.words(&entry.name, style)?;
        Ok(Self {
            width: words.width + NOTE_MARGIN.0,
            height: words.height + NOTE_MARGIN.1,
            icon: None,
            words,
            style,
        })
    }

    fn of_entry(
        sketch: &mut Sketch<'_, '_>,
        entry: &Entry,
        style: &'a Style,
    ) -> Result<Self, RenderError> {
        let words = sketch.words(&keep_underscores(&entry.name), style)?;
        let icon = Icon {
            is_of_folder: entry.kind == Kind::Folder,
            scale: f64::from(style.font.size) / FONT_OF_ICON,
        };
        // Without a name nothing reaches below the icon.
        let (words_height, lift) = if entry.name.is_empty() {
            (0., 0.)
        } else {
            (words.height, LIFT)
        };
        Ok(Self {
            width: ICON * icon.scale + words.width,
            height: words_height.max((ICON + lift) * icon.scale),
            icon: Some(icon),
            words,
            style,
        })
    }

    fn draw(&self, at: Point) -> Vec<Shape> {
        let Some(icon) = &self.icon else {
            return draw_note(at, &self.words, self.style);
        };
        let bottom = at.y + self.height;
        let text = Point::new(at.x + ICON * icon.scale, bottom - self.words.height);
        let lift = (bottom - (ICON + LIFT) * icon.scale).max(at.y);
        let mut shapes = icon.draw(Point::new(at.x, lift));
        shapes.push(self.words.at(text));
        shapes
    }
}

struct Icon {
    is_of_folder: bool,
    scale: f64,
}

/// Outlines in a square of side [`ICON`].
const FOLDER: [(u32, &[(f64, f64)]); 2] = [
    (
        0x226699,
        &[
            (0., 3.),
            (12., 3.),
            (17., 8.),
            (32., 8.),
            (32., 33.),
            (0., 33.),
        ],
    ),
    (0x55acee, &[(6., 12.), (36., 12.), (32., 33.), (1., 33.)]),
];
const FILE: [(u32, &[(f64, f64)]); 4] = [
    (
        0xccd6dd,
        &[(3., 0.), (22., 0.), (33., 11.), (33., 36.), (3., 36.)],
    ),
    (0x99aab5, &[(22., 0.), (33., 11.), (22., 11.)]),
    (0x99aab5, &[(7., 15.), (29., 15.), (29., 17.), (7., 17.)]),
    (0x99aab5, &[(7., 23.), (29., 23.), (29., 25.), (7., 25.)]),
];

impl Icon {
    fn draw(&self, at: Point) -> Vec<Shape> {
        let place = |(x, y): &(f64, f64)| Point::new(at.x + x * self.scale, at.y + y * self.scale);
        let outlines: &[_] = if self.is_of_folder { &FOLDER } else { &FILE };
        let draw = |(color, corners): &(u32, &[(f64, f64)])| {
            let corners: Vec<_> = corners.iter().map(place).collect();
            draw_polygon(
                &corners,
                scene::Style::filled(scene::Color::from_rgb(*color)),
            )
        };
        outlines.iter().map(draw).collect()
    }
}

/// Two underscores belong to names such as `__init__.py`; other Creole marks stay marks, as in PlantUML.
fn keep_underscores(name: &str) -> String {
    name.replace("~__", "__").replace("__", "~__")
}
