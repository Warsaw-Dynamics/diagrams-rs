/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, common/emit.c: paints the finished layout, in the order and with the colours of the
//! original.
//!
//! Left out: `_background`, several pages, the states of a graph editor, and the shapes of image maps.

mod corners;
mod edges;
mod figures;
mod layers;
mod page;
mod taper;
#[cfg(test)]
mod tests;

use crate::arrows::arrow_bb;
use crate::graph::{Gv, GvResult, Obj};
use crate::label::{LabelObject, emit_label, strdup_and_subst_obj, tooltip_text};
use crate::model::*;
use crate::shapes::draw::{Anchor, DrawOp, Drawing, Fill, find_stop_color, parse_style};
use crate::shapes::geom::pointf;
use crate::shapes::utils::{agget, late_double, late_int, late_string, lossy};
use crate::shapes::{Attrs, NodeView, attrs_of, charset_of, round_corners};
pub(crate) use edges::{emit_attachment, set_line};
pub use figures::{Dash, Figure, Ink, Line, Paint};
use figures::{ImagePlaces, Pen};
use layers::Layers;
pub use page::Page;
use std::collections::HashSet;

/// A graph as Graphviz draws it.
#[derive(Clone, Debug)]
pub struct Picture {
    pub page: Page,
    /// What comes later covers what came before.
    pub painted: Vec<Painted>,
    pub warnings: Vec<String>,
}

/// One object of the graph.
#[derive(Clone, Debug)]
pub struct Painted {
    pub subject: Subject,
    /// The names of its colours belong to this scheme, unless it is empty.
    pub colorscheme: String,
    pub figures: Vec<Figure>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Subject {
    /// The background and the label of the whole graph.
    Graph,
    Cluster(GraphId),
    Node(NodeId),
    Edge(EdgeId),
}

pub(crate) fn emit_graph(gv: &mut Gv, g: GraphId) -> GvResult<Picture> {
    init_bb(gv, g)?;
    let page = Page::new(gv, g);
    let layers = Layers::new(gv, g);
    let mut job = Job {
        gv,
        g,
        clip: page.clip,
        layers: &layers,
        layer: 1,
        seen: HashSet::new(),
        pen: Pen::default(),
        painted: Vec::new(),
    };
    for layer in layers.selected() {
        job.layer = layer;
        job.seen.clear();
        job.emit_page()?;
    }
    gv.poll()?;
    let painted = job.painted;
    let warnings = std::mem::take(&mut gv.messages);
    Ok(Picture {
        page,
        painted,
        warnings,
    })
}

/// `GVJ_t`
struct Job<'a> {
    gv: &'a Gv,
    g: GraphId,
    clip: Boxf,
    layers: &'a Layers,
    layer: i32,
    /// Nodes drawn on this layer, `ND_state`.
    seen: HashSet<NodeId>,
    /// What the background and the label of the graph leave: every other object starts with it.
    pen: Pen,
    painted: Vec<Painted>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum OutputOrder {
    /// Each edge after its two nodes.
    BreadthFirst,
    /// All nodes, then all edges.
    Nodes,
    /// All edges, then all nodes.
    Edges,
}

/// `chkOrder`
fn check_order(gv: &Gv, g: GraphId) -> OutputOrder {
    match gv.agget(g, "outputorder").map(|order| order.as_str()) {
        Some("nodesfirst") => OutputOrder::Nodes,
        Some("edgesfirst") => OutputOrder::Edges,
        _ => OutputOrder::BreadthFirst,
    }
}

impl<'a> Job<'a> {
    fn scope(&self) -> Scope<'a> {
        Scope {
            gv: self.gv,
            g: self.g,
        }
    }

