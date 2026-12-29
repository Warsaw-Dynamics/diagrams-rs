/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! The finished layout as plain values. The y axis points up, lengths are points, and all coordinates are those of the
//! drawing.

use crate::arrows::arrow_gen;
use crate::emit::{Page, emit_attachment, set_line};
use crate::graph::{Gv, GvResult, mapbool};
use crate::html::{HtmlChild, HtmlLabel, HtmlTable};
use crate::label::emit_label;
use crate::model::*;
use crate::shapes::draw::Drawing;
use crate::shapes::geom::{add_pointf, pointf};
use crate::shapes::utils::{late_double, late_string};
use crate::shapes::{NodeView, attrs_of};

/// It also holds the nodes, edges and clusters with `style=invis`, which Graphviz does not draw.
#[derive(Clone, Debug)]
pub struct Layout {
    /// The lower left corner is at the origin.
    pub bounds: Boxf,
    pub label: Option<PlacedLabel>,
    pub page: Page,
    /// In the order in which they were added.
    pub nodes: Vec<PlacedNode>,
    /// In the order in which they were added.
    pub edges: Vec<PlacedEdge>,
    /// A cluster comes before those in it.
    pub clusters: Vec<PlacedCluster>,
    pub warnings: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct PlacedNode {
    pub id: NodeId,
    pub name: String,
    pub center: Pointf,
    pub width: f64,
    pub height: f64,
    pub shape: String,
    /// The outlines from the inside to the outside. Empty for records.
    pub peripheries: Vec<Outline>,
    /// The fields of a record that have no fields in them.
    pub fields: Vec<PlacedField>,
    /// The label; that of a record is in its fields.
    pub label: Option<PlacedLabel>,
    pub xlabel: Option<PlacedLabel>,
    /// The node with its label as Graphviz draws it.
    pub drawing: Drawing,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Outline {
    Ellipse(Boxf),
    /// The corners, before styles such as `rounded` change them.
    Polygon(Vec<Pointf>),
}

#[derive(Clone, Debug)]
pub struct PlacedField {
    pub port: Option<String>,
    pub bounds: Boxf,
    pub label: Option<PlacedLabel>,
}

/// A cell of an HTML-like table, or a table.
#[derive(Clone, Debug, PartialEq)]
pub struct PlacedCell {
    /// Row and column; `None` for a table.
    pub place: Option<(u16, u16)>,
    pub port: Option<String>,
    pub bounds: Boxf,
}

#[derive(Clone, Debug)]
pub struct PlacedLabel {
    pub text: String,
    /// `false` when there was no place for it; then `center` means nothing.
    pub is_placed: bool,
    pub center: Pointf,
    /// The size of the text.
    pub size: Pointf,
    /// The size of the space for it.
    pub space: Pointf,
    /// The tables and cells of an HTML-like label, a table before its cells.
    pub cells: Vec<PlacedCell>,
    /// The label with the positions of its lines.
    pub drawing: Drawing,
}

#[derive(Clone, Debug)]
pub struct PlacedEdge {
    pub id: EdgeId,
    pub tail: NodeId,
    pub head: NodeId,
    /// Empty when the edge has no line, as with `splines=none` or when another edge stands for it with `concentrate`.
    pub pieces: Vec<EdgePiece>,
    pub label: Option<PlacedLabel>,
    pub xlabel: Option<PlacedLabel>,
    pub tail_label: Option<PlacedLabel>,
    pub head_label: Option<PlacedLabel>,
}

/// A row of cubic curves: a start, then three points for each curve. It ends where the arrows begin.
#[derive(Clone, Debug)]
pub struct EdgePiece {
    pub points: Vec<Pointf>,
    pub start_arrow: Option<Arrow>,
    pub end_arrow: Option<Arrow>,
}

#[derive(Clone, Debug)]
pub struct Arrow {
    pub tip: Pointf,
    /// Without colours, which are those of the edge.
    pub drawing: Drawing,
}

#[derive(Clone, Debug)]
pub struct PlacedCluster {
    pub id: GraphId,
    pub name: String,
    /// Position of the cluster around it in the list.
    pub parent: Option<usize>,
    pub bounds: Boxf,
    pub label: Option<PlacedLabel>,
}

pub(crate) fn read_layout(gv: &mut Gv, g: GraphId) -> GvResult<Layout> {
    let mut nodes = Vec::new();
    let mut edges = Vec::new();
    for n in gv.agnodes(g) {
        gv.poll()?;
        nodes.push(read_node(gv, n));
        edges.extend(gv.agoutedges(g, n));
    }
    edges.sort_by_key(|&e| gv.edge_seq(e));
    let mut clusters = Vec::new();
    read_clusters(gv, g, None, &mut clusters);
    let info = &gv[g];
    Ok(Layout {
        bounds: info.bb,
        label: read_label(gv, info.label, None),
        page: Page::new(gv, g),
        nodes,
        edges: edges.into_iter().map(|e| read_edge(gv, e)).collect(),
        clusters,
        warnings: std::mem::take(&mut gv.messages),
    })
}

fn move_box(b: Boxf, by: Pointf) -> Boxf {
    Boxf {
        ll: add_pointf(b.ll, by),
        ur: add_pointf(b.ur, by),
    }
}

fn read_label(gv: &Gv, l: Option<LabelId>, imagescale: Option<&str>) -> Option<PlacedLabel> {
    let label = &gv[l?];
    read_label_at(label, label.pos, label.set, imagescale)
}

fn read_label_at(
    label: &TextLabel,
    center: Pointf,
    is_placed: bool,
    imagescale: Option<&str>,
) -> Option<PlacedLabel> {
    let mut cells = Vec::new();
    if let LabelBody::Html(html) = &label.u
        && let HtmlLabel::Table(table) = &**html
    {
        read_cells(table, center, &mut cells);
    }
    let mut drawing = Drawing::default();
    if is_placed {
        emit_label(&mut drawing, label, center, imagescale);
    }
    let (size, space) = (label.dimen, label.space);
    Some(PlacedLabel {
        text: label.text.clone(),
        is_placed,
        center,
        size,
        space,
        cells,
        drawing,
    })
}

fn read_cells(table: &HtmlTable, center: Pointf, out: &mut Vec<PlacedCell>) {
    out.push(PlacedCell {
        place: None,
        port: table.data.port.clone(),
        bounds: move_box(table.data.boxf, center),
    });
    for cell in &table.cells {
        let (place, port) = (Some((cell.row, cell.col)), cell.data.port.clone());
        out.push(PlacedCell {
            place,
            port,
            bounds: move_box(cell.data.boxf, center),
        });
        if let HtmlChild::Table(table) = &cell.child {
            read_cells(table, center, out);
        }
    }
}

fn read_node(gv: &Gv, n: NodeId) -> PlacedNode {
    let info = &gv[n];
    let attrs = attrs_of(gv, n);
    let mut drawing = Drawing::default();
    if let Some(view) = NodeView::new(gv, n) {
        view.gencode(&mut drawing, &attrs);
    }
    let mut fields = Vec::new();
    if let ShapeInfo::Record(field) = &info.shape_info {
        read_fields(gv, field, info.coord, &mut fields);
    }
    let imagescale = gv.agget(n, "imagescale").map(|scale| scale.as_str());
    let label = info.label.filter(|_| fields.is_empty()).map(|l| &gv[l]);
    PlacedNode {
        id: n,
        name: gv.agnameof(n).as_str().to_owned(),
        center: info.coord,
        width: inch2ps(info.width),
        height: inch2ps(info.height),
        shape: info
            .shape
            .as_ref()
            .map_or_else(String::new, |shape| shape.name.as_str().to_owned()),
        peripheries: read_outlines(info),
        fields,
        label: label.and_then(|label| read_label_at(label, info.coord, true, imagescale)),
        xlabel: read_label(gv, info.xlabel, None),
        drawing,
    }
}

fn read_outlines(info: &NodeInfo) -> Vec<Outline> {
    let ShapeInfo::Polygon(polygon) = &info.shape_info else {
        return Vec::new();
    };
    let is_point = info
        .shape
        .as_ref()
        .is_some_and(|shape| shape.fns == ShapeFns::Point);
    // Nodes can be stretched during the layout, but not points.
    let (x, y) = if is_point {
        (1.0, 1.0)
    } else {
        (
            (info.lw + info.rw) / inch2ps(info.width),
            info.ht / inch2ps(info.height),
        )
    };
    let place = |p: &Pointf| pointf(p.x * x + info.coord.x, p.y * y + info.coord.y);
    let rings = polygon
        .vertices
        .chunks_exact(polygon.sides.max(1))
        .take(polygon.peripheries);
    let outline = |ring: &[Pointf]| match *ring {
        [ref ll, ref ur] => Outline::Ellipse(Boxf {
            ll: place(ll),
            ur: place(ur),
        }),
        _ => Outline::Polygon(ring.iter().map(place).collect()),
    };
    rings.map(outline).collect()
}

fn read_fields(gv: &Gv, field: &Field, center: Pointf, out: &mut Vec<PlacedField>) {
    if field.fld.is_empty() {
        let bounds = move_box(field.b, center);
        let middle = pointf(
            (bounds.ll.x + bounds.ur.x) / 2.0,
            (bounds.ll.y + bounds.ur.y) / 2.0,
        );
        let label = field
            .lp
            .and_then(|l| read_label_at(&gv[l], middle, true, None));
        out.push(PlacedField {
            port: field.id.clone(),
            bounds,
            label,
        });
    }
    for part in &field.fld {
        read_fields(gv, part, center, out);
    }
}

fn read_edge(gv: &Gv, e: EdgeId) -> PlacedEdge {
    let info = &gv[e];
    let attrs = attrs_of(gv, e);
    let mut line = Drawing::default();
    set_line(&mut line, &attrs);
    let penwidth = line.penwidth();
    let arrowsize = late_double(&attrs, "arrowsize", 1.0, 0.0);
    let arrow = |flag: u32, tip: Pointf, base: Option<&Pointf>| {
        let base = base.filter(|_| flag != 0)?;
        let mut drawing = Drawing::default();
        arrow_gen(&mut drawing, tip, *base, arrowsize, penwidth, flag);
        Some(Arrow { tip, drawing })
    };
    let pieces = info
        .spl
        .iter()
        .flat_map(|spl| &spl.list)
        .map(|bz| EdgePiece {
            points: bz.list.clone(),
            start_arrow: arrow(bz.sflag, bz.sp, bz.list.first()),
            end_arrow: arrow(bz.eflag, bz.ep, bz.list.last()),
        });
    let line = info
        .spl
        .as_ref()
        .filter(|_| mapbool(late_string(&attrs, "decorate", "false")));
    let read_line_label = |l: Option<LabelId>| {
        let mut placed = read_label(gv, l, None)?;
        if let (Some(line), true) = (line, placed.is_placed) {
            emit_attachment(&mut placed.drawing, &gv[l?], line);
        }
        Some(placed)
    };
    PlacedEdge {
        id: e,
        tail: gv.agtail(e),
        head: gv.aghead(e),
        pieces: pieces.collect(),
        label: read_line_label(info.label),
        xlabel: read_line_label(info.xlabel),
        tail_label: read_label(gv, info.tail_label, None),
        head_label: read_label(gv, info.head_label, None),
    }
}

fn read_clusters(gv: &Gv, g: GraphId, parent: Option<usize>, out: &mut Vec<PlacedCluster>) {
    for &cluster in &gv[g].clust {
        let own = out.len();
        out.push(PlacedCluster {
            id: cluster,
            name: gv.agnameof_graph(cluster).as_str().to_owned(),
            parent,
            bounds: gv[cluster].bb,
            label: read_label(gv, gv[cluster].label, None),
        });
        read_clusters(gv, cluster, Some(own), out);
    }
}
