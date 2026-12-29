//! Measures tiles and draws them on their line. Follows PlantUML MIT ebnf.ETile and its kinds.
//! Copyright 2009-2024 Arnaud Roques.
use super::{
    names::Names,
    tile::{Frame, Notes, Tile},
};
use crate::{
    RenderError,
    kit::draw::{
        NOTE_FOLD, NOTE_MARGIN, Sketch, Words, area, draw_box, draw_ellipse, draw_line, draw_note,
        draw_polygon, fill_box, fill_of, look_of, stroke_of,
    },
    scene::{self, Color, Path, Segment, Stroke, Style as Look},
    sketch::{Element, Point, Shape},
    style::Style,
};

/// Around the text of a box.
const PADDING: f64 = 5.;
/// Between the parts of a sequence.
const SEQUENCE_GAP: f64 = 20.;
/// Between the branches of a choice.
const BRANCH_GAP: f64 = 10.;
/// The radius of the bends of a choice; a branch starts two of them from the left.
const BEND: f64 = 12.;
/// How far the rail of an optional part bends down, and how far beside the part.
const OPTIONAL_ROOM: (f64, f64) = (24., 10.);
/// Beside and above a part that comes again.
const REPEAT_ROOM: (f64, f64) = (15., 12.);
const REPEAT_BEND: f64 = 8.;
/// Between a note and the box it speaks of.
const NOTE_GAP: f64 = 20.;
/// Half the width of the wedge that leads from a note to its box.
const WEDGE: f64 = 4.;
const NAMED_ROOM: f64 = 10.;
/// Before the sign of a look ahead, after it with what follows, and above both.
const LOOK_ROOM: (f64, f64, f64) = (4., 8., 6.);
const NAMED_BACK: Color = Color {
    red: 0xe8,
    green: 0xe8,
    blue: 0xff,
    alpha: 255,
};
const CIRCLE: f64 = 8.;
/// Between a circle and the rails.
pub(super) const LEAD: f64 = 30.;
/// Shorter rails have no arrow.
const LEAST_FOR_ARROW: f64 = 25.;

pub(super) struct Looks {
    pub name: Style,
    pub note: Style,
    /// Of how often something comes.
    count: Style,
    pub names: Names,
}

impl Looks {
    pub fn find(sketch: &Sketch<'_, '_>) -> Self {
        let name = sketch.skin.find(&["element", "ebnf"]);
        let mut count = name.clone();
        count.font.size = count.font.size.saturating_sub(2).max(1);
        Self {
            note: sketch.skin.find(&["element", "ebnf", "note"]),
            name,
            count,
            names: Names::default(),
        }
    }
}

/// A measured tile; its rail enters on the left and leaves on the right at the same height.
pub(super) struct Part {
    pub width: f64,
    /// From its top to the rail, and from there to its bottom.
    pub above: f64,
    pub below: f64,
    kind: Kind,
}

enum Kind {
    Empty,
    Box(Frame, Words, String, [Option<Words>; 2]),
    Group(Vec<Words>),
    AllBut(Words, Vec<Words>),
    Sequence(Vec<Part>),
    Choice(Vec<Part>),
    Optional(Box<Part>, [Option<Words>; 2]),
    Repeat(Box<Part>, Option<Words>),
    Not(Words, Box<Part>),
    Named(Words, Box<Part>),
    Look(Words, Box<Part>),
}

type Tools<'t, 'c, 'b> = (&'t mut Sketch<'c, 'b>, &'t Looks);