    fn paint(&mut self, subject: Subject, obj: impl Into<Obj>, drawing: Drawing) {
        let colorscheme = self
            .gv
            .agget(obj, "colorscheme")
            .map_or_else(String::new, |scheme| scheme.as_str().to_owned());
        self.gv
            .budget
            .spend(drawing.ops.iter().map(DrawOp::size).sum());
        let mut pen = self.pen.clone();
        let images = ImagePlaces {
            sizes: &*self.gv.images,
            dpi: page::output_dpi(self.gv, self.g),
        };
        let figures = pen.draw(drawing.ops, &images);
        if subject == Subject::Graph {
            self.pen = pen;
        }
        self.painted.push(Painted {
            subject,
            colorscheme,
            figures,
        });
    }

    fn emit_page(&mut self) -> GvResult<()> {
        let (gv, g) = (self.gv, self.g);
        self.pen = Pen::default();
        let attrs = attrs_of(gv, g);
        let anchor = self.scope().object_anchor(g, &attrs);
        let mut job = Drawing::default();
        begin_anchor(&mut job, &anchor);
        emit_background(&mut job, &attrs, self.clip);
        if let Some(label) = gv[g].label {
            self.scope().emit_text(g, &mut job, label);
        }
        end_anchor(&mut job, &anchor);
        self.paint(Subject::Graph, g, job);
        self.emit_view()
    }

    fn emit_view(&mut self) -> GvResult<()> {
        let (gv, g) = (self.gv, self.g);
        self.emit_clusters(g)?;
        let order = check_order(gv, g);
        let nodes = gv.agnodes(g);
        if order == OutputOrder::Edges {
            self.emit_edges(&nodes)?;
        }
        for &n in &nodes {
            gv.poll()?;
            self.emit_node(n);
            if order == OutputOrder::BreadthFirst {
                for e in gv.agoutedges(g, n) {
                    gv.poll()?;
                    self.emit_node(gv.aghead(e));
                    self.emit_edge(e);
                }
            }
        }
        if order == OutputOrder::Nodes {
            self.emit_edges(&nodes)?;
        }
        Ok(())
    }

    fn emit_edges(&mut self, nodes: &[NodeId]) -> GvResult<()> {
        for &n in nodes {
            self.gv.poll()?;
            for e in self.gv.agoutedges(self.g, n) {
                self.gv.poll()?;
                self.emit_edge(e);
            }
        }
        Ok(())
    }

    fn emit_clusters(&mut self, g: GraphId) -> GvResult<()> {
        let gv = self.gv;
        for &sg in &gv[g].clust {
            gv.poll()?;
            if !self.clust_in_layer(sg) {
                continue;
            }
            let attrs = attrs_of(gv, sg);
            let anchor = self.scope().object_anchor(sg, &attrs);
            let mut job = Drawing::default();
            begin_anchor(&mut job, &anchor);
            emit_frame(&mut job, &attrs, gv[sg].bb);
            if let Some(label) = gv[sg].label {
                self.scope().emit_text(sg, &mut job, label);
            }
            end_anchor(&mut job, &anchor);
            self.paint(Subject::Cluster(sg), sg, job);
            self.emit_clusters(sg)?;
        }
        Ok(())
    }

    fn emit_node(&mut self, n: NodeId) {
        let gv = self.gv;
        let info = &gv[n];
        if info.shape.is_none()
            || !self.node_in_layer(n)
            || !overlaps(info.bb, self.clip)
            || !self.seen.insert(n)
        {
            return;
        }
        let attrs = attrs_of(gv, n);
        if is_invisible(&attrs) {
            return;
        }
        let anchor = self.scope().object_anchor(n, &attrs);
        let mut job = Drawing::default();
        begin_anchor(&mut job, &anchor);
        let start = job.ops.len();
        if let Some(view) = NodeView::new(gv, n) {
            view.gencode(&mut job, &attrs);
        }
        self.scope().substitute_anchors(n, &mut job, start);
        end_anchor(&mut job, &anchor);
        if let Some(xlabel) = info.xlabel.filter(|&l| gv[l].set) {
            self.scope().emit_text(n, &mut job, xlabel);
        }
        self.paint(Subject::Node(n), n, job);
    }

