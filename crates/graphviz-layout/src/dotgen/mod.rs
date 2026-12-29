/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, lib/dotgen; this file is dotinit.c.
//!
//! [`dot_layout`] lays out a graph after [`init::graph_init`].
pub mod acyclic;
pub mod aspect;
pub mod class1;
pub mod class2;
pub mod cluster;
pub mod compound;
pub mod conc;
pub mod decomp;
pub mod dotsplines;
pub mod fastgr;
pub mod flat;
mod flatsplines;
pub mod init;
pub mod mincross;
pub mod position;
pub mod rank;
pub mod sameport;

#[cfg(test)]
mod tests;

use crate::graph::{AttrKind, Gv, GvError, GvResult};
use crate::model::{
    AgStr, CL_CROSS, CL_OFFSET, EDGETYPE_SPLINE, EdgeId, GraphId, Layout, NEW_RANK, NodeId,
    RatioKind, inch2ps, ps2inch,
};
use crate::pack::{PackMode, cccomps, get_pack, get_pack_mode_info, pack_subgraphs};
use crate::postproc::dotneato_postprocess;
use crate::shapes::{common_init_edge, common_init_node, gv_nodesize, set_edge_type};

/// Subgraphs nested deeper than this are refused, because the functions for clusters call themselves for subclusters.
const MAX_DEPTH: usize = 200;

fn dot_init_subg(gv: &mut Gv, droot: GraphId) {
    let root = gv.agroot(droot);
    gv[root].dotroot = Some(droot);
}

fn check_depth(gv: &Gv, g: GraphId) -> GvResult<()> {
    let mut todo = vec![(g, 0)];
    while let Some((g, depth)) = todo.pop() {
        if depth > MAX_DEPTH {
            return Err(GvError::Limit(format!(
                "subgraphs nested deeper than {MAX_DEPTH}"
            )));
        }
        todo.extend(gv.agsubgs(g).iter().map(|&subg| (subg, depth + 1)));
    }
    Ok(())
}

fn dot_init_node(gv: &mut Gv, n: NodeId) -> GvResult<()> {
    common_init_node(gv, n)?;
    let flip = gv[gv.node_root(n)].flip();
    gv_nodesize(gv, n, flip);
    let info = &mut gv[n];
    info.uf_size = 1;
    // alloc_elist; the lists are in use when a node is in several components
    for list in [
        &mut info.in_,
        &mut info.out,
        &mut info.flat_in,
        &mut info.flat_out,
        &mut info.other,
    ] {
        list.clear();
    }
    Ok(())
}

fn dot_init_edge(gv: &mut Gv, e: EdgeId) -> GvResult<()> {
    common_init_edge(gv, e)?;

    let mut weight = gv.late_int(e, gv.syms.e_weight, 1, 0);
    let mut xpenalty = 1;
    let group = |n| gv.late_nnstring(n, gv.syms.n_group);
    let tailgroup = group(gv.agtail(e));
    if tailgroup.is_some() && tailgroup == group(gv.aghead(e)) {
        xpenalty = CL_CROSS as i16;
        weight = weight.wrapping_mul(100);
    }
    if class1::nonconstraint_edge(gv, e) {
        xpenalty = 0;
        weight = 0;
    }
    let showboxes = gv
        .late_int(e, gv.syms.e_showboxes, 0, 0)
        .min(i32::from(u8::MAX)) as u8;
    let minlen = gv.late_int(e, gv.syms.e_minlen, 1, 0);
    let info = &mut gv[e];
    info.count = 1;
    info.weight = weight;
    info.xpenalty = xpenalty;
    info.showboxes = showboxes;
    info.minlen = minlen;
    Ok(())
}

pub fn dot_init_node_edge(gv: &mut Gv, g: GraphId) -> GvResult<()> {
    let nodes = gv.agnodes(g);
    for &n in &nodes {
        gv.poll()?;
        dot_init_node(gv, n)?;
    }
    for n in nodes {
        gv.poll()?;
        for e in gv.agoutedges(g, n) {
            gv.poll()?;
            dot_init_edge(gv, e)?;
        }
    }
    Ok(())
}