pub(super) fn measure(
    tile: &Tile,
    sketch: &mut Sketch<'_, '_>,
    looks: &Looks,
) -> Result<Part, RenderError> {
    sketch.context.budget.item()?;
    sketch.context.budget.charge(1)?;
    let part = match tile {
        Tile::Empty => Part {
            width: 0.,
            above: 0.,
            below: 0.,
            kind: Kind::Empty,
        },
        Tile::Box(frame, text, notes) => measure_box((*frame, text), notes, (sketch, looks))?,
        Tile::Group(items) => measure_group(items, (sketch, looks))?,
        Tile::AllBut(items) => measure_all_but(items, (sketch, looks))?,
        Tile::Sequence(tiles) => measure_sequence(tiles, (sketch, looks))?,
        Tile::Choice(tiles) => measure_choice(tiles, (sketch, looks))?,
        Tile::Optional(tile, notes) => {
            let inside = measure(tile, sketch, looks)?;
            let notes = measure_notes(notes, sketch, looks)?;
            let [above, below] = notes.each_ref().map(|note| match note {
                Some(words) => words.height + NOTE_MARGIN.1 + 10.,
                None => 0.,
            });
            Part {
                width: inside.width + 2. * OPTIONAL_ROOM.0,
                above: 10. + above,
                below: OPTIONAL_ROOM.1 + inside.above + inside.below + below,
                kind: Kind::Optional(Box::new(inside), notes),
            }
        }
        Tile::Repeat(tile, count) => {
            let inside = measure(tile, sketch, looks)?;
            let count = count.as_deref();
            let count = count
                .map(|text| sketch.plain_words(text, &looks.count))
                .transpose()?;
            let sides = 2. * REPEAT_ROOM.0;
            Part {
                width: inside.width + sides,
                above: REPEAT_ROOM.1 + inside.above + measure_brace(count.as_ref()),
                below: inside.below,
                kind: Kind::Repeat(Box::new(inside), count),
            }
        }
        Tile::Not(tile) => {
            let inside = measure(tile, sketch, looks)?;
            let words = sketch.plain_words("NOT", &looks.name)?;
            Part {
                width: inside.width + words.width + 8.,
                above: inside.above,
                below: inside.below,
                kind: Kind::Not(words, Box::new(inside)),
            }
        }
        Tile::Named(name, tile) => {
            let inside = measure(tile, sketch, looks)?;
            let words = sketch.plain_words(name, &looks.name)?;
            Part {
                width: inside.width + 2. * NAMED_ROOM,
                above: inside.above + NAMED_ROOM,
                below: inside.below + NAMED_ROOM,
                kind: Kind::Named(words, Box::new(inside)),
            }
        }
        Tile::Look(sign, tile) => {
            let inside = measure(tile, sketch, looks)?;
            let words = sketch.plain_words(sign, &looks.name)?;
            Part {
                width: inside.width + words.width + LOOK_ROOM.0 + LOOK_ROOM.1,
                above: inside.above + LOOK_ROOM.2,
                below: inside.below + LOOK_ROOM.2,
                kind: Kind::Look(words, Box::new(inside)),
            }
        }
    };
    Ok(part)
}

/// The room above the returning rail for the count and its brace.
fn measure_brace(count: Option<&Words>) -> f64 {
    count.map_or(0., |_| 15.)
}

fn measure_notes(
    notes: &Notes,
    sketch: &mut Sketch<'_, '_>,
    looks: &Looks,
) -> Result<[Option<Words>; 2], RenderError> {
    let mut measure = |text: &Option<String>| {
        let words = text.as_deref().map(|text| sketch.words(text, &looks.note));
        words.transpose()
    };
    Ok([measure(&notes.above)?, measure(&notes.below)?])
}

fn measure_box(
    (frame, text): (Frame, &str),
    notes: &Notes,
    (sketch, looks): Tools<'_, '_, '_>,
) -> Result<Part, RenderError> {
    let name = looks.names.translate(text).unwrap_or(text);
    let words = sketch.plain_words(name, &looks.name)?;
    let notes = measure_notes(notes, sketch, looks)?;
    let [above, below] = notes.each_ref().map(|note| match note {
        Some(words) => words.height + NOTE_MARGIN.1 + NOTE_GAP,
        None => 0.,
    });
    let half = words.height / 2. + PADDING;
    let width = notes
        .iter()
        .flatten()
        .map(|note| note.width + NOTE_MARGIN.0)
        .fold(words.width + 2. * PADDING, f64::max);
    Ok(Part {
        width,
        above: half + above,
        below: half + below,
        kind: Kind::Box(frame, words, text.to_owned(), notes),
    })
}