    fn emit_edge(&mut self, e: EdgeId) {
        if !self.edge_in_box(e) || !self.edge_in_layer(e) {
            return;
        }
        let attrs = attrs_of(self.gv, e);
        if is_invisible(&attrs) {
            return;
        }
        let mut job = Drawing::default();
        edges::emit(&mut job, self.scope(), e);
        self.paint(Subject::Edge(e), e, job);
    }

    fn edge_in_box(&self, e: EdgeId) -> bool {
        let info = &self.gv[e];
        let overlaps_label = |l: LabelId| {
            let lp = &self.gv[l];
            let s = pointf(lp.dimen.x / 2.0, lp.dimen.y / 2.0);
            overlaps(
                self.clip,
                Boxf {
                    ll: lp.pos - s,
                    ur: lp.pos + s,
                },
            )
        };
        info.spl
            .as_ref()
            .is_some_and(|spl| overlaps(spl.bb, self.clip))
            || info.label.is_some_and(overlaps_label)
            || info
                .xlabel
                .is_some_and(|l| self.gv[l].set && overlaps_label(l))
    }
}

/// `boxf_overlap`
fn overlaps(a: Boxf, b: Boxf) -> bool {
    a.ur.x >= b.ll.x && b.ur.x >= a.ll.x && a.ur.y >= b.ll.y && b.ur.y >= a.ll.y
}

fn is_invisible(attrs: &dyn Attrs) -> bool {
    parse_style(&late_string(attrs, "style", ""))
        .is_some_and(|items| items.iter().any(|item| item == "invis"))
}

fn begin_anchor(job: &mut Drawing, anchor: &Anchor) {
    if anchor.url.is_some() || anchor.tooltip.is_some() {
        job.ops.push(DrawOp::BeginAnchor(anchor.clone()));
    }
}

fn end_anchor(job: &mut Drawing, anchor: &Anchor) {
    if anchor.url.is_some() || anchor.tooltip.is_some() {
        job.ops.push(DrawOp::EndAnchor);
    }
}

/// The value of the first of these attributes that has one.
fn first_value<'a>(attrs: &'a dyn Attrs, names: &[&str]) -> Option<&'a [u8]> {
    names
        .iter()
        .find_map(|name| agget(attrs, name).filter(|value| !value.is_empty()))
}

/// The graph and its root, for the names in texts.
#[derive(Clone, Copy)]
struct Scope<'a> {
    gv: &'a Gv,
    g: GraphId,
}

