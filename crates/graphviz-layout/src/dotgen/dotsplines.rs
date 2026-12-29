/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, dotgen/dotsplines.c: the edges of a drawing. Flat edges are in flatsplines.rs.

use std::cell::RefCell;
use std::ops::Add;

use crate::graph::{Gv, GvError, GvResult, qsort};
use crate::model::*;
use crate::ortho::ortho_routes;
use crate::route::{
    Path, PathEnd, SplineInfo, add_box, add_edge_labels, beginpath, clip_and_install, endpath,
    getsplinepoints, make_self_edge, make_straight_edges, place_portlabel, routepolylines,
    routesplines,
};
use crate::shapes::update_bb;

use super::cluster::mark_lowclusters;
use super::conc::portcmp;
use super::flatsplines::make_flat_edge;

/// number of subdivisions, re-aiming splines
const NSUB: usize = 9;
/// minimum width of a box in the edge path
const MINW: f64 = 16.0;
const HALFMINW: f64 = 8.0;

const FWDEDGE: i32 = 16;
pub(super) const BWDEDGE: i32 = 32;
const MAINGRAPH: i32 = 64;
const AUXGRAPH: i32 = 128;
const GRAPHTYPEMASK: i32 = 192;

/// `spline_info_t`
pub(super) struct SplineSpace {
    left_bound: f64,
    right_bound: f64,
    splinesep: f64,
    pub(super) multisep: f64,
    /// by rank from `first_rank`
    rank_box: Vec<Boxf>,
    first_rank: i32,
    pub(super) ends: RefCell<StaleEnds>,
}

/// `tend` and `hend` as the last edge left them. They are uninitialised variables in C, and a record that has no field at the
/// port sets the side but not the boxes, so that those of the edge before are used.
#[derive(Default)]
pub(super) struct StaleEnds([PathEnd; 2]);

impl StaleEnds {
    pub(super) fn end(&mut self, end: End) -> &mut PathEnd {
        &mut self.0[end as usize]
    }
}

/// An end of an edge.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum End {
    Tail,
    Head,
}

/// Whether `dot_splines_` works on the graph of the caller or on the copy that `make_flat_adj_edges` makes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Level {
    Main,
    FlatEdges,
}

pub(super) const SINFO: SplineInfo = SplineInfo {
    swap_ends: swap_ends_p,
    spline_merge,
    ignore_swap: false,
    is_ortho: false,
};

fn broken(what: &str) -> GvError {
    GvError::Failed(format!("edge routing: {what}"))
}

/// `makefwdedge`: a copy of `old` with its ends swapped.
pub(super) fn makefwdedge(gv: &mut Gv, old: EdgeId) -> GvResult<EdgeId> {
    let new = copy_edge(gv, old)?;
    let (tail, head) = (gv.agtail(old), gv.aghead(old));
    gv.set_agtail(new, head);
    gv.set_aghead(new, tail);
    let info = &mut gv[new];
    std::mem::swap(&mut info.tail_port, &mut info.head_port);
    info.edge_type = VIRTUAL;
    info.to_orig = Some(old);
    Ok(new)
}

/// A copy of the record without the splines, which nothing reads from a copy.
fn copy_edge(gv: &mut Gv, old: EdgeId) -> GvResult<EdgeId> {
    let new = gv.new_loose_edge(gv.agtail(old), gv.aghead(old), gv.edge_seq(old))?;
    let spl = gv[old].spl.take();
    gv[new] = gv[old].clone();
    gv[old].spl = spl;
    Ok(new)
}

fn getmainedge(gv: &Gv, e: EdgeId) -> EdgeId {
    let mut le = e;
    while let Some(virt) = gv[le].to_virt {
        le = virt;
    }
    while let Some(orig) = gv[le].to_orig {
        le = orig;
    }
    le
}

fn spline_merge(gv: &Gv, n: NodeId) -> bool {
    let info = &gv[n];
    info.node_type == VIRTUAL && (info.in_.len() > 1 || info.out.len() > 1)
}

fn swap_ends_p(gv: &Gv, mut e: EdgeId) -> bool {
    while let Some(orig) = gv[e].to_orig {
        e = orig;
    }
    let (tail, head) = (&gv[gv.agtail(e)], &gv[gv.aghead(e)]);
    if head.rank != tail.rank {
        return head.rank < tail.rank;
    }
    head.order < tail.order
}

fn swap_spline(s: &mut Splines) {
    s.list.reverse();
    for b in &mut s.list {
        b.list.reverse();
        std::mem::swap(&mut b.sflag, &mut b.eflag);
        std::mem::swap(&mut b.sp, &mut b.ep);
    }
}

/* Some back edges are reversed during layout and the reversed edge
 * is used to compute the spline. We would like to guarantee that
 * the order of control points always goes from tail to head, so
 * we reverse them if necessary.
 */
fn edge_normalize(gv: &mut Gv, g: GraphId) {
    for n in gv.agnodes(g) {
        for e in gv.agoutedges(g, n) {
            if swap_ends_p(gv, e)
                && let Some(spl) = gv[e].spl.as_deref_mut()
            {
                swap_spline(spl);
            }
        }
    }
}

/* In position, each node has its rw stored in mval and,
 * if a node is part of a loop, rw may be increased to
 * reflect the loops and associated labels. We restore
 * the original value here.
 */
fn restore_rw(gv: &mut Gv, n: NodeId) {
    let info = &mut gv[n];
    std::mem::swap(&mut info.rw, &mut info.mval);
}

fn reset_rw(gv: &mut Gv, g: GraphId) {
    for n in gv.agnodes(g) {
        if !gv[n].other.is_empty() {
            restore_rw(gv, n);
        }
    }
}

/// The nodes in `GD_nlist`.
fn fast_nodes(gv: &Gv, g: GraphId) -> Vec<NodeId> {
    std::iter::successors(gv[g].nlist, |&n| gv[n].next).collect()
}