fn remove_from_rank(gv: &mut Gv, g: GraphId, n: NodeId) {
    let rk = gv[n].rank;
    let count = gv[g].rank[rk].n;
    let Some(at) = (0..count).find(|&j| gv.rank_v(g, rk, j) == Some(n)) else {
        return;
    };
    for j in at + 1..count {
        let v = gv.rank_v(g, rk, j);
        gv.set_rank_v(g, rk, j - 1, v);
    }
    gv[g].rank[rk].n -= 1;
}

/// This removes all of the fill nodes added in mincross. It appears to be sufficient to remove them only from the rank array
/// and fast node list of the root graph.
pub fn remove_fill(gv: &mut Gv, g: GraphId) {
    let Some(sg) = gv.agfindsubg(g, "_new_rank") else {
        return;
    };
    for n in gv.agnodes(sg) {
        fastgr::delete_fast_node(gv, g, n);
        remove_from_rank(gv, g, n);
        gv.agdelnode(g, n);
    }
    gv.agclose(sg);
}

fn attach_phase_attrs(gv: &mut Gv, g: GraphId, maxphase: i32) {
    let empty = AgStr::text("");
    let rk = gv.agattr(g, AttrKind::Node, "rank", &empty);
    let order = gv.agattr(g, AttrKind::Node, "order", &empty);
    for n in gv.agnodes(g) {
        let (rank, place) = (gv[n].rank, gv[n].order);
        gv.agxset(n, rk, &AgStr::text(&rank.to_string()));
        if maxphase >= 2 {
            gv.agxset(n, order, &AgStr::text(&place.to_string()));
        }
    }
}

/// Which part of the layout to do.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    Init,
    Rank,
    Mincross,
    Position,
    Splines,
}

/// Sees the graph, or the component of it, after each phase.
pub type Observer<'a> = dyn FnMut(&Gv, GraphId, Phase) + 'a;

/// `dotLayout`. `g` is the root graph after [`init::graph_init`], or a component of it after `init_subg`.
fn layout_graph(gv: &mut Gv, g: GraphId, after: &mut Observer) -> GvResult<()> {
    let maxphase = gv.late_int(g, gv.agfindattr(g, AttrKind::Graph, "phase"), -1, 1);

    set_edge_type(gv, g, EDGETYPE_SPLINE);
    aspect::set_aspect_attr(gv, g);
    dot_init_subg(gv, g);
    dot_init_node_edge(gv, g)?;
    after(gv, g, Phase::Init);

    rank::dot_rank(gv, g)?;
    after(gv, g, Phase::Rank);
    if maxphase == 1 {
        attach_phase_attrs(gv, g, 1);
        return Ok(());
    }
    mincross::dot_mincross(gv, g)?;
    after(gv, g, Phase::Mincross);
    if maxphase == 2 {
        attach_phase_attrs(gv, g, 2);
        return Ok(());
    }
    position::dot_position(gv, g)?;
    after(gv, g, Phase::Position);
    if maxphase == 3 {
        attach_phase_attrs(gv, g, 2); // positions will be attached on output
        return Ok(());
    }
    if gv[g].flags & NEW_RANK != 0 {
        remove_fill(gv, g);
    }
    sameport::dot_sameports(gv, g)?;
    dotsplines::dot_splines(gv, g)?;
    if gv.bool_attr(g, "compound") {
        compound::dot_compound_edges(gv, g)?;
    }
    after(gv, g, Phase::Splines);
    Ok(())
}

/// `dot_layout`: positions and splines for the root graph `g` after [`init::graph_init`].
pub fn dot_layout(gv: &mut Gv, g: GraphId, after: &mut Observer) -> GvResult<()> {
    check_depth(gv, g)?;
    if gv.agnnodes(g) > 0 {
        do_dot(gv, g, after)?;
    }
    dotneato_postprocess(gv, g)
}

