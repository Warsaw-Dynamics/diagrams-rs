//! JSON, YAML and HCL as linked tables. Follows PlantUML MIT jsondiagram.TextBlockJson,
//! jsondiagram.JsonCurve and jsondiagram.Arrow. Copyright 2009-2024 Arnaud Roques.
mod arrange;
pub(super) mod hcl;
mod highlight;
mod linked;
mod value;
pub(super) mod yaml;

pub(super) use value::Value;

use super::{
    budget::Budget,
    kit::{
        Input,
        draw::{Sketch, Words, area, draw_box, draw_ellipse, draw_line, fill_of, stroke_of},
    },
    klimt::{Limits, find_element_limits},
    parser,
    sketch::{Element, Frame, Point, Rect, Shape},
    style::{Alignment, Query, Style},
};
use crate::{
    RenderError,
    scene::{self, Path, Segment, Style as Look},
};
use arrange::Hanging;
use highlight::Highlight;
use linked::Linked;

/// Around the text of a cell.
const MARGIN: (f64, f64) = (5., 2.);
/// Of a box without rows.
const EMPTY: (f64, f64) = (30., 15.);
const PAGE_MARGIN: f64 = 10.;
/// From the spot at which a link starts to the edge of its row.
const SPOT: f64 = 13.;

type Messages = Result<Vec<String>, RenderError>;

pub(super) fn draw_json(input: &Input<'_>, sketch: &mut Sketch<'_, '_>) -> Messages {
    let value = parser::json::parse(input.body.clone(), sketch.context.budget)?;
    draw(&value, "jsonDiagram", (input, sketch))?;
    Ok(Vec::new())
}

pub(super) fn draw_yaml(input: &Input<'_>, sketch: &mut Sketch<'_, '_>) -> Messages {
    let (value, messages) = yaml::read(&input.body, sketch.context.budget)?;
    draw(&value, "yamlDiagram", (input, sketch))?;
    Ok(messages)
}

pub(super) fn draw_hcl(input: &Input<'_>, sketch: &mut Sketch<'_, '_>) -> Messages {
    let document = parser::hcl::parse(input.body.clone(), sketch.context.budget)?;
    let value = hcl::lower(document, sketch.context.budget)?;
    draw(&value, "yamlDiagram", (input, sketch))?;
    Ok(Vec::new())
}