/// Gives the label of a flat edge the position of its node.
fn place_flat_label(gv: &mut Gv, n: NodeId, fe: EdgeId) -> GvResult<LabelId> {
    let l = gv[fe]
        .label
        .ok_or_else(|| broken("the node for the label of a flat edge has no label"))?;
    gv[l].pos = gv[n].coord;
    gv[l].set = true;
    Ok(l)
}

/* Set edge label position information for regular and non-adjacent flat edges.
 * Dot has allocated space and position for these labels. This info will be
 * used when routing orthogonal edges.
 */
fn set_edge_label_pos(gv: &mut Gv, g: GraphId) -> GvResult<()> {
    for n in fast_nodes(gv, g) {
        if gv[n].node_type != VIRTUAL {
            continue;
        }
        let label = if let Some(fe) = gv[n].alg {
            Some(place_flat_label(gv, n, fe)?)
        } else {
            if gv[n].label.is_some() {
                place_vnlabel(gv, n)?;
            }
            gv[n].label
        };
        if let Some(l) = label {
            update_bb(gv, g, l);
        }
    }
    Ok(())
}

/// If the splines attribute is defined but equal to "", skip edge routing.
pub fn dot_splines(gv: &mut Gv, g: GraphId) -> GvResult<()> {
    dot_splines_(gv, g, Level::Main)
}

/// Main spline routing code. The recursive call in `make_flat_edge` does without normalization, so that the edge will only be
/// normalized once in the top level call of `dot_splines`.
pub(super) fn dot_splines_(gv: &mut Gv, g: GraphId, level: Level) -> GvResult<()> {
    let et = gv[g].edge_type();
    let root = gv.agroot(g);
    let has_edge_labels = gv[root].has_labels & EDGE_LABEL != 0;
    match et {
        EDGETYPE_NONE => return Ok(()),
        EDGETYPE_ORTHO => {
            reset_rw(gv, g);
            if has_edge_labels {
                set_edge_label_pos(gv, g)?;
            }
            ortho_edges(gv, g, has_edge_labels)?;
        }
        _ => {
            if et == EDGETYPE_CURVED {
                reset_rw(gv, g);
                if has_edge_labels {
                    gv.warn("edge labels with splines=curved not supported in dot - use xlabels");
                }
            }
            route_all(gv, g, et, level)?;
            // normalize splines so they always go from tail to head; place_portlabel relies on this being done first
            if level == Level::Main {
                edge_normalize(gv, g);
            }
        }
    }
    place_port_labels(gv, g);
    gv.state = GVSPLINES;
    gv.edge_labels_done = true;
    Ok(())
}

/// `orthoEdges`
fn ortho_edges(gv: &mut Gv, g: GraphId, has_edge_labels: bool) -> GvResult<()> {
    const ORTHO: SplineInfo = SplineInfo {
        swap_ends: |_, _| false,
        spline_merge: |_, _| false,
        ignore_swap: true,
        is_ortho: true,
    };
    if has_edge_labels {
        gv.warn("Orthogonal edges do not currently handle edge labels. Try using xlabels.");
    }
    let routes = ortho_routes(gv, g)?.ok_or_else(|| broken("no maze for orthogonal edges"))?;
    for (e, mut ps) in routes {
        clip_and_install(gv, e, gv.aghead(e), &mut ps, &ORTHO)?;
        add_edge_labels(gv, e);
    }
    Ok(())
}

fn place_port_labels(gv: &mut Gv, g: GraphId) {
    // FIX: head and tail labels are not part of cluster bbox
    let syms = &gv.syms;
    let (has_head, has_tail) = (syms.e_headlabel.is_some(), syms.e_taillabel.is_some());
    if syms.e_labelangle.is_none() && syms.e_labeldistance.is_none() {
        return;
    }
    for n in gv.agnodes(g) {
        if has_head {
            for e in gv.aginedges(g, n) {
                let e = e.out_half();
                if let Some(l) = gv[e].head_label {
                    place_portlabel(gv, e, true);
                    update_bb(gv, g, l);
                }
            }
        }
        if has_tail {
            for e in gv.agoutedges(g, n) {
                if let Some(l) = gv[e].tail_label
                    && place_portlabel(gv, e, false)
                {
                    update_bb(gv, g, l);
                }
            }
        }
    }
}

/// Computes the boundaries and the list of edges to route, with their flags in `tree_index`.
fn collect_edges(gv: &mut Gv, g: GraphId, sd: &mut SplineSpace) -> GvResult<(Vec<EdgeId>, usize)> {
    let mut edges = Vec::new();
    let mut n_nodes = 0;
    for i in gv[g].minrank..=gv[g].maxrank {
        let count = gv[g]
            .rank
            .get(i)
            .ok_or_else(|| broken("a rank is missing"))?
            .n;
        n_nodes += usize::try_from(count).unwrap_or(0);
        if let Some(n) = gv.rank_v(g, i, 0) {
            sd.left_bound = c_min(sd.left_bound, gv[n].coord.x - gv[n].lw);
        }
        if count != 0
            && let Some(n) = gv.rank_v(g, i, count - 1)
        {
            sd.right_bound = c_max(sd.right_bound, gv[n].coord.x + gv[n].rw);
        }
        sd.left_bound -= MINW;
        sd.right_bound += MINW;

        for j in 0..count {
            let n = gv
                .rank_v(g, i, j)
                .ok_or_else(|| broken("a place in a rank is empty"))?;
            // if n is the label of a flat edge, copy its position to the label.
            if let Some(fe) = gv[n].alg {
                place_flat_label(gv, n, fe)?;
            }
            if gv[n].node_type != NORMAL && !spline_merge(gv, n) {
                continue;
            }
            for e in gv[n].out.clone() {
                if gv[e].edge_type == FLATORDER || gv[e].edge_type == IGNORED {
                    continue;
                }
                setflags(gv, e, REGULAREDGE, FWDEDGE, MAINGRAPH);
                edges.push(e);
            }
            for e in gv[n].flat_out.clone() {
                setflags(gv, e, FLATEDGE, 0, AUXGRAPH);
                edges.push(e);
            }
            if !gv[n].other.is_empty() {
                if gv[n].node_type == NORMAL {
                    restore_rw(gv, n);
                }
                for e in gv[n].other.clone() {
                    setflags(gv, e, 0, 0, AUXGRAPH);
                    edges.push(e);
                }
            }
        }
    }
    Ok((edges, n_nodes))
}