fn measure_items(
    items: &[String],
    (sketch, looks): Tools<'_, '_, '_>,
) -> Result<(Vec<Words>, f64, f64), RenderError> {
    let words = items.iter().map(|item| {
        sketch.context.budget.item()?;
        sketch.plain_words(item, &looks.name)
    });
    let words = words.collect::<Result<Vec<_>, _>>()?;
    let width = words.iter().map(|words| words.width).fold(0., f64::max);
    let height = words.iter().map(|words| words.height).sum();
    Ok((words, width, height))
}

fn measure_group(items: &[String], tools: Tools<'_, '_, '_>) -> Result<Part, RenderError> {
    let (words, width, height) = measure_items(items, tools)?;
    Ok(Part {
        width: width + 2. * PADDING,
        above: height / 2.,
        below: height / 2.,
        kind: Kind::Group(words),
    })
}

fn measure_all_but(
    items: &[String],
    (sketch, looks): Tools<'_, '_, '_>,
) -> Result<Part, RenderError> {
    let sign = sketch.plain_words("^", &looks.name)?;
    let (words, width, height) = measure_items(items, (sketch, looks))?;
    Ok(Part {
        width: sign.width + width + 4. * PADDING,
        above: height.max(sign.height) / 2.,
        below: height.max(sign.height) / 2.,
        kind: Kind::AllBut(sign, words),
    })
}

fn measure_all(
    tiles: &[Tile],
    (sketch, looks): Tools<'_, '_, '_>,
) -> Result<Vec<Part>, RenderError> {
    tiles
        .iter()
        .map(|tile| measure(tile, sketch, looks))
        .collect()
}

fn measure_sequence(tiles: &[Tile], tools: Tools<'_, '_, '_>) -> Result<Part, RenderError> {
    let parts = measure_all(tiles, tools)?;
    let gaps = parts.len().saturating_sub(1) as f64 * SEQUENCE_GAP;
    Ok(Part {
        width: parts.iter().map(|part| part.width).sum::<f64>() + gaps,
        above: parts.iter().map(|part| part.above).fold(0., f64::max),
        below: parts.iter().map(|part| part.below).fold(0., f64::max),
        kind: Kind::Sequence(parts),
    })
}

fn measure_choice(tiles: &[Tile], tools: Tools<'_, '_, '_>) -> Result<Part, RenderError> {
    let parts = measure_all(tiles, tools)?;
    let above = parts.first().map_or(0., |part| part.above);
    let heights = parts.iter().map(|part| part.above + part.below);
    let gaps = parts.len().saturating_sub(1) as f64 * BRANCH_GAP;
    Ok(Part {
        width: parts.iter().map(|part| part.width).fold(0., f64::max) + 4. * BEND,
        above,
        below: heights.sum::<f64>() + gaps - above,
        kind: Kind::Choice(parts),
    })
}

/// Which way an arrow points.
#[derive(Clone, Copy)]
enum Way {
    Right,
    Left,
}

/// The corner of a bend, where its two rails would meet.
#[derive(Clone, Copy)]
enum Corner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

/// Draws measured tiles; `draw` takes the point where the rail enters.
pub(super) struct Pen<'l> {
    looks: &'l Looks,
    rail: Option<Stroke>,
    pub elements: Vec<Element>,
}

/// The words with their first baseline at `at`.
fn write_on(words: &Words, at: Point) -> Shape {
    words.at(Point::new(at.x, at.y + words.descent() - words.height))
}

impl<'l> Pen<'l> {
    pub fn new(looks: &'l Looks, thickness: f64) -> Self {
        let rail = stroke_of(&Style {
            line_thickness: thickness,
            ..looks.name.clone()
        });
        Self {
            looks,
            rail,
            elements: Vec::new(),
        }
    }

