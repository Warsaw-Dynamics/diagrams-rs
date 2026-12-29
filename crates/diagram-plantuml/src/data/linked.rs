//! Boxes and links placed by dot, turned by a quarter. Follows PlantUML MIT jsondiagram.SmetanaForJson,
//! jsondiagram.JsonCurve and jsondiagram.Mirror. Copyright 2009-2024 Arnaud Roques.
use super::{Link, Table};
use crate::{
    RenderError,
    budget::Budget,
    kit::clip::{Ending, cut_row},
    sketch::{Point, Rect},
};
use graphviz_layout::{
    Graph, GraphKind, GvResult, Layout, NodeId, PlacedEdge, PlacedNode, Pointf, SpanMetrics,
    TextFont, TextMeasurer,
};

/// Of a box without rows, which takes no part in the layout but for this.
const EMPTY_DEPTH: f64 = 16.;
const POINTS: f64 = 72.;
/// Dot makes a record's node a point deeper than the record, at which links end.
const INSET: f64 = 0.5;
/// The length of an arrow.
const ARROW: f64 = 7.5;

/// The boxes, and the link to every box but the first.
pub(super) struct Linked {
    pub bounds: Vec<Rect>,
    pub links: Vec<Link>,
}

/// `None` when the graph is more than dot can take.
pub(super) fn place(tables: &[Table], budget: &mut Budget) -> Result<Option<Linked>, RenderError> {
    budget.charge(tables.len())?;
    let control = budget.control.clone();
    let layout = build(tables).and_then(|mut graph| {
        graph.set_cancel(move || control.checkpoint().is_err());
        graph.lay_out()
    });
    budget.checkpoint()?;
    Ok(layout.ok().and_then(|layout| read(&layout, tables)))
}

fn build(tables: &[Table]) -> GvResult<Graph> {
    let mut graph = Graph::new("g", GraphKind::Directed)?;
    graph.set_measurer(FieldSizes);
    let root = graph.root();
    graph.set_node_default(root, "shape", "record")?;
    graph.set_node_default(root, "margin", "0,0")?;
    // Links end at boxes and arrows as in the older dot of PlantUML, see `shorten`.
    graph.set_edge_default(root, "headclip", "false")?;
    graph.set_edge_default(root, "arrowhead", "none")?;
    let mut nodes: Vec<NodeId> = Vec::with_capacity(tables.len());
    for (index, table) in tables.iter().enumerate() {
        let node = graph.add_node(root, &format!("N{index}"))?;
        let (width, height) = if table.rows.is_empty() {
            (EMPTY_DEPTH, super::EMPTY.1)
        } else {
            table.size()
        };
        graph.set(
            node,
            "height",
            (width.round() / POINTS).to_string().as_str(),
        )?;
        graph.set(node, "width", (height / POINTS).to_string().as_str())?;
        let label = if table.rows.is_empty() {
            write_size(0., 0.)
        } else {
            write_label(table)
        };
        graph.set(node, "label", label.as_str())?;
        if let Some((parent, row)) = table.parent {
            let edge = graph.add_edge(root, nodes[parent], node, None)?;
            if starts_in_middle(&tables[parent]) {
                graph.set(edge, "tailclip", "false")?;
            } else {
                graph.set(edge, "tailport", format!("P{row}").as_str())?;
            }
        }
        nodes.push(node);
    }
    Ok(graph)
}

/// The rows as fields of a record, side by side because the graph is turned.
fn write_label(table: &Table) -> String {
    let (width, height) = table.size();
    let is_map = table.is_map();
    let depth = if is_map {
        table.value_width.round()
    } else {
        width.round()
    };
    let mut fields = Vec::with_capacity(2 * table.rows.len() + 1);
    let mut end = -height / 2.;
    for (index, (middle, reach)) in find_middles(table).into_iter().enumerate() {
        fields.push(write_size((middle - reach - end).max(0.), depth));
        fields.push(format!("<P{index}>{}", write_size(2. * reach, depth)));
        end = middle + reach;
    }
    fields.push(write_size((height / 2. - end).max(0.), depth));
    let fields = fields.join("|");
    if is_map {
        return format!(
            "{{{}|{{{fields}}}}}",
            write_size(height, width.round() - depth)
        );
    }
    fields
}

fn write_size(width: f64, height: f64) -> String {
    format!("{width}_{height}")
}

/// Reads the size of a text from the text.
struct FieldSizes;

impl TextMeasurer for FieldSizes {
    fn measure(&self, _: &TextFont, text: &[u8]) -> SpanMetrics {
        let text = std::str::from_utf8(text).unwrap_or_default();
        let sizes = text
            .split_once('_')
            .and_then(|(width, height)| Some((width.parse().ok()?, height.parse().ok()?)));
        let (width, height) = sizes.unwrap_or((0., 0.));
        SpanMetrics {
            width,
            height,
            ..SpanMetrics::default()
        }
    }
}