fn route_all(gv: &mut Gv, g: GraphId, et: u16, level: Level) -> GvResult<()> {
    mark_lowclusters(gv, g)?;
    let nodesep = gv[g].nodesep;
    let first_rank = gv[g].minrank.min(0);
    let ranks = usize::try_from(i64::from(gv[g].maxrank) - i64::from(first_rank) + 1).unwrap_or(0);
    let mut sd = SplineSpace {
        left_bound: 0.0,
        right_bound: 0.0,
        splinesep: f64::from(nodesep / 4),
        multisep: f64::from(nodesep),
        rank_box: vec![Boxf::default(); ranks],
        first_rank,
        ends: RefCell::default(),
    };
    let (mut edges, n_nodes) = collect_edges(gv, g, &mut sd)?;

    /* Sort so that equivalent edges are contiguous.
     * Equivalence should basically mean that 2 edges have the
     * same set {(tailnode,tailport),(headnode,headport)}, or
     * alternatively, the edges would be routed identically if
     * routed separately.
     */
    qsort(&mut edges, &mut |&e0, &e1| edgecmp(gv, e0, e1));

    // the boxes behind the used ones are read, so they have to be there
    let mut path = Path {
        boxes: vec![Boxf::default(); n_nodes + 20 * 2 * NSUB],
        ..Path::default()
    };

    if et == EDGETYPE_LINE {
        place_regular_labels(gv, g)?;
    }

    let mut rest = edges.as_slice();
    while !rest.is_empty() {
        gv.poll()?;
        let (group, others) = rest.split_at(count_equivalent(gv, rest));
        rest = others;
        route_group(gv, g, &mut sd, &mut path, group, et, level)?;
    }

    for n in fast_nodes(gv, g) {
        if let Some(l) = gv[n].label.filter(|_| gv[n].node_type == VIRTUAL) {
            place_vnlabel(gv, n)?;
            update_bb(gv, g, l);
        }
    }
    Ok(())
}

fn place_regular_labels(gv: &mut Gv, g: GraphId) -> GvResult<()> {
    for n in fast_nodes(gv, g) {
        if gv[n].node_type == VIRTUAL && gv[n].label.is_some() {
            place_vnlabel(gv, n)?;
        }
    }
    Ok(())
}

/// The ports that decide whether edges are equivalent, in the forward direction.
fn sample_ports(gv: &Gv, e: EdgeId, main: EdgeId) -> (&Port, &Port) {
    let info = &gv[e];
    let info = if info.tail_port.defined || info.head_port.defined {
        info
    } else {
        &gv[main]
    };
    if info.tree_index & BWDEDGE != 0 {
        return (&info.head_port, &info.tail_port);
    }
    (&info.tail_port, &info.head_port)
}

/// How many edges at the start of the sorted list are routed together.
fn count_equivalent(gv: &Gv, edges: &[EdgeId]) -> usize {
    let e0 = edges[0];
    let le0 = getmainedge(gv, e0);
    let (tail0, head0) = sample_ports(gv, e0, le0);
    let is_equivalent = |&e1: &EdgeId| {
        let le1 = getmainedge(gv, e1);
        if le0 != le1 {
            return false;
        }
        if gv[e0].adjacent {
            return true; // all flat adjacent edges at once
        }
        let (tail1, head1) = sample_ports(gv, e1, le1);
        let is_flat = gv[e0].tree_index & EDGETYPEMASK == FLATEDGE;
        portcmp(tail0, tail1) == 0
            && portcmp(head0, head1) == 0
            && !(is_flat && gv[e0].label != gv[e1].label)
            && gv[e1].tree_index & MAINGRAPH == 0 // Aha! -C is on
    };
    1 + edges[1..].iter().take_while(|e| is_equivalent(e)).count()
}

fn route_group(
    gv: &mut Gv,
    g: GraphId,
    sd: &mut SplineSpace,
    path: &mut Path,
    group: &[EdgeId],
    et: u16,
    level: Level,
) -> GvResult<()> {
    let e0 = group[0];
    let (tail, head) = (gv.agtail(e0), gv.aghead(e0));
    if et == EDGETYPE_CURVED {
        let mut edgelist = group.to_vec();
        edgelist[0] = getmainedge(gv, e0);
        return make_straight_edges(gv, g, &edgelist, et, &SINFO);
    }
    if tail == head {
        let sizey = loop_height(gv, g, tail)?;
        make_self_edge(gv, group, sd.multisep, sizey / 2.0, &SINFO)?;
        for &e in group {
            if let Some(l) = gv[e].label {
                update_bb(gv, g, l);
            }
        }
        return Ok(());
    }
    if gv[tail].rank == gv[head].rank {
        return make_flat_edge(gv, g, sd, path, group, et, level);
    }
    make_regular_edge(gv, g, sd, path, group, et)
}

/// The space above or below a node for its loops.
fn loop_height(gv: &Gv, g: GraphId, n: NodeId) -> GvResult<f64> {
    let first_y = |r| {
        let v = gv
            .rank_v(g, r, 0)
            .ok_or_else(|| broken("the rank next to a loop is empty"))?;
        Ok::<f64, GvError>(gv[v].coord.y)
    };
    let y = gv[n].coord.y;
    let r = gv[n].rank;
    if r == gv[g].maxrank {
        return if r > 0 {
            Ok(first_y(r - 1)? - y)
        } else {
            Ok(gv[n].ht)
        };
    }
    if r == gv[g].minrank {
        return Ok(y - first_y(r + 1)?);
    }
    let upy = first_y(r - 1)? - y;
    let dwny = y - first_y(r + 1)?;
    Ok(fmin(upy, dwny))
}