    /// Starts at an open circle and ends at a filled one.
    pub fn draw_between_circles(&mut self, part: &Part, line: f64) {
        let ink = self.looks.name.line_color;
        let end = part.width + 2. * LEAD;
        let radius = CIRCLE / 2.;
        let circle = |x: f64| area(x, line - radius, CIRCLE, CIRCLE);
        let start = draw_ellipse(circle(0.), Look::stroked(Stroke::solid(ink, 2.)));
        self.add("railroad-start", vec![start]);
        let stop = Look {
            fill: Some(ink.into()),
            stroke: Some(Stroke::solid(ink, 1.)),
        };
        self.add(
            "railroad-end",
            vec![draw_ellipse(circle(end - radius), stop)],
        );
        let first = self.draw_rail(Point::new(CIRCLE, line), LEAD, Some((Way::Right, 0.5)));
        self.add("railroad-rail", first);
        self.draw(part, Point::new(LEAD, line));
        let last = Point::new(end - LEAD, line);
        let last = self.draw_rail(last, end - radius, Some((Way::Right, 0.5)));
        self.add("railroad-rail", last);
    }

    pub fn draw(&mut self, part: &Part, at: Point) {
        match &part.kind {
            Kind::Empty => {}
            Kind::Box(frame, words, name, notes) => {
                self.draw_named(part, at, (*frame, words, name, notes))
            }
            Kind::Group(items) => self.draw_group(part, at, items),
            Kind::AllBut(sign, items) => self.draw_all_but(part, at, (sign, items)),
            Kind::Sequence(parts) => self.draw_sequence(parts, at),
            Kind::Choice(parts) => self.draw_choice(part, parts, at),
            Kind::Optional(inside, notes) => self.draw_optional(part, at, (inside, notes)),
            Kind::Repeat(inside, count) => self.draw_repeat(part, at, (inside, count.as_ref())),
            Kind::Not(words, inside) => {
                let text = write_on(words, Point::new(at.x + 3., at.y + words.descent() + 1.));
                self.add("railroad-not", vec![text]);
                self.draw(inside, Point::new(at.x + words.width + 8., at.y));
            }
            Kind::Named(words, inside) => self.draw_named_group(part, at, (words, inside)),
            Kind::Look(words, inside) => {
                let frame = area(at.x, at.y - part.above, part.width, part.above + part.below);
                let stroke = Stroke::solid(self.looks.name.line_color, 1.).with_dash(vec![2., 3.]);
                let text = Point::new(at.x + LOOK_ROOM.0, at.y + words.descent() + 2.);
                let shapes = vec![
                    draw_box(frame, 15., Look::stroked(stroke)),
                    write_on(words, text),
                ];
                self.add("railroad-look", shapes);
                self.draw(inside, Point::new(at.x + LOOK_ROOM.0 + words.width, at.y));
            }
        }
    }

    fn add(&mut self, kind: &'static str, shapes: Vec<Shape>) {
        self.elements.push(Element {
            shapes,
            ..Element::new("", kind)
        });
    }