fn read(layout: &Layout, tables: &[Table]) -> Option<Linked> {
    let reach = |node: &PlacedNode| node.center.y + node.height / 2.;
    let mirror = Mirror(layout.nodes.iter().map(reach).fold(0., f64::max));
    let place = |(node, table): (&PlacedNode, &Table)| {
        let (width, height) = table.size();
        Rect {
            x: mirror.0 - reach(node),
            y: node.center.x - node.width / 2.,
            width,
            height,
        }
    };
    let bounds: Vec<Rect> = layout.nodes.iter().zip(tables).map(place).collect();
    let is_whole = bounds.len() == tables.len() && layout.edges.len() + 1 == tables.len();
    let records: Vec<Rect> = layout
        .nodes
        .iter()
        .map(|node| mirror.read_record(node))
        .collect();
    let deepest = find_deepest(tables, &records);
    let parents = tables.iter().skip(1).map(|table| table.parent);
    let links = layout.edges.iter().zip(parents.zip(records.iter().skip(1)));
    let links = links.map(|(edge, (parent, target))| {
        let (parent, _) = parent?;
        let points = mirror.read_curve(edge)?;
        let source = Source {
            table: tables.get(parent)?,
            record: *records.get(parent)?,
            deepest: *deepest.get(parent)?,
        };
        shorten(source.leave(points)?, *target)
    });
    let links: Option<Vec<Link>> = links.collect();
    is_whole.then_some(Linked {
        links: links?,
        bounds,
    })
}

/// Whether links start in the middle of the box instead of at its side: its only field is all of it.
fn starts_in_middle(table: &Table) -> bool {
    table.rows.len() == 1 && !table.is_map()
}

/// Where each row is from the middle of its table, and half its height. The older dot in PlantUML has links start
/// at whole points from the middle of the box.
fn find_middles(table: &Table) -> Vec<(f64, f64)> {
    let start = -table.size().1 / 2.;
    let rows = table.rows.iter().scan(start, |top, row| {
        let height = row.height();
        let middle = (*top + height / 2.).round();
        *top += height;
        Some((middle, (height / 2. - 0.5).max(0.)))
    });
    rows.collect()
}

/// Turns what grows upwards into what grows to the right.
struct Mirror(f64);

impl Mirror {
    fn turn(&self, point: Pointf) -> Point {
        Point::new(self.0 - point.y, point.x)
    }

    fn read_record(&self, node: &PlacedNode) -> Rect {
        let corner = self.turn(Pointf {
            x: node.center.x - node.width / 2.,
            y: node.center.y + node.height / 2.,
        });
        Rect {
            x: corner.x + INSET,
            y: corner.y,
            width: node.height - 2. * INSET,
            height: node.width,
        }
    }

    fn read_curve(&self, edge: &PlacedEdge) -> Option<Vec<Point>> {
        let piece = edge.pieces.first()?;
        Some(piece.points.iter().map(|point| self.turn(*point)).collect())
    }
}

/// The box that a link comes from.
struct Source<'t> {
    table: &'t Table,
    record: Rect,
    /// How far the deepest box in the same column reaches.
    deepest: f64,
}

impl Source<'_> {
    /// The part of a row of cubic curves outside the box.
    fn leave(&self, points: Vec<Point>) -> Option<Vec<Point>> {
        if starts_in_middle(self.table) {
            let back = move_start(points, [1., 1.]).into_iter().rev().collect();
            let back = cut_row(back, |point| is_outside(self.record, point), Ending::Before)?;
            return Some(back.into_iter().rev().collect());
        }
        let shift = points.first()?.x - self.find_start();
        Some(move_start(points, [shift, shift * 5. / 9.]))
    }

    /// Where the older dot has links leave, as measured in pictures of PlantUML: it rounds boxes, fields and columns
    /// one after the other.
    fn find_start(&self) -> f64 {
        let width = self.table.size().0;
        let rounded = width.round();
        let is_even = rounded % 2. == 0.;
        let is_deepest = self.record.width >= self.deepest;
        let gap = match (self.table.is_map(), is_even) {
            (true, true) if rounded <= width => 0.,
            (true, false) => 0.5,
            _ if is_deepest => 0.5,
            (_, true) => 1.,
            (false, false) => 1.5,
        };
        self.record.right() + gap
    }
}

/// Moves the first points to the left, where the older dot has them.
fn move_start(points: Vec<Point>, shifts: [f64; 2]) -> Vec<Point> {
    let shifts = shifts.into_iter().chain(std::iter::repeat(0.));
    points
        .into_iter()
        .zip(shifts)
        .map(|(point, shift)| Point::new(point.x - shift, point.y))
        .collect()
}

/// The greatest depth in the column of each table.
fn find_deepest(tables: &[Table], records: &[Rect]) -> Vec<f64> {
    let mut columns: Vec<usize> = Vec::with_capacity(tables.len());
    let mut deepest: Vec<f64> = Vec::new();
    for (table, record) in tables.iter().zip(records) {
        let column = table
            .parent
            .and_then(|(parent, _)| columns.get(parent))
            .map_or(0, |column| column + 1);
        deepest.resize(deepest.len().max(column + 1), 0.);
        deepest[column] = deepest[column].max(record.width);
        columns.push(column);
    }
    columns.into_iter().map(|column| deepest[column]).collect()
}

/// Ends a row of cubic curves at `target`, and then again where its arrow starts.
fn shorten(points: Vec<Point>, target: Rect) -> Option<Link> {
    let points = cut_row(points, |point| is_outside(target, point), Ending::Before)?;
    let tip = *points.last()?;
    let is_far = |point: Point| f64::hypot(point.x - tip.x, point.y - tip.y) > ARROW;
    let points = cut_row(points, is_far, Ending::Before)?;
    Some(Link { points, tip })
}

fn is_outside(bounds: Rect, point: Point) -> bool {
    let is_beside = point.x < bounds.x || point.x > bounds.right();
    is_beside || point.y < bounds.y || point.y > bounds.bottom()
}