fn draw(
    value: &Value,
    diagram: &'static str,
    (input, sketch): (&Input<'_>, &mut Sketch<'_, '_>),
) -> Result<(), RenderError> {
    let highlights = input.preamble.highlights.iter();
    let highlights = highlights.map(|text| highlight::read(text)).collect();
    let tables = list_tables(value, highlights, (sketch, diagram))?;
    let Linked { bounds, links } = place(&tables, sketch.context.budget)?;
    let looks = Looks::find(sketch, diagram);
    for (index, table) in tables.iter().enumerate() {
        if !table.rows.is_empty() {
            sketch.scene.reserve(bounds[index]);
        }
        for element in table.draw(index, bounds[index], &looks) {
            sketch.add_element(element)?;
        }
    }
    let parents = tables.iter().filter_map(|table| table.parent);
    for (index, ((parent, row), link)) in parents.zip(&links).enumerate() {
        sketch.add_element(Element {
            owner: format!("d{parent}r{row}"),
            target: format!("d{}", index + 1),
            shapes: link.draw(&looks.arrow),
            ..Element::new(format!("de{parent}r{row}"), "data-link")
        })?;
    }
    let limits = find_element_limits(&sketch.scene.elements, sketch.context.budget)?;
    let limits = limits.union(sketch.scene.space).union(Limits::ZERO);
    sketch.scene.frame = Some(Frame::new(limits.width(), limits.height(), PAGE_MARGIN));
    Ok(())
}

/// As dot places the tables, or in plain columns when there are too many for it.
fn place(tables: &[Table], budget: &mut Budget) -> Result<Linked, RenderError> {
    if let Some(linked) = linked::place(tables, budget)? {
        return Ok(linked);
    }
    let boxes: Vec<Hanging> = tables.iter().map(|table| table.hang(tables)).collect();
    arrange::place(&boxes, budget)
}

struct Row {
    name: String,
    kind: &'static str,
    /// Arrays have no keys.
    key: Option<Words>,
    /// A sign, such as a tick, may stand before the text.
    value: [Words; 2],
    /// The background of a highlighted row.
    mark: Option<Style>,
}

/// An object or an array.
struct Table {
    kind: &'static str,
    /// The table and the row this one belongs to.
    parent: Option<(usize, usize)>,
    rows: Vec<Row>,
    key_width: f64,
    value_width: f64,
}

struct Looks {
    node: Style,
    separator: Style,
    arrow: Style,
}

impl Looks {
    fn find(sketch: &Sketch<'_, '_>, diagram: &str) -> Self {
        Self {
            node: sketch.skin.find(&[diagram, "node"]),
            separator: sketch.skin.find(&[diagram, "node", "separator"]),
            arrow: sketch.skin.find(&[diagram, "arrow"]),
        }
    }
}

/// Every table before the ones that belong to its rows.
fn list_tables(
    root: &Value,
    highlights: Vec<Highlight<'_>>,
    (sketch, diagram): (&mut Sketch<'_, '_>, &'static str),
) -> Result<Vec<Table>, RenderError> {
    let blank = Value::String(" ".into());
    let is_empty = root.is_container() && list_members(root).is_empty();
    let root = if is_empty { &blank } else { root };
    let mut tables: Vec<Table> = Vec::new();
    let mut waiting = vec![(root, None, highlights)];
    while let Some((value, parent, highlights)) = waiting.pop() {
        let index = tables.len();
        let mut rows = Vec::new();
        let mut inside = Vec::new();
        for (key, child, is_named) in list_members(value) {
            sketch.context.budget.item()?;
            sketch.context.budget.charge(highlights.len() + 1)?;
            let mark = highlights.iter().find(|highlight| highlight.marks(&key));
            let find = |names: &[&str]| {
                let marked = mark.map(|_| "highlight");
                let names: Vec<&str> = names.iter().copied().chain(marked).collect();
                let stereotype = mark.and_then(|mark| mark.stereotype);
                let query = Query::new(&names).with_stereotypes(stereotype.as_slice());
                sketch.skin.style(&query)
            };
            let (header, plain) = (find(&[diagram, "node", "header"]), find(&[diagram, "node"]));
            let (sign, text) = child.display();
            let named = is_named.then(|| sketch.words(&prepare(&key), &header));
            rows.push(Row {
                kind: child.kind(),
                key: named.transpose()?,
                value: [
                    sketch.words(sign, &plain)?,
                    sketch.words(&prepare(text), &plain)?,
                ],
                mark: mark.map(|_| plain),
                name: key.clone(),
            });
            if child.is_container() {
                let below = highlights
                    .iter()
                    .filter_map(|highlight| highlight.below(&key));
                inside.push((child, Some((index, rows.len() - 1)), below.collect()));
            }
        }
        waiting.extend(inside.into_iter().rev());
        tables.push(Table::new(value.kind(), parent, rows));
    }
    Ok(tables)
}

/// Underscores, line breaks and what opens a list or a table mean nothing in a cell.
fn prepare(text: &str) -> String {
    if text.is_empty() {
        return " ".into();
    }
    let mut prepared = String::with_capacity(text.len() + 1);
    if text.starts_with(['*', '#', '|', '=', '-', '.'])
        && !text.starts_with("**")
        && !text.starts_with("--")
    {
        prepared.push('~');
    }
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        match (ch, chars.peek()) {
            ('\\', Some('n' | 'r')) => {
                chars.next();
                prepared.push_str("\\n");
            }
            ('\\', Some('t')) | ('\t', _) => {
                if ch == '\\' {
                    chars.next();
                }
                prepared.push_str("        ");
            }
            ('\\', next) => {
                if next == Some(&'\\') {
                    chars.next();
                }
                prepared.push_str("\\\\");
            }
            ('_', Some('_')) => prepared.push_str("~_"),
            ('\n' | '\r', _) => prepared.push(' '),
            (ch, _) if ch.is_control() => {}
            (ch, _) => prepared.push(ch),
        }
    }
    prepared
}

/// The names and values of the rows, and whether the names are shown.
fn list_members(value: &Value) -> Vec<(String, &Value, bool)> {
    match value {
        Value::Object(members) => {
            let members = members.iter();
            members
                .map(|(key, value)| (key.clone(), value, true))
                .collect()
        }
        Value::Array(values) => {
            let values = values.iter().enumerate();
            values
                .map(|(index, value)| (index.to_string(), value, false))
                .collect()
        }
        scalar => vec![("0".into(), scalar, false)],
    }
}

impl Row {
    fn height(&self) -> f64 {
        let words = self.key.iter().chain(&self.value);
        words.map(|words| words.height).fold(0., f64::max) + 2. * MARGIN.1
    }
}

impl Table {
    fn new(kind: &'static str, parent: Option<(usize, usize)>, rows: Vec<Row>) -> Self {
        let keys = rows.iter().filter_map(|row| row.key.as_ref());
        let keys = keys.map(|words| words.width + 2. * MARGIN.0);
        let values = rows.iter();
        let values = values.map(|row| row.value[0].width + row.value[1].width + 2. * MARGIN.0);
        Self {
            key_width: keys.fold(0., f64::max),
            value_width: values.fold(0., f64::max),
            kind,
            parent,
            rows,
        }
    }

    fn is_map(&self) -> bool {
        self.rows.iter().any(|row| row.key.is_some())
    }

    fn size(&self) -> (f64, f64) {
        if self.rows.is_empty() {
            return EMPTY;
        }
        let height = self.rows.iter().map(Row::height).sum();
        (self.key_width + self.value_width, height)
    }

    fn middle_of(&self, row: usize) -> f64 {
        let above: f64 = self.rows[..row].iter().map(Row::height).sum();
        above + self.rows[row].height() / 2.
    }

    fn hang(&self, tables: &[Self]) -> Hanging {
        let (width, height) = self.size();
        let place = |(parent, row): (usize, usize)| (parent, tables[parent].middle_of(row));
        Hanging {
            width,
            height,
            parent: self.parent.map(place),
        }
    }

    /// The box, then its rows, then its outline.
    fn draw(&self, index: usize, bounds: Rect, looks: &Looks) -> Vec<Element> {
        let kind = match self.kind {
            "object" => "data-object",
            "array" => "data-array",
            _ => "data-scalar",
        };
        let radius = looks.node.round_corner / 2.;
        let back = fill_of(&looks.node);
        let sheet = back.map(|brush| draw_box(bounds, radius, Look::filled(brush)));
        let owner = self.parent.map(|(parent, row)| format!("d{parent}r{row}"));
        let sheet = Element {
            owner: owner.unwrap_or_default(),
            shapes: sheet.into_iter().collect(),
            ..Element::new(format!("d{index}"), kind)
        };
        let mut rows = Vec::with_capacity(self.rows.len());
        let mut y = bounds.y;
        for (place, row) in self.rows.iter().enumerate() {
            let strip = area(bounds.x, y, bounds.width, row.height());
            rows.push(Element {
                name: row.name.clone(),
                owner: format!("d{index}"),
                shapes: self.draw_row(place, strip, looks),
                ..Element::new(format!("d{index}r{place}"), name_kind(row.kind))
            });
            y += strip.height;
        }
        let outline = stroke_of(&looks.node);
        let outline = outline.map(|stroke| draw_box(bounds, radius, Look::stroked(stroke)));
        let outline = Element {
            owner: format!("d{index}"),
            shapes: outline.into_iter().collect(),
            ..Element::new("", "data-outline")
        };
        [sheet].into_iter().chain(rows).chain([outline]).collect()
    }

    fn draw_row(&self, index: usize, strip: Rect, looks: &Looks) -> Vec<Shape> {
        let row = &self.rows[index];
        let (left, right) = (strip.x, strip.x + strip.width);
        let mark = row.mark.as_ref().and_then(fill_of);
        let inside = area(left + 1.5, strip.y, strip.width - 2., strip.height);
        let mark = mark.map(|brush| draw_box(inside, 2., Look::inked(brush)));
        let stroke = stroke_of(&looks.separator);
        let line = |from: Point, to: Point| {
            let stroke = stroke.clone()?;
            Some(draw_line(&[from, to], stroke))
        };
        let above =
            (index > 0).then(|| line(Point::new(left, strip.y), Point::new(right, strip.y)));
        let middle = left + self.key_width;
        let beside = row.key.as_ref().and_then(|_| {
            let bottom = strip.y + strip.height;
            line(Point::new(middle, strip.y), Point::new(middle, bottom))
        });
        let align = |words: f64, room: f64| shift(looks.node.align, words + 2. * MARGIN.0, room);
        let at = |words: &Words, x: f64| words.at(Point::new(x + MARGIN.0, strip.y + MARGIN.1));
        let key = row.key.as_ref();
        let key = key.map(|words| at(words, left + align(words.width, self.key_width)));
        let [sign, text] = &row.value;
        let start = middle + align(sign.width + text.width, self.value_width);
        let sign_shape = (sign.width > 0.).then(|| at(sign, start));
        let text = (text.width > 0.).then(|| at(text, start + sign.width));
        let words = key.into_iter().chain(sign_shape).chain(text);
        mark.into_iter()
            .chain(above.flatten())
            .chain(beside)
            .chain(words)
            .collect()
    }
}

/// How far a thing stands from the left edge of its room.
fn shift(align: Alignment, width: f64, room: f64) -> f64 {
    match align {
        Alignment::Left => 0.,
        Alignment::Center => (room - width) / 2.,
        Alignment::Right => room - width,
    }
}

fn name_kind(kind: &str) -> &'static str {
    match kind {
        "object" => "data-row-object",
        "array" => "data-row-array",
        "number" => "data-row-number",
        "boolean" => "data-row-boolean",
        "null" => "data-row-null",
        _ => "data-row-string",
    }
}