impl Scope<'_> {
    /// Draws a label, with the links in it.
    fn emit_text(self, obj: impl Into<Obj>, job: &mut Drawing, l: LabelId) {
        let start = job.ops.len();
        emit_label(job, &self.gv[l], self.gv[l].pos, None);
        self.substitute_anchors(obj, job, start);
    }

    /// The names of the attributes for the link, the tooltip and the target; the first with a value counts.
    fn anchor(
        self,
        obj: impl Into<Obj>,
        attrs: &dyn Attrs,
        [urls, tooltips, targets]: [&[&str]; 3],
    ) -> Anchor {
        let obj = obj.into();
        let charset = charset_of(&self.gv[self.g]);
        let value = |names: &[&str]| first_value(attrs, names);
        Anchor {
            url: value(urls).map(|text| self.substitute(obj, text)),
            tooltip: value(tooltips).map(|text| self.substitute(obj, &tooltip_text(charset, text))),
            target: value(targets).map(|text| self.substitute(obj, text)),
        }
    }

    /// `initObjMapData`
    fn object_anchor(self, obj: impl Into<Obj>, attrs: &dyn Attrs) -> Anchor {
        self.anchor(obj, attrs, [&["href", "URL"], &["tooltip"], &["target"]])
    }

    /// Replaces the names in the links of HTML-like labels, after the first `start` steps.
    fn substitute_anchors(self, obj: impl Into<Obj>, job: &mut Drawing, start: usize) {
        let obj = obj.into();
        for op in job.ops.iter_mut().skip(start) {
            if let DrawOp::BeginAnchor(Anchor {
                url,
                tooltip,
                target,
            }) = op
            {
                for text in [url, tooltip, target].into_iter().flatten() {
                    *text = self.substitute(obj, text.as_bytes());
                }
            }
        }
    }

    fn substitute(self, obj: Obj, text: &[u8]) -> String {
        let gv = self.gv;
        let budget = Some(&gv.budget);
        let root_name = gv.agnameof_graph(self.g).as_str().as_bytes();
        let label = |l: Option<LabelId>| l.map(|l| gv[l].text.as_bytes());
        let port = |port: &'_ Port| {
            port.name
                .as_ref()
                .map(|name| name.as_str().as_bytes().to_vec())
        };
        match obj {
            Obj::Graph(g) => {
                let name = gv.agnameof_graph(g).as_str().as_bytes();
                lossy(&strdup_and_subst_obj(
                    text,
                    &LabelObject::Graph {
                        name,
                        label: label(gv[g].label),
                    },
                    budget,
                ))
            }
            Obj::Node(n) => {
                let name = gv.agnameof(n).as_str().as_bytes();
                lossy(&strdup_and_subst_obj(
                    text,
                    &LabelObject::Node {
                        graph: root_name,
                        name,
                        label: label(gv[n].label),
                    },
                    budget,
                ))
            }
            Obj::Edge(e) => {
                let info = &gv[e];
                let (tail_port, head_port) = (port(&info.tail_port), port(&info.head_port));
                let object = LabelObject::Edge {
                    graph: root_name,
                    tail: gv.agnameof(gv.agtail(e)).as_str().as_bytes(),
                    head: gv.agnameof(gv.aghead(e)).as_str().as_bytes(),
                    tail_port: tail_port.as_deref(),
                    head_port: head_port.as_deref(),
                    directed: gv.agisdirected(self.g),
                    label: label(info.label),
                };
                lossy(&strdup_and_subst_obj(text, &object, budget))
            }
        }
    }
}

/// `checkClusterStyle`: the items for the renderer, and what the others mean.
fn check_cluster_style(attrs: &dyn Attrs) -> (Vec<String>, PolygonStyle) {
    let mut istyle = PolygonStyle::default();
    let items = parse_style(&late_string(attrs, "style", "")).unwrap_or_default();
    let is_for_renderer = |item: &String| {
        match item.as_str() {
            "filled" => {
                istyle.filled = true;
                return true;
            }
            "radial" => (istyle.filled, istyle.radial) = (true, true),
            "striped" => istyle.striped = true,
            "rounded" => istyle.rounded = true,
            _ => return true,
        }
        false
    };
    (items.into_iter().filter(is_for_renderer).collect(), istyle)
}

/// Sets the colours for a fill.
fn set_fill(job: &mut Drawing, attrs: &dyn Attrs, color: &str, is_radial: bool) -> Fill {
    let Some(stop) = find_stop_color(color) else {
        job.set_fillcolor(color);
        return Fill::Solid;
    };
    job.set_fillcolor(&stop.start);
    job.set_gradient(&stop, late_int(attrs, "gradientangle", 0, 0));
    if is_radial {
        Fill::Radial
    } else {
        Fill::Linear
    }
}

fn emit_background(job: &mut Drawing, attrs: &dyn Attrs, clip: Boxf) {
    let color = first_value(attrs, &["bgcolor"]).map_or_else(|| "white".to_owned(), lossy);
    if color == "transparent" {
        return;
    }
    let filled = set_fill(job, attrs, &color, check_cluster_style(attrs).1.radial);
    job.set_pencolor("transparent");
    job.draw_box(clip, filled);
}

