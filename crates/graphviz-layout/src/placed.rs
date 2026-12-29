/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Draws a graph whose nodes another layout has placed. The straight lines and loops are those of Graphviz 16.1.0,
//! neatogen/neatosplines.c.

use crate::dotgen::dot_init_node_edge;
use crate::emit::{Picture, emit_graph};
use crate::graph::{Gv, GvError, GvResult};
use crate::model::*;
use crate::postproc::dotneato_postprocess;
use crate::route::{
    SplineInfo, add_edge_labels, clip_and_install, compute_bb, make_self_edge, make_straight_edges,
};
use crate::shapes::geom::add_pointf;
use crate::shapes::{do_graph_label, set_edge_type};
use std::collections::HashMap;

/// What a layout needs to know.
#[derive(Clone, Debug, Default)]
pub struct Sketch {
    pub nodes: Vec<SketchNode>,
    pub edges: Vec<SketchEdge>,
    /// A cluster comes before those in it.
    pub clusters: Vec<SketchCluster>,
}

#[derive(Clone, Debug)]
pub struct SketchNode {
    pub id: NodeId,
    pub size: Pointf,
    /// Position of the innermost cluster around it.
    pub cluster: Option<usize>,
    /// The attribute `pos`.
    pub place: Option<String>,
    /// The attribute `pin`.
    pub is_pinned: bool,
}

/// Ends are positions in the list of nodes.
#[derive(Clone, Copy, Debug)]
pub struct SketchEdge {
    pub tail: usize,
    pub head: usize,
    /// The size of the label.
    pub label: Option<Pointf>,
}

#[derive(Clone, Copy, Debug)]
pub struct SketchCluster {
    pub parent: Option<usize>,
    /// The size of the label.
    pub label: Option<Pointf>,
}

/// The places for a [`Sketch`], in its order, with y upwards.
#[derive(Clone, Debug, Default)]
pub struct Placement {
    pub centers: Vec<Pointf>,
    pub clusters: Vec<Boxf>,
    pub edges: Vec<PlacedLine>,
}

#[derive(Clone, Debug, Default)]
pub struct PlacedLine {
    /// A start, then three points for each cubic curve; empty for a straight line.
    pub points: Vec<Pointf>,
    pub label: Option<Pointf>,
}

const SINFO: SplineInfo = SplineInfo {
    swap_ends: |_, _| false,
    spline_merge: |_, _| false,
    ignore_swap: true,
    is_ortho: false,
};

/// The parts of a graph, in the order of the sketch.
struct Parts {
    nodes: Vec<NodeId>,
    edges: Vec<EdgeId>,
    clusters: Vec<GraphId>,
}

/// Needs [`crate::dotgen::init::graph_init`] before it.
pub(crate) fn draw_placed<E: From<GvError>>(
    gv: &mut Gv,
    g: GraphId,
    arrange: impl FnOnce(&Sketch) -> Result<Placement, E>,
) -> Result<Picture, E> {
    // Only dot turns its drawings.
    gv[g].rankdir2 &= !3;
    set_edge_type(gv, g, EDGETYPE_LINE);
    dot_init_node_edge(gv, g)?;
    let (parts, sketch) = sketch(gv, g)?;
    let placement = arrange(&sketch)?;
    place(gv, g, &parts, &placement)?;
    if gv[g].edge_type() != EDGETYPE_NONE {
        draw_lines(gv, g, &parts, &placement)?;
    }
    gv.state = GVSPLINES;
    compute_bb(gv, g);
    dotneato_postprocess(gv, g)?;
    Ok(emit_graph(gv, g)?)
}