/// `doDot`: lays out the components one by one when the graph asks for packing. Assume g has nodes.
fn do_dot(gv: &mut Gv, g: GraphId, after: &mut Observer) -> GvResult<()> {
    let pack = get_pack(gv, g, CL_OFFSET);
    let mut pinfo = get_pack_mode_info(gv, g);
    if pinfo.mode == PackMode::Undef {
        // No pack information; use old dot with components handled during layout
        let Some(margin) = pack else {
            return layout_graph(gv, g, after);
        };
        pinfo.margin = margin;
        pinfo.mode = PackMode::Graph;
    } else {
        pinfo.margin = pack.unwrap_or(CL_OFFSET);
    }

    // components using clusters
    let components = cccomps(gv, g)?;
    let ccs = &components.ccs;
    let is_free = gv[g]
        .drawing
        .as_ref()
        .is_none_or(|drawing| drawing.ratio_kind == RatioKind::None);
    if ccs.len() > 1 && is_free {
        pinfo.do_splines = true;
        for &sg in ccs {
            init_subg(gv, sg, g);
            layout_graph(gv, sg, after)?;
        }
        attach_pos(gv, g);
        pack_subgraphs(gv, ccs, g, &pinfo)?;
        reset_coord(gv, g);
        copy_cluster_info(gv, ccs, g, &|cl| components.map_clust(cl));
    } else {
        /* Not sure what semantics should be for non-trivial ratio
         * attribute with multiple components.
         * One possibility is to layout nodes, pack, then apply the ratio
         * adjustment. We would then have to re-adjust all positions.
         */
        layout_graph(gv, g, after)?;
    }
    for &sg in ccs {
        gv.agclose(sg);
    }
    Ok(())
}

/// `initSubg`: prepares a component of `g` for [`layout_graph`].
fn init_subg(gv: &mut Gv, sg: GraphId, g: GraphId) {
    let from = &gv[g];
    let (quantum, dpi) = from
        .drawing
        .as_ref()
        .map_or((0.0, 0.0), |drawing| (drawing.quantum, drawing.dpi));
    let (charset, rankdir2, nodesep, ranksep) =
        (from.charset, from.rankdir2, from.nodesep, from.ranksep);
    let info = &mut gv[sg];
    info.drawing = Some(Box::new(Layout {
        quantum,
        dpi,
        ..Layout::default()
    }));
    info.charset = charset;
    info.rankdir2 = rankdir2;
    info.nodesep = nodesep;
    info.ranksep = ranksep;
}

/// the packing library assumes all units are in inches stored in ND_pos, so we have to copy the position info there.
fn attach_pos(gv: &mut Gv, g: GraphId) {
    for np in gv.agnodes(g) {
        let coord = gv[np].coord;
        gv[np].pos = Some([ps2inch(coord.x), ps2inch(coord.y)]);
    }
}

/// Store new position info from pack library call, stored in ND_pos in inches, back to ND_coord in points.
fn reset_coord(gv: &mut Gv, g: GraphId) {
    for np in gv.agnodes(g) {
        if let Some([x, y]) = gv[np].pos.take() {
            gv[np].coord.x = inch2ps(x);
            gv[np].coord.y = inch2ps(y);
        }
    }
}

fn copy_cluster(gv: &mut Gv, scl: GraphId, cl: GraphId, map_clust: &dyn Fn(GraphId) -> GraphId) {
    let clusters = gv[scl].clust.clone();
    let from = &mut gv[scl];
    let (bb, label_pos, border) = (from.bb, from.label_pos, from.border);
    // transfer cluster label to original cluster
    let label = from.label.take();
    let info = &mut gv[cl];
    info.bb = bb;
    info.label_pos = label_pos;
    info.border = border;
    info.label = label;
    info.clust = clusters.iter().map(|&sub| map_clust(sub)).collect();
    for sub in clusters {
        copy_cluster(gv, sub, map_clust(sub), map_clust);
    }
}

/// Copy cluster tree and info from components to main graph. `map_clust` is `mapClust` of the packing library. Note that the
/// original clusters have no Agraphinfo_t at this time.
fn copy_cluster_info(
    gv: &mut Gv,
    ccs: &[GraphId],
    root: GraphId,
    map_clust: &dyn Fn(GraphId) -> GraphId,
) {
    let clusters: Vec<GraphId> = ccs.iter().flat_map(|&sg| gv[sg].clust.clone()).collect();
    gv[root].clust = clusters.iter().map(|&sub| map_clust(sub)).collect();
    for sub in clusters {
        copy_cluster(gv, sub, map_clust(sub), map_clust);
    }
}