/// assign position of an edge label from its virtual node. This is for regular edges only.
fn place_vnlabel(gv: &mut Gv, n: NodeId) -> GvResult<()> {
    if gv[n].in_.is_empty() {
        return Ok(()); // skip flat edge labels here
    }
    let e = crate::route::normal_edge(gv, first_out(gv, n)?);
    let l = gv[e]
        .label
        .ok_or_else(|| broken("the edge of a label's node has no label"))?;
    let dimen = gv[l].dimen;
    let width = if gv[gv.node_root(n)].flip() {
        dimen.y
    } else {
        dimen.x
    };
    let coord = gv[n].coord;
    let label = &mut gv[l];
    label.pos = Pointf::new(coord.x + width / 2.0, coord.y);
    label.set = true;
    Ok(())
}

fn setflags(gv: &mut Gv, e: EdgeId, hint1: i32, hint2: i32, f3: i32) {
    let (tail, head) = (gv.agtail(e), gv.aghead(e));
    let has_port = gv[e].tail_port.defined || gv[e].head_port.defined;
    let f1 = if hint1 != 0 {
        hint1
    } else if tail == head {
        if has_port { SELFWPEDGE } else { SELFNPEDGE }
    } else if gv[tail].rank == gv[head].rank {
        FLATEDGE
    } else {
        REGULAREDGE
    };
    let is_forward = match f1 {
        REGULAREDGE => gv[tail].rank < gv[head].rank,
        FLATEDGE => gv[tail].order < gv[head].order,
        _ => true,
    };
    let f2 = match hint2 {
        0 if is_forward => FWDEDGE,
        0 => BWDEDGE,
        _ => hint2,
    };
    gv[e].tree_index = f1 | f2 | f3;
}

/* lexicographically order edges by
 *  - edge type
 *  - |rank difference of nodes|
 *  - |x difference of nodes|
 *  - id of witness edge for equivalence class
 *  - port comparison
 *  - graph type
 *  - edge id
 *
 * The original means to compare the labels of flat edges too, but tests the graph type for that, which never matches.
 */
fn edgecmp(gv: &Gv, e0: EdgeId, e1: EdgeId) -> i32 {
    fn cmp<T: PartialOrd>(a: T, b: T) -> i32 {
        if a < b {
            return -1;
        }
        i32::from(a > b)
    }
    let edge_type = |e: EdgeId| gv[e].tree_index & EDGETYPEMASK;
    let graph_type = |e: EdgeId| gv[e].tree_index & GRAPHTYPEMASK;
    let mut rv = cmp(edge_type(e1), edge_type(e0));
    if rv != 0 {
        return rv;
    }
    let (le0, le1) = (getmainedge(gv, e0), getmainedge(gv, e1));
    let rank_span = |e: EdgeId| {
        gv[gv.agtail(e)]
            .rank
            .wrapping_sub(gv[gv.aghead(e)].rank)
            .wrapping_abs()
    };
    rv = cmp(rank_span(le0), rank_span(le1));
    if rv != 0 {
        return rv;
    }
    let x_span = |e: EdgeId| (gv[gv.agtail(e)].coord.x - gv[gv.aghead(e)].coord.x).abs();
    rv = cmp(x_span(le0), x_span(le1));
    if rv != 0 {
        return rv;
    }
    // This provides a cheap test for edges having the same set of endpoints.
    rv = cmp(gv.edge_seq(le0), gv.edge_seq(le1));
    if rv != 0 {
        return rv;
    }
    let (tail0, head0) = sample_ports(gv, e0, le0);
    let (tail1, head1) = sample_ports(gv, e1, le1);
    rv = portcmp(tail0, tail1);
    if rv != 0 {
        return rv;
    }
    rv = portcmp(head0, head1);
    if rv != 0 {
        return rv;
    }
    rv = cmp(graph_type(e0), graph_type(e1));
    if rv != 0 {
        return rv;
    }
    cmp(gv.edge_seq(e0), gv.edge_seq(e1))
}

/* regular edges */

/// Return true if p3 is to left of ray p1->p2
fn left_of(p1: Pointf, p2: Pointf, p3: Pointf) -> bool {
    (p1.y - p2.y) * (p3.x - p2.x) - (p3.y - p2.y) * (p1.x - p2.x) > 0.0
}

/* Create an edge as line segment. We guarantee that the points
 * are always drawn downwards. This means that for flipped edges,
 * we draw from the head to the tail. The routine returns the
 * points and the end node of the edge.
 *
 * If the edge has a label, the edge is draw as two segments, with
 * the bend near the label.
 *
 * If the endpoints are on adjacent ranks, revert to usual code by
 * returning None.
 * This is done because the usual code handles the interaction of
 * multiple edges better.
 */
fn make_line_edge(gv: &Gv, g: GraphId, fe: EdgeId) -> Option<(Vec<Pointf>, NodeId)> {
    let e = crate::route::normal_edge(gv, fe);
    let (hn, tn) = (gv.aghead(e), gv.agtail(e));
    let delr = (gv[hn].rank - gv[tn].rank).abs();
    if delr == 1 || (delr == 2 && gv[gv.agroot(g)].has_labels & EDGE_LABEL != 0) {
        return None;
    }
    let tail_point = gv[tn].coord.add(gv[e].tail_port.p);
    let head_point = gv[hn].coord.add(gv[e].head_port.p);
    let (end_node, startp, endp) = if gv.agtail(fe) == tn {
        (hn, tail_point, head_point)
    } else {
        (tn, head_point, tail_point)
    };
    let Some(l) = gv[e].label else {
        return Some((vec![startp, startp, endp, endp], end_node));
    };

    let dimen = gv[l].dimen;
    let size = if gv[gv.node_root(hn)].flip() {
        dimen.exch_xy()
    } else {
        dimen
    };
    let mut lp = gv[l].pos;
    if left_of(endp, startp, lp) {
        lp.x += size.x / 2.0;
        lp.y -= size.y / 2.0;
    } else {
        lp.x -= size.x / 2.0;
        lp.y += size.y / 2.0;
    }
    Some((vec![startp, startp, lp, lp, lp, endp, endp], end_node))
}

fn first_out(gv: &Gv, n: NodeId) -> GvResult<EdgeId> {
    gv[n]
        .out
        .first()
        .copied()
        .ok_or_else(|| broken("a virtual node has no edge to go on"))
}