fn sketch(gv: &mut Gv, g: GraphId) -> GvResult<(Parts, Sketch)> {
    let nodes = gv.agnodes(g);
    let positions: HashMap<NodeId, usize> =
        nodes.iter().enumerate().map(|(i, &n)| (n, i)).collect();
    let size_of = |gv: &Gv, l: Option<LabelId>| l.map(|l| gv[l].dimen);
    let mut found = Sketch::default();
    for &n in &nodes {
        let info = &gv[n];
        found.nodes.push(SketchNode {
            id: n,
            size: Pointf::new(info.lw + info.rw, info.ht),
            cluster: None,
            place: gv
                .agget(n, "pos")
                .map(|pos| pos.as_str().to_owned())
                .filter(|pos| !pos.is_empty()),
            is_pinned: gv.bool_attr(n, "pin"),
        });
    }
    let edges: Vec<EdgeId> = nodes.iter().flat_map(|&n| gv.agoutedges(g, n)).collect();
    for &e in &edges {
        let (tail, head) = (positions[&gv.agtail(e)], positions[&gv.aghead(e)]);
        found.edges.push(SketchEdge {
            tail,
            head,
            label: size_of(gv, gv[e].label),
        });
    }

    let mut clusters = Vec::new();
    let mut todo: Vec<(GraphId, Option<usize>)> =
        gv.agsubgs(g).iter().rev().map(|&sg| (sg, None)).collect();
    while let Some((sg, parent)) = todo.pop() {
        let mut around = parent;
        if gv.is_a_cluster(sg) && gv.agnnodes(sg) > 0 {
            gv.poll()?;
            do_graph_label(gv, sg)?;
            around = Some(clusters.len());
            clusters.push(sg);
            let owner = parent.map_or(g, |parent| clusters[parent]);
            gv[owner].clust.push(sg);
            found.clusters.push(SketchCluster {
                parent,
                label: size_of(gv, gv[sg].label),
            });
            for n in gv.agnodes(sg) {
                let home = &mut found.nodes[positions[&n]].cluster;
                if *home == parent {
                    *home = around;
                }
            }
        }
        todo.extend(gv.agsubgs(sg).iter().rev().map(|&inner| (inner, around)));
    }
    Ok((
        Parts {
            nodes,
            edges,
            clusters,
        },
        found,
    ))
}

fn place(gv: &mut Gv, g: GraphId, parts: &Parts, placement: &Placement) -> GvResult<()> {
    let is_complete = placement.centers.len() == parts.nodes.len()
        && placement.clusters.len() == parts.clusters.len()
        && placement.edges.len() == parts.edges.len();
    if !is_complete {
        return Err(GvError::Failed(
            "the places do not match the graph".to_owned(),
        ));
    }
    for (&n, &center) in parts.nodes.iter().zip(&placement.centers) {
        gv[n].coord = center;
    }
    for (&sg, &bb) in parts.clusters.iter().zip(&placement.clusters) {
        gv[sg].bb = bb;
    }
    do_graph_label(gv, g)?;
    for (&e, line) in parts.edges.iter().zip(&placement.edges) {
        if let (Some(l), Some(pos)) = (gv[e].label, line.label) {
            gv[l].pos = pos;
            gv[l].set = true;
        }
    }
    Ok(())
}

fn draw_lines(gv: &mut Gv, g: GraphId, parts: &Parts, placement: &Placement) -> GvResult<()> {
    // Edges between the same nodes lie side by side.
    let mut places: HashMap<(NodeId, NodeId), usize> = HashMap::new();
    let mut groups: Vec<Vec<EdgeId>> = Vec::new();
    for (&e, line) in parts.edges.iter().zip(&placement.edges) {
        gv.poll()?;
        if line.points.is_empty() {
            let (tail, head) = (gv.agtail(e), gv.aghead(e));
            let place = *places
                .entry((tail.min(head), tail.max(head)))
                .or_insert(groups.len());
            if place == groups.len() {
                groups.push(Vec::new());
            }
            groups[place].push(e);
        } else {
            draw_curve(gv, e, &line.points)?;
        }
    }
    for group in groups {
        gv.poll()?;
        let (tail, head) = (gv.agtail(group[0]), gv.aghead(group[0]));
        if tail == head {
            let (sizex, sizey) = (f64::from(gv[g].nodesep) / 2.0, gv[tail].ht / 2.0);
            make_self_edge(gv, &group, sizex, sizey, &SINFO)?;
            group.iter().for_each(|&e| add_edge_labels(gv, e));
        } else {
            make_straight_edges(gv, g, &group, EDGETYPE_LINE, &SINFO)?;
        }
    }
    Ok(())
}

/// The curves may end anywhere near the nodes: straight pieces join them to the ports, up to the outline.
fn draw_curve(gv: &mut Gv, e: EdgeId, points: &[Pointf]) -> GvResult<()> {
    let (Some(&first), Some(&last)) = (points.first(), points.last()) else {
        return Ok(());
    };
    let head = gv.aghead(e);
    let from = add_pointf(gv[gv.agtail(e)].coord, gv[e].tail_port.p);
    let to = add_pointf(gv[head].coord, gv[e].head_port.p);
    let mut line = vec![from, from, first];
    line.extend_from_slice(points);
    line.extend([last, to, to]);
    clip_and_install(gv, e, head, &mut line, &SINFO)?;
    add_edge_labels(gv, e);
    Ok(())
}