    fn draw_named(
        &mut self,
        part: &Part,
        at: Point,
        (frame, words, name, notes): (Frame, &Words, &str, &[Option<Words>; 2]),
    ) {
        let (width, height) = (words.width + 2. * PADDING, words.height + 2. * PADDING);
        let left = at.x + (part.width - width) / 2.;
        let bounds = area(left, at.y - height / 2., width, height);
        let ink = self.looks.name.line_color;
        let (kind, radius, look) = match frame {
            Frame::Name => {
                let look = Look {
                    fill: fill_of(&self.looks.name),
                    stroke: Some(Stroke::solid(ink, 1.5)),
                };
                ("railroad-reference", 5., look)
            }
            Frame::Literal => (
                "railroad-terminal",
                0.,
                Look::stroked(Stroke::solid(ink, 0.5)),
            ),
            Frame::Special => {
                let stroke = Stroke::solid(ink, 1.).with_dash(vec![5., 5.]);
                ("railroad-special", 0., Look::stroked(stroke))
            }
        };
        let text = words.at(Point::new(left + PADDING, bounds.y + PADDING));
        self.elements.push(Element {
            name: name.to_owned(),
            shapes: vec![draw_box(bounds, radius, look), text],
            ..Element::new("", kind)
        });
        if part.width > width {
            let arrow = Some((Way::Right, 0.5));
            let mut rails = self.draw_rail(at, left, arrow);
            let right = Point::new(left + width, at.y);
            rails.extend(self.draw_rail(right, at.x + part.width, arrow));
            self.add("railroad-rail", rails);
        }
        let [above, below] = notes;
        let middle = at.x + part.width / 2.;
        if let Some(words) = above {
            let top = Point::new(
                middle - (words.width + NOTE_MARGIN.0) / 2.,
                at.y - part.above,
            );
            self.draw_pointing(words, top, bounds.y);
        }
        if let Some(words) = below {
            let bottom = at.y + part.below - words.height - NOTE_MARGIN.1;
            let top = Point::new(middle - (words.width + NOTE_MARGIN.0) / 2., bottom);
            self.draw_pointing(words, top, bounds.y + bounds.height);
        }
    }

    /// A note with a wedge that ends at the height `tip`.
    fn draw_pointing(&mut self, words: &Words, at: Point, tip: f64) {
        let (width, height) = (words.width + NOTE_MARGIN.0, words.height + NOTE_MARGIN.1);
        let middle = at.x + width / 2.;
        let points_down = tip > at.y;
        let base = if points_down { at.y + height } else { at.y };
        let wedge = [-WEDGE, WEDGE].map(|side| Point::new(middle + side, base));
        let wedge = [wedge[0], Point::new(middle, tip), wedge[1]];
        let sheet = draw_note(at, words, &self.looks.note);
        let outline = |corners: Vec<Point>| draw_polygon(&corners, look_of(&self.looks.note));
        let corner = |x: f64, y: f64| Point::new(at.x + x, at.y + y);
        let top = [corner(width, NOTE_FOLD), corner(width - NOTE_FOLD, 0.)];
        let (left, right) = (
            [corner(0., 0.), corner(0., height)],
            [corner(width, height)],
        );
        let corners = if points_down {
            [&left[..], &wedge, &right, &top, &left[..1]].concat()
        } else {
            let back: Vec<_> = wedge.into_iter().rev().collect();
            [&left[..], &right, &top, &back, &left[..1]].concat()
        };
        let shapes = [outline(corners)]
            .into_iter()
            .chain(sheet.into_iter().skip(1));
        self.add("railroad-note", shapes.collect());
    }

    fn draw_items(&self, items: &[Words], at: Point, width: f64) -> Vec<Shape> {
        let stroke = Stroke::solid(self.looks.name.line_color, 0.3);
        let mut shapes = Vec::with_capacity(2 * items.len());
        let mut y = at.y;
        for (index, words) in items.iter().enumerate() {
            shapes.push(words.at(Point::new(at.x + PADDING, y)));
            if index > 0 {
                let line = [Point::new(at.x, y), Point::new(at.x + width, y)];
                shapes.push(draw_line(&line, stroke.clone()));
            }
            y += words.height;
        }
        shapes
    }

    fn dashed(&self) -> Look {
        Look::stroked(Stroke::solid(self.looks.name.line_color, 1.).with_dash(vec![5., 5.]))
    }

    fn draw_group(&mut self, part: &Part, at: Point, items: &[Words]) {
        let corner = Point::new(at.x, at.y - part.above);
        let frame = area(corner.x, corner.y, part.width, part.above + part.below);
        let items = self.draw_items(items, corner, part.width);
        let frame = draw_box(frame, 0., self.dashed());
        self.add("railroad-class", [frame].into_iter().chain(items).collect());
    }