/// The last box of an end. Without any C reads what lies before them; the box of the node is the sensible one then.
pub(super) fn last_box(endp: &PathEnd) -> Boxf {
    endp.boxes().last().copied().unwrap_or(endp.nb)
}

/// Adds a box that has an area.
pub(super) fn push_box(endp: &mut PathEnd, b: Boxf) -> GvResult<()> {
    if b.ll.x < b.ur.x && b.ll.y < b.ur.y {
        *endp
            .boxes
            .get_mut(endp.boxn)
            .ok_or_else(|| broken("the end of an edge has too many boxes"))? = b;
        endp.boxn += 1;
    }
    Ok(())
}

/// The copies of a long edge that the ends of its path are computed from.
struct LongEdge {
    /// from the tail to the first virtual node after the head of the edge
    start: EdgeId,
    /// the whole edge, going down
    whole: EdgeId,
}

fn long_edge(gv: &mut Gv, e: EdgeId) -> GvResult<LongEdge> {
    let start = copy_edge(gv, e)?;
    let whole = if gv[e].tree_index & BWDEDGE != 0 {
        let whole = makefwdedge(gv, e)?;
        let head = gv.aghead(e);
        gv.set_agtail(start, head);
        gv[start].tail_port = gv[e].head_port.clone();
        whole
    } else {
        copy_edge(gv, e)?
    };
    let mut le = getmainedge(gv, e);
    while let Some(virt) = gv[le].to_virt {
        le = virt;
    }
    let head = gv.aghead(le);
    gv.set_aghead(start, head);
    let info = &mut gv[start];
    info.head_port.defined = false;
    info.edge_type = VIRTUAL;
    info.head_port.p = Pointf::default();
    info.to_orig = Some(e);
    Ok(LongEdge { start, whole })
}

fn rank_ht1(gv: &Gv, g: GraphId, n: NodeId) -> f64 {
    gv[g].rank.get(gv[n].rank).map_or(0.0, |rank| rank.ht1)
}

pub(super) fn rank_ht2(gv: &Gv, g: GraphId, n: NodeId) -> f64 {
    gv[g].rank.get(gv[n].rank).map_or(0.0, |rank| rank.ht2)
}

/// Routes the path that is in `path`; lines get their four points.
fn route_path(gv: &mut Gv, path: &mut Path, et: u16) -> GvResult<Option<Vec<Pointf>>> {
    if et == EDGETYPE_SPLINE {
        return routesplines(gv, path);
    }
    let Some(ps) = routepolylines(gv, path)? else {
        return Ok(None);
    };
    match (ps.first(), ps.last()) {
        /* Here we have used the polyline case to handle
         * an edge between two nodes on adjacent ranks. If the
         * results really is a polyline, straighten it.
         */
        (Some(&first), Some(&last)) if et == EDGETYPE_LINE && ps.len() > 4 => {
            Ok(Some(vec![first, first, last, last]))
        }
        _ => Ok(Some(ps)),
    }
}

/// Computes the control points of an edge that goes down, and the node it ends in. `None` when no route was found.
fn route_regular_edge(
    gv: &mut Gv,
    g: GraphId,
    sp: &mut SplineSpace,
    path: &mut Path,
    fe: EdgeId,
    whole: Option<EdgeId>,
    et: u16,
) -> GvResult<Option<(Vec<Pointf>, NodeId)>> {
    let min_straight = if gv[gv.agroot(g)].has_labels & EDGE_LABEL != 0 {
        4 + 1
    } else {
        2 + 1
    };
    let mut pointfs: Vec<Pointf> = Vec::new();
    let mut boxes: Vec<Boxf> = Vec::new();
    let mut e = fe;
    let mut segfirst = e;
    let mut tn = gv.agtail(e);
    let mut hn = gv.aghead(e);
    let [mut tend, mut hend] = sp.ends.get_mut().0;
    let mut b = maximal_bbox(gv, g, sp, tn, None, Some(e));
    tend.nb = b;
    let merge = spline_merge(gv, tn);
    beginpath(gv, path, e, REGULAREDGE, &mut tend, merge)?;
    let last = last_box(&tend);
    b.ur.y = last.ur.y;
    b.ll.y = last.ll.y;
    push_box(
        &mut tend,
        makeregularend(b, BOTTOM, gv[tn].coord.y - rank_ht1(gv, g, tn)),
    )?;
    let mut smode = false;
    let mut si = false;
    let mut sl = 0;
    while gv[hn].node_type == VIRTUAL && !spline_merge(gv, hn) {
        boxes.push(rank_box(gv, g, sp, gv[tn].rank)?);
        if !smode {
            sl = straight_len(gv, hn)?;
            if sl >= min_straight {
                smode = true;
                si = true;
                sl -= 2;
            }
        }
        let next = first_out(gv, hn)?;
        let around = maximal_bbox(gv, g, sp, hn, Some(e), Some(next));
        if !smode || si {
            si = false;
            boxes.push(around);
            e = next;
            tn = gv.agtail(e);
            hn = gv.aghead(e);
            continue;
        }
        hend.nb = around;
        let merge = spline_merge(gv, hn);
        endpath(gv, path, e, REGULAREDGE, &mut hend, merge)?;
        b = makeregularend(last_box(&hend), TOP, gv[hn].coord.y + rank_ht2(gv, g, hn));
        push_box(&mut hend, b)?;
        path.end.theta = std::f64::consts::PI / 2.0;
        path.end.constrained = true;
        sp.ends.get_mut().0 = [tend, hend];
        completeregularpath(gv, path, segfirst, e, &tend, &hend, &boxes);
        let Some(ps) = route_path(gv, path, et)? else {
            return Ok(None);
        };
        pointfs.extend(ps);
        e = straight_path(gv, first_out(gv, hn)?, sl, &mut pointfs)?;
        recover_slack(gv, segfirst, path)?;
        segfirst = e;
        tn = gv.agtail(e);
        hn = gv.aghead(e);
        boxes.clear();
        tend.nb = maximal_bbox(gv, g, sp, tn, gv[tn].in_.first().copied(), Some(e));
        let merge = spline_merge(gv, tn);
        beginpath(gv, path, e, REGULAREDGE, &mut tend, merge)?;
        b = makeregularend(
            last_box(&tend),
            BOTTOM,
            gv[tn].coord.y - rank_ht1(gv, g, tn),
        );
        push_box(&mut tend, b)?;
        path.start.theta = -std::f64::consts::PI / 2.0;
        path.start.constrained = true;
        smode = false;
    }
    boxes.push(rank_box(gv, g, sp, gv[tn].rank)?);
    b = maximal_bbox(gv, g, sp, hn, Some(e), None);
    hend.nb = b;
    let merge = spline_merge(gv, gv.aghead(e));
    endpath(gv, path, whole.unwrap_or(e), REGULAREDGE, &mut hend, merge)?;
    let last = last_box(&hend);
    b.ur.y = last.ur.y;
    b.ll.y = last.ll.y;
    push_box(
        &mut hend,
        makeregularend(b, TOP, gv[hn].coord.y + rank_ht2(gv, g, hn)),
    )?;
    sp.ends.get_mut().0 = [tend, hend];
    completeregularpath(gv, path, segfirst, e, &tend, &hend, &boxes);
    let Some(ps) = route_path(gv, path, et)? else {
        return Ok(None);
    };
    pointfs.extend(ps);
    recover_slack(gv, segfirst, path)?;
    Ok(Some((pointfs, gv.aghead(whole.unwrap_or(e)))))
}