/// A row of cubic curves from a row of a table, and the tip of the arrow after them.
struct Link {
    points: Vec<Point>,
    tip: Point,
}

impl Link {
    fn draw(&self, style: &Style) -> Vec<Shape> {
        let Some(stroke) = stroke_of(style) else {
            return Vec::new();
        };
        let [first, second, ..] = self.points[..] else {
            return Vec::new();
        };
        let spot = move_from(first, second, -SPOT);
        let curves = self.points[1..]
            .as_chunks::<3>()
            .0
            .iter()
            .map(|points| Segment::CubicTo {
                control1: points[0],
                control2: points[1],
                to: points[2],
            });
        let start = [Segment::MoveTo(spot), Segment::LineTo(first)];
        let line = Shape::Drawn(scene::Shape::Path(Path {
            segments: start.into_iter().chain(curves).collect(),
            style: Look::stroked(stroke),
        }));
        let head = Path {
            segments: self.shape_head(),
            style: Look::filled(style.line_color),
        };
        vec![
            line,
            Shape::Drawn(scene::Shape::Path(head)),
            draw_ellipse(
                area(spot.x - 3., spot.y - 3., 6., 6.),
                Look::inked(style.line_color),
            ),
        ]
    }

    /// `Arrow.drawArrow`.
    fn shape_head(&self) -> Vec<Segment> {
        let (from, tip) = (self.points[self.points.len() - 1], self.tip);
        let (along, across) = (tip.x - from.x, tip.y - from.y);
        let aside = |share: f64| Point::new(from.x + across * share, from.y - along * share);
        let notch = Point::new(from.x + along * 0.3, from.y + across * 0.3);
        vec![
            Segment::MoveTo(aside(-0.4)),
            Segment::LineTo(notch),
            Segment::LineTo(aside(0.4)),
            Segment::LineTo(tip),
            Segment::LineTo(aside(-0.4)),
            Segment::Close,
        ]
    }
}

/// The point `length` from `from` in the direction of `toward`.
fn move_from(from: Point, toward: Point, length: f64) -> Point {
    let (dx, dy) = (toward.x - from.x, toward.y - from.y);
    let full = f64::hypot(dx, dy);
    if full == 0. {
        return from;
    }
    Point::new(from.x + dx / full * length, from.y + dy / full * length)
}