    fn draw_all_but(&mut self, part: &Part, at: Point, (sign, items): (&Words, &[Words])) {
        let edge = sign.width + 2. * PADDING;
        let corner = Point::new(at.x + edge, at.y - part.above);
        let width = part.width - edge;
        let frame = area(corner.x, corner.y, width, part.above + part.below);
        let top = at.y - sign.height / 2.;
        let bottom = top + sign.height;
        let sides = [
            (corner.x, top),
            (at.x, top),
            (at.x, bottom),
            (corner.x, bottom),
        ];
        let sides = sides.map(|(x, y)| Point::new(x, y));
        let dashes = Stroke::solid(self.looks.name.line_color, 1.).with_dash(vec![5., 5.]);
        let shapes = [
            draw_box(frame, 0., self.dashed()),
            draw_line(&sides, dashes),
            sign.at(Point::new(at.x + PADDING, top)),
        ];
        // PlantUML draws the lines between the characters as wide as the sign.
        let items = self.draw_items(items, corner, edge);
        self.add("railroad-class", shapes.into_iter().chain(items).collect());
    }

    fn draw_named_group(&mut self, part: &Part, at: Point, (words, inside): (&Words, &Part)) {
        let top = at.y - part.above;
        let name = area(at.x, top - words.height, words.width + 10., words.height);
        let shapes = vec![
            fill_box(
                area(at.x, top, part.width, part.above + part.below),
                NAMED_BACK,
            ),
            fill_box(name, NAMED_BACK),
            write_on(words, Point::new(at.x + 5., top)),
        ];
        self.add("railroad-group", shapes);
        let left = at.x + (part.width - inside.width) / 2.;
        let mut rails = self.draw_rail(at, left, None);
        let right = Point::new(left + inside.width, at.y);
        rails.extend(self.draw_rail(right, at.x + part.width, None));
        self.add("railroad-rail", rails);
        self.draw(inside, Point::new(left, at.y));
    }

    fn draw_sequence(&mut self, parts: &[Part], at: Point) {
        let mut x = at.x;
        for (index, part) in parts.iter().enumerate() {
            if index > 0 {
                let arrow = Some((Way::Right, 0.5));
                let rail = self.draw_rail(Point::new(x, at.y), x + SEQUENCE_GAP, arrow);
                self.add("railroad-rail", rail);
                x += SEQUENCE_GAP;
            }
            self.draw(part, Point::new(x, at.y));
            x += part.width;
        }
    }

    fn draw_choice(&mut self, whole: &Part, parts: &[Part], at: Point) {
        let (left, right) = (at.x + BEND, at.x + whole.width - BEND);
        let start = left + BEND;
        let mut rails = Vec::new();
        let mut top = at.y - whole.above;
        let mut line = at.y;
        for (index, part) in parts.iter().enumerate() {
            line = top + part.above;
            top += part.above + part.below + BRANCH_GAP;
            let end = Point::new(start + part.width, line);
            if index == 0 {
                rails.extend(self.draw_rail(at, start, None));
                rails.extend(self.draw_rail(end, at.x + whole.width, None));
            } else {
                rails.extend(self.draw_bend(Corner::BottomLeft, Point::new(left, line), BEND));
                rails.extend(self.draw_rail(end, right - BEND, Some((Way::Right, 0.5))));
                rails.extend(self.draw_bend(Corner::BottomRight, Point::new(right, line), BEND));
            }
            self.draw(part, Point::new(start, line));
        }
        rails.extend(self.draw_bend(Corner::TopRight, Point::new(left, at.y), BEND));
        rails.extend(self.draw_bend(Corner::TopLeft, Point::new(right, at.y), BEND));
        for x in [left, right] {
            rails.extend(self.draw_drop(x, at.y + BEND, line - BEND));
        }
        self.add("railroad-choice", rails);
    }