fn make_regular_edge(
    gv: &mut Gv,
    g: GraphId,
    sp: &mut SplineSpace,
    path: &mut Path,
    edges: &[EdgeId],
    et: u16,
) -> GvResult<()> {
    let e = edges[0];
    let mut whole = None;
    let mut fe = e;
    if (gv[gv.agtail(e)].rank - gv[gv.aghead(e)].rank).abs() > 1 {
        let copies = long_edge(gv, e)?;
        fe = copies.start;
        whole = Some(copies.whole);
    } else if gv[e].tree_index & BWDEDGE != 0 {
        fe = makefwdedge(gv, e)?;
    }

    // compute the spline points for the edge
    let line = if et == EDGETYPE_LINE {
        make_line_edge(gv, g, fe)
    } else {
        None
    };
    let routed = match line {
        Some(line) => Some(line),
        None => route_regular_edge(gv, g, sp, path, fe, whole, et)?,
    };
    let Some((mut pointfs, hn)) = routed else {
        return Ok(());
    };

    // make copies of the spline points, one per multi-edge
    if edges.len() == 1 {
        return clip_and_install(gv, fe, hn, &mut pointfs, &SINFO);
    }
    let inner = 1..pointfs.len().saturating_sub(1).max(1);
    let dx = sp.multisep * (edges.len() - 1) as f64 / 2.0;
    for p in &mut pointfs[inner.clone()] {
        p.x -= dx;
    }
    clip_and_install(gv, fe, hn, &mut pointfs.clone(), &SINFO)?;
    for &e in &edges[1..] {
        let e = if gv[e].tree_index & BWDEDGE != 0 {
            makefwdedge(gv, e)?
        } else {
            e
        };
        for p in &mut pointfs[inner.clone()] {
            p.x += sp.multisep;
        }
        clip_and_install(gv, e, gv.aghead(e), &mut pointfs.clone(), &SINFO)?;
    }
    Ok(())
}

fn completeregularpath(
    gv: &mut Gv,
    path: &mut Path,
    first: EdgeId,
    last: EdgeId,
    tendp: &PathEnd,
    hendp: &PathEnd,
    boxes: &[Boxf],
) {
    let neighbors = [
        top_bound(gv, first, -1),
        top_bound(gv, first, 1),
        bot_bound(gv, last, -1),
        bot_bound(gv, last, 1),
    ];
    if neighbors
        .into_iter()
        .flatten()
        .any(|f| getsplinepoints(gv, f).is_none())
    {
        return;
    }
    for &b in tendp.boxes() {
        add_box(path, b);
    }
    let fb = path.nbox + 1;
    let lb = fb.wrapping_add(boxes.len()).wrapping_sub(3);
    for &b in boxes {
        add_box(path, b);
    }
    for &b in hendp.boxes().iter().rev() {
        add_box(path, b);
    }
    adjustregularpath(path, fb, lb);
}

/* Add box to fill between node and interrank space. Needed because
 * nodes in a given rank can differ in height.
 * for now, regular edges always go from top to bottom
 */
pub(super) fn makeregularend(b: Boxf, side: u8, y: f64) -> Boxf {
    if side == BOTTOM {
        return Boxf {
            ll: Pointf::new(b.ll.x, y),
            ur: Pointf::new(b.ur.x, b.ll.y),
        };
    }
    Boxf {
        ll: Pointf::new(b.ll.x, b.ur.y),
        ur: Pointf::new(b.ur.x, y),
    }
}

/* make sure the path is wide enough.
 * the % 2 was so that in rank boxes would only be grown if
 * they were == 0 while inter-rank boxes could be stretched to a min
 * width.
 * The list of boxes has three parts: tail boxes, path boxes, and head
 * boxes. (Note that because of back edges, the tail boxes might actually
 * belong to the head node, and vice versa.) fb is the index of the
 * first interrank path box and lb is the last interrank path box.
 * If fb > lb, there are none.
 *
 * The second for loop was added by ek long ago, and apparently is intended
 * to guarantee an overlap between adjacent boxes of at least MINW.
 * It doesn't do this.
 *
 * lb can wrap around below 0, as size_t does. The first loop also goes over boxes behind the used ones.
 */