/// The frame of a cluster.
fn emit_frame(job: &mut Drawing, attrs: &dyn Attrs, bb: Boxf) {
    let (items, istyle) = check_cluster_style(attrs);
    if !items.is_empty() {
        job.set_style(items);
    }
    let get = |name: &str| first_value(attrs, &[name]).map(lossy);
    let color = get("color");
    let pencolor = get("pencolor")
        .or(color.clone())
        .unwrap_or_else(|| DEFAULT_COLOR.to_owned());
    let mut fillcolor = get("fillcolor").or(color);
    let mut is_filled = istyle.filled;
    if (!is_filled || fillcolor.is_none())
        && let Some(bgcolor) = get("bgcolor")
    {
        fillcolor = Some(bgcolor);
        is_filled = true;
    }
    let fillcolor = fillcolor.unwrap_or_else(|| DEFAULT_FILL.to_owned());
    let filled = if is_filled {
        set_fill(job, attrs, &fillcolor, istyle.radial)
    } else {
        Fill::None
    };
    if get("penwidth").is_some() {
        job.set_penwidth(late_double(attrs, "penwidth", 1.0, 0.0));
    }
    let has_line = late_int(attrs, "peripheries", 1, 0) != 0;
    if !has_line && filled == Fill::None && !istyle.striped {
        return;
    }
    job.set_pencolor(if has_line { &pencolor } else { "transparent" });
    let af = [
        bb.ll,
        pointf(bb.ur.x, bb.ll.y),
        bb.ur,
        pointf(bb.ll.x, bb.ur.y),
    ];
    if istyle.rounded {
        round_corners(job, &af, istyle, filled);
    } else if istyle.striped {
        job.stripes(af, &fillcolor);
        job.draw_box(bb, Fill::None);
    } else {
        job.draw_box(bb, filled);
    }
}

const DEFAULT_COLOR: &str = "black";
const DEFAULT_FILL: &str = "lightgrey";

/// `bezier_bb`
fn bezier_bb(points: &[Pointf]) -> Boxf {
    let Some((&first, rest)) = points.split_first() else {
        return Boxf::default();
    };
    let mut bb = Boxf {
        ll: first,
        ur: first,
    };
    for piece in rest.as_chunks::<3>().0 {
        let [p1, p2, end] = *piece;
        // take mid-point between two control points for bb calculation
        expand(&mut bb, pointf((p1.x + p2.x) / 2.0, (p1.y + p2.y) / 2.0));
        expand(&mut bb, end);
    }
    bb
}

fn expand(bb: &mut Boxf, p: Pointf) {
    bb.ll = pointf(fmin(bb.ll.x, p.x), fmin(bb.ll.y, p.y));
    bb.ur = pointf(fmax(bb.ur.x, p.x), fmax(bb.ur.y, p.y));
}

fn splines_bb(spl: &Splines) -> Boxf {
    let mut boxes = Vec::new();
    for bz in &spl.list {
        boxes.push(bezier_bb(&bz.list));
        if let (true, Some(&first)) = (bz.sflag != 0, bz.list.first()) {
            boxes.push(arrow_bb(bz.sp, first, 1.0));
        }
        if let (true, Some(&last)) = (bz.eflag != 0, bz.list.last()) {
            boxes.push(arrow_bb(bz.ep, last, 1.0));
        }
    }
    let mut boxes = boxes.into_iter();
    let mut bb = boxes.next().unwrap_or_default();
    for b in boxes {
        expand(&mut bb, b.ll);
        expand(&mut bb, b.ur);
    }
    bb
}

fn init_bb(gv: &mut Gv, g: GraphId) -> GvResult<()> {
    for n in gv.agnodes(g) {
        gv.poll()?;
        let info = &mut gv[n];
        let (coord, half) = (info.coord, info.ht / 2.0);
        info.bb = Boxf {
            ll: pointf(coord.x - info.lw, coord.y - half),
            ur: pointf(coord.x + info.rw, coord.y + half),
        };
        for e in gv.agoutedges(g, n) {
            if let Some(spl) = &mut gv[e].spl {
                spl.bb = splines_bb(spl);
            }
        }
    }
    Ok(())
}