    /// The part hangs below a rail that passes it.
    fn draw_optional(
        &mut self,
        whole: &Part,
        at: Point,
        (inside, notes): (&Part, &[Option<Words>; 2]),
    ) {
        let end = at.x + whole.width;
        let line = at.y + OPTIONAL_ROOM.1 + inside.above;
        let mut rails = self.draw_rail(at, end, Some((Way::Right, 0.4)));
        let below = |x: f64| Point::new(x, line);
        rails.extend(self.draw_slope(at, below(at.x + OPTIONAL_ROOM.0)));
        rails.extend(self.draw_slope(below(end - OPTIONAL_ROOM.0), Point::new(end, at.y)));
        self.add("railroad-bypass", rails);
        self.draw(inside, Point::new(at.x + OPTIONAL_ROOM.0, line));
        let [above, below] = notes;
        let middle = at.x + whole.width / 2.;
        let bottom = at.y + whole.below;
        let above = above.iter().map(|words| (words, at.y - whole.above));
        let below = below.iter();
        let below = below.map(|words| (words, bottom - words.height - NOTE_MARGIN.1));
        for (words, top) in above.chain(below) {
            let left = middle - (words.width + NOTE_MARGIN.0) / 2.;
            let note = draw_note(Point::new(left, top), words, &self.looks.note);
            self.add("railroad-note", note);
        }
    }

    /// A rail leads back above the part.
    fn draw_repeat(&mut self, whole: &Part, at: Point, (inside, count): (&Part, Option<&Words>)) {
        let end = at.x + whole.width;
        let back = at.y - whole.above + measure_brace(count) + 5.;
        let (left, right) = (at.x + REPEAT_BEND, end - REPEAT_BEND);
        let start = at.x + (whole.width - inside.width) / 2.;
        let mut rails = self.draw_rail(at, start, None);
        rails.extend(self.draw_rail(Point::new(start + inside.width, at.y), end, None));
        rails.extend(self.draw_bend(Corner::BottomLeft, Point::new(left, at.y), REPEAT_BEND));
        rails.extend(self.draw_bend(Corner::BottomRight, Point::new(right, at.y), REPEAT_BEND));
        self.add("railroad-rail", rails);
        let from = Point::new(at.x + REPEAT_ROOM.0, back);
        let mut rails = self.draw_rail(from, end - REPEAT_ROOM.0, Some((Way::Left, 0.6)));
        rails.extend(self.draw_bend(Corner::TopLeft, Point::new(left, back), REPEAT_BEND));
        rails.extend(self.draw_bend(Corner::TopRight, Point::new(right, back), REPEAT_BEND));
        for x in [left, right] {
            rails.extend(self.draw_drop(x, back + REPEAT_BEND, at.y - REPEAT_BEND));
        }
        self.add("railroad-return", rails);
        if let Some(words) = count {
            let top = at.y - whole.above;
            let x = at.x + (whole.width - words.width) / 2.;
            let brace = Point::new(at.x, top + 10.);
            let mut shapes = vec![write_on(words, Point::new(x, top + words.descent()))];
            shapes.extend(self.draw_brace(brace, whole.width));
            self.add("railroad-repeat-bound", shapes);
        }
        self.draw(inside, Point::new(start, at.y));
    }

    fn draw_brace(&self, at: Point, width: f64) -> Vec<Shape> {
        const BOW: f64 = 5.;
        let (middle, end) = (at.x + width / 2., at.x + width);
        let bends = [
            (Corner::TopLeft, at.x),
            (Corner::BottomRight, middle),
            (Corner::BottomLeft, middle),
            (Corner::TopRight, end),
        ];
        let Some(stroke) = self.rail.clone() else {
            return Vec::new();
        };
        let thin = Stroke {
            width: 0.5,
            ..stroke
        };
        let bends = bends.map(|(corner, x)| bend(corner, Point::new(x, at.y), BOW));
        let bends = bends.into_iter().map(|bend| draw_path(bend, thin.clone()));
        let arms = [(at.x + BOW, middle - BOW), (middle + BOW, end - BOW)];
        let arms = arms.into_iter().map(|(from, to)| {
            draw_line(
                &[Point::new(from, at.y), Point::new(to, at.y)],
                thin.clone(),
            )
        });
        bends.chain(arms).collect()
    }