fn adjustregularpath(path: &mut Path, fb: usize, lb: usize) {
    let end = lb.wrapping_add(1);
    for i in fb - 1..end.min(path.boxes.len()).max(fb - 1) {
        let bp1 = &mut path.boxes[i];
        let is_narrow = if i.wrapping_sub(fb) % 2 == 0 {
            bp1.ll.x >= bp1.ur.x
        } else {
            bp1.ll.x + MINW > bp1.ur.x
        };
        if is_narrow {
            let x = (bp1.ll.x + bp1.ur.x) / 2.0;
            bp1.ll.x = x - HALFMINW;
            bp1.ur.x = x + HALFMINW;
        }
    }
    for i in 0..path.nbox.saturating_sub(1) {
        let [bp1, bp2] = &mut path.boxes[i..i + 2] else {
            return;
        };
        if i >= fb && i <= lb && (i - fb).is_multiple_of(2) {
            if bp1.ll.x + MINW > bp2.ur.x {
                bp2.ur.x = bp1.ll.x + MINW;
            }
            if bp1.ur.x - MINW < bp2.ll.x {
                bp2.ll.x = bp1.ur.x - MINW;
            }
        } else if i + 1 >= fb && i < lb && (i + 1 - fb).is_multiple_of(2) {
            if bp1.ll.x + MINW > bp2.ur.x {
                bp1.ll.x = bp2.ur.x - MINW;
            }
            if bp1.ur.x - MINW < bp2.ll.x {
                bp1.ur.x = bp2.ll.x + MINW;
            }
        }
    }
}

fn rank_box(gv: &Gv, g: GraphId, sp: &mut SplineSpace, r: i32) -> GvResult<Boxf> {
    let slot = usize::try_from(r.wrapping_sub(sp.first_rank))
        .ok()
        .and_then(|at| sp.rank_box.get_mut(at));
    let slot = slot.ok_or_else(|| broken("an edge leaves the ranks"))?;
    if slot.ll.x == slot.ur.x {
        let empty = || broken("an edge crosses an empty rank");
        let left0 = gv.rank_v(g, r, 0).ok_or_else(empty)?;
        let left1 = gv.rank_v(g, r + 1, 0).ok_or_else(empty)?;
        slot.ll.x = sp.left_bound;
        slot.ll.y = gv[left1].coord.y + gv[g].rank[r + 1].ht2;
        slot.ur.x = sp.right_bound;
        slot.ur.y = gv[left0].coord.y - gv[g].rank[r].ht1;
    }
    Ok(*slot)
}

/// returns count of vertically aligned edges starting at n
fn straight_len(gv: &Gv, n: NodeId) -> GvResult<i32> {
    let mut cnt = 0;
    let mut v = n;
    loop {
        v = gv.aghead(first_out(gv, v)?);
        let info = &gv[v];
        if info.node_type != VIRTUAL
            || info.out.len() != 1
            || info.in_.len() != 1
            || info.coord.x != gv[n].coord.x
        {
            return Ok(cnt);
        }
        cnt += 1;
    }
}

fn straight_path(gv: &Gv, e: EdgeId, cnt: i32, plist: &mut Vec<Pointf>) -> GvResult<EdgeId> {
    let mut f = e;
    for _ in 0..cnt {
        f = first_out(gv, gv.aghead(f))?;
    }
    if let Some(&last) = plist.last() {
        plist.extend([last, last]);
    }
    Ok(f)
}

fn recover_slack(gv: &mut Gv, e: EdgeId, p: &Path) -> GvResult<()> {
    let boxes = &p.boxes[..p.nbox.min(p.boxes.len())];
    let mut b = 0; // skip first rank box
    let mut vn = gv.aghead(e);
    while gv[vn].node_type == VIRTUAL && !spline_merge(gv, vn) {
        let next = gv.aghead(first_out(gv, vn)?);
        let y = gv[vn].coord.y;
        while b < boxes.len() && boxes[b].ll.y > y {
            b += 1;
        }
        let Some(space) = boxes.get(b) else { break };
        let node = std::mem::replace(&mut vn, next);
        if space.ur.y < y {
            continue;
        }
        let (lx, rx) = (space.ll.x, space.ur.x);
        if gv[node].label.is_some() {
            resize_vn(gv, node, lx, rx, rx + gv[node].rw);
        } else {
            resize_vn(gv, node, lx, (lx + rx) / 2.0, rx);
        }
    }
    Ok(())
}

fn resize_vn(gv: &mut Gv, vn: NodeId, lx: f64, cx: f64, rx: f64) {
    let info = &mut gv[vn];
    info.coord.x = cx;
    info.lw = cx - lx;
    info.rw = rx - cx;
}

fn has_spline(gv: &Gv, f: EdgeId) -> bool {
    gv[f].spl.is_some() || gv[f].to_orig.is_some_and(|orig| gv[orig].spl.is_some())
}

/// The routed edge of `list` whose other end is next to that of `e`. side > 0 means right. side < 0 means left
fn neighbor_edge(
    gv: &Gv,
    list: &[EdgeId],
    e: EdgeId,
    side: i32,
    end: fn(&Gv, EdgeId) -> NodeId,
) -> Option<EdgeId> {
    let order = |f| gv[end(gv, f)].order;
    let mut ans = None;
    for &f in list {
        if side * (order(f) - order(e)) <= 0 || !has_spline(gv, f) {
            continue;
        }
        if ans.is_none_or(|ans| side * (order(ans) - order(f)) > 0) {
            ans = Some(f);
        }
    }
    ans
}

fn top_bound(gv: &Gv, e: EdgeId, side: i32) -> Option<EdgeId> {
    neighbor_edge(gv, &gv[gv.agtail(e)].out, e, side, Gv::aghead)
}

fn bot_bound(gv: &Gv, e: EdgeId, side: i32) -> Option<EdgeId> {
    neighbor_edge(gv, &gv[gv.aghead(e)].in_, e, side, Gv::agtail)
}

/* common routines */

fn cl_vninside(gv: &Gv, cl: GraphId, n: NodeId) -> bool {
    crate::shapes::geom::inside(gv[n].coord, gv[cl].bb)
}

/// The clusters of the ends of the edge that a virtual node is on.
fn end_clusters(gv: &Gv, n: NodeId) -> (Option<GraphId>, Option<GraphId>) {
    let orig = gv[n].out.first().and_then(|&e| gv[e].to_orig);
    orig.map_or((None, None), |orig| {
        (gv[gv.agtail(orig)].clust, gv[gv.aghead(orig)].clust)
    })
}