    /// A level rail to `end`, with an arrow some way along it unless it is too short.
    fn draw_rail(&self, from: Point, end: f64, arrow: Option<(Way, f64)>) -> Vec<Shape> {
        let Some(stroke) = self.rail.clone().filter(|_| end > from.x) else {
            return Vec::new();
        };
        let line = draw_line(&[from, Point::new(end, from.y)], stroke);
        let arrow =
            arrow.filter(|(way, _)| matches!(way, Way::Left) || end > from.x + LEAST_FOR_ARROW);
        let arrow = arrow.map(|(way, share)| {
            let x = from.x * (1. - share) + end * share - 2.;
            let tip = match way {
                Way::Right => x + 6.,
                Way::Left => x - 6.,
            };
            // A path that starts in the middle of its back and returns there.
            let points = [(x, 0.), (x, -3.), (tip, 0.), (x, 3.), (x, 0.)]
                .map(|(x, y)| Point::new(x, from.y + y));
            draw_polygon(&points, Look::filled(self.looks.name.line_color))
        });
        [line].into_iter().chain(arrow).collect()
    }

    fn draw_drop(&self, x: f64, from: f64, to: f64) -> Option<Shape> {
        let stroke = self.rail.clone().filter(|_| to > from)?;
        Some(draw_line(&[Point::new(x, from), Point::new(x, to)], stroke))
    }

    fn draw_bend(&self, corner: Corner, at: Point, size: f64) -> Option<Shape> {
        Some(draw_path(bend(corner, at, size), self.rail.clone()?))
    }

    /// Leaves `from` level, turns, and arrives level.
    fn draw_slope(&self, from: Point, to: Point) -> Option<Shape> {
        const PULL: f64 = 9.;
        let middle = Point::new((from.x + to.x) / 2., (from.y + to.y) / 2.);
        let turn = (to.y - from.y).signum() * PULL;
        let segments = vec![
            Segment::MoveTo(from),
            Segment::CubicTo {
                control1: Point::new(from.x + PULL, from.y),
                control2: Point::new(middle.x, middle.y - turn),
                to: middle,
            },
            Segment::CubicTo {
                control1: Point::new(middle.x, middle.y + turn),
                control2: Point::new(to.x - PULL, to.y),
                to,
            },
        ];
        Some(draw_path(segments, self.rail.clone()?))
    }
}

fn draw_path(segments: Vec<Segment>, stroke: Stroke) -> Shape {
    Shape::Drawn(scene::Shape::Path(Path {
        segments,
        style: Look::stroked(stroke),
    }))
}

/// `CornerCurved`: a quarter turn whose sides would meet at `at`.
fn bend(corner: Corner, at: Point, size: f64) -> Vec<Segment> {
    let level = |x: f64| Point::new(at.x + x, at.y);
    if let Corner::TopRight = corner {
        // The only one that starts at its level side.
        let control2 = Point::new(at.x, at.y + size / 4.);
        let to = Point::new(at.x, at.y + size);
        return vec![
            Segment::MoveTo(level(-size)),
            Segment::CubicTo {
                control1: level(-size / 4.),
                control2,
                to,
            },
        ];
    }
    let (across, along) = match corner {
        Corner::TopLeft => (size, size),
        Corner::TopRight => (-size, size),
        Corner::BottomLeft => (size, -size),
        Corner::BottomRight => (-size, -size),
    };
    let curve = Segment::CubicTo {
        control1: Point::new(at.x, at.y + along / 4.),
        control2: level(across / 4.),
        to: level(across),
    };
    let start = Segment::MoveTo(Point::new(at.x, at.y + along));
    vec![start, curve]
}