/// returns the cluster of (adj) that interferes with n
///
/// All nodes belong to some cluster, which may be the root graph. For the following, we only want a cluster if it is a real
/// cluster. It is not clear this will handle all potential problems. It seems one could have hcl and tcl contained in cl, which
/// would also cause problems.
fn cl_bound(gv: &Gv, g: GraphId, n: NodeId, adj: NodeId) -> Option<GraphId> {
    let (tcl, hcl) = if gv[n].node_type == NORMAL {
        (gv[n].clust, gv[n].clust)
    } else {
        end_clusters(gv, n)
    };
    let interferes = |cl: &GraphId| *cl != g && Some(*cl) != tcl && Some(*cl) != hcl;
    if gv[adj].node_type == NORMAL {
        return gv[adj].clust.filter(interferes);
    }
    let (tail, head) = end_clusters(gv, adj);
    let contains_adj = |cl: &GraphId| interferes(cl) && cl_vninside(gv, *cl, adj);
    tail.filter(contains_adj)
        .or_else(|| head.filter(contains_adj))
}

/* Return an initial bounding box to be used for building the
 * beginning or ending of the path of boxes.
 * Height reflects height of tallest node on rank.
 * The extra space provided by FUDGE allows begin/endpath to create a box
 * FUDGE-2 away from the node, so the routing can avoid the node and the
 * box is at least 2 wide.
 */
const FUDGE: f64 = 4.0;

pub(super) fn maximal_bbox(
    gv: &Gv,
    g: GraphId,
    sp: &SplineSpace,
    vn: NodeId,
    ie: Option<EdgeId>,
    oe: Option<EdgeId>,
) -> Boxf {
    let info = &gv[vn];
    let half_sep = f64::from(gv[g].nodesep) / 2.0;
    let sep = |n: NodeId| {
        if gv[n].node_type == NORMAL {
            half_sep
        } else {
            sp.splinesep
        }
    };
    let has_label = info.node_type == VIRTUAL && info.label.is_some();
    let mut rv = Boxf::default();

    // give this node all the available space up to its neighbors
    let mut b = info.coord.x - info.lw - FUDGE;
    if let Some(left) = neighbor(gv, g, vn, ie, oe, -1) {
        let nb = match cl_bound(gv, g, vn, left) {
            Some(left_cl) => gv[left_cl].bb.ur.x + sp.splinesep,
            None => gv[left].coord.x + gv[left].mval + sep(left),
        };
        if nb < b {
            b = nb;
        }
        rv.ll.x = b.round();
    } else {
        rv.ll.x = fmin(b.round(), sp.left_bound);
    }

    // we have to leave room for our own label!
    b = if has_label {
        info.coord.x + 10.0
    } else {
        info.coord.x + info.rw + FUDGE
    };
    if let Some(right) = neighbor(gv, g, vn, ie, oe, 1) {
        let nb = match cl_bound(gv, g, vn, right) {
            Some(right_cl) => gv[right_cl].bb.ll.x - sp.splinesep,
            None => gv[right].coord.x - gv[right].lw - sep(right),
        };
        if nb > b {
            b = nb;
        }
        rv.ur.x = b.round();
    } else {
        rv.ur.x = fmax(b.round(), sp.right_bound);
    }

    if has_label {
        rv.ur.x -= info.rw;
        if rv.ur.x < rv.ll.x {
            rv.ur.x = info.coord.x;
        }
    }
    rv.ll.y = info.coord.y - rank_ht1(gv, g, vn);
    rv.ur.y = info.coord.y + rank_ht2(gv, g, vn);
    rv
}

fn neighbor(
    gv: &Gv,
    g: GraphId,
    vn: NodeId,
    ie: Option<EdgeId>,
    oe: Option<EdgeId>,
    dir: i32,
) -> Option<NodeId> {
    let r = gv[vn].rank;
    let count = gv[g].rank.get(r)?.n;
    let mut i = gv[vn].order + dir;
    while i >= 0 && i < count {
        let n = gv.rank_v(g, r, i)?;
        let has_label = gv[n].node_type == VIRTUAL && gv[n].label.is_some();
        if has_label || gv[n].node_type == NORMAL || !pathscross(gv, n, vn, ie, oe) {
            return Some(n);
        }
        i += dir;
    }
    None
}

/// Whether the paths through two nodes change sides within the next two ranks in one direction.
fn crosses_ahead(
    gv: &Gv,
    order: bool,
    (mut e0, mut e1): (EdgeId, EdgeId),
    end: fn(&Gv, EdgeId) -> NodeId,
    edges: fn(&NodeInfo) -> &Elist,
) -> bool {
    for _ in 0..2 {
        let (na, nb) = (end(gv, e0), end(gv, e1));
        if na == nb {
            break;
        }
        if order != (gv[na].order > gv[nb].order) {
            return true;
        }
        let only_edge = |n: NodeId| match edges(&gv[n]).as_slice() {
            &[only] if gv[n].node_type != NORMAL => Some(only),
            _ => None,
        };
        let (Some(next0), Some(next1)) = (only_edge(na), only_edge(nb)) else {
            break;
        };
        (e0, e1) = (next0, next1);
    }
    false
}

fn pathscross(gv: &Gv, n0: NodeId, n1: NodeId, ie1: Option<EdgeId>, oe1: Option<EdgeId>) -> bool {
    let order = gv[n0].order > gv[n1].order;
    if gv[n0].out.len() != 1 && gv[n1].out.len() != 1 {
        return false;
    }
    if let (&[e0], Some(e1)) = (gv[n0].out.as_slice(), oe1)
        && crosses_ahead(gv, order, (e0, e1), Gv::aghead, |info| &info.out)
    {
        return true;
    }
    if let (&[e0], Some(e1)) = (gv[n0].in_.as_slice(), ie1) {
        return crosses_ahead(gv, order, (e0, e1), Gv::agtail, |info| &info.in_);
    }
    false
}
