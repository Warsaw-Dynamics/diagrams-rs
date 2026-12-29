/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, dotgen/position.c. `self_right_space` is from common/splines.c.
//!
//! position(g): set ND_coord(n) (x and y) for all nodes n of g, using GD_rank(g). (the graph may be modified by merging
//! certain edges with a common endpoint.) the coordinates are computed by constructing and ranking an auxiliary graph. then
//! leaf nodes are inserted in the fast graph. cluster boundary nodes are created and correctly separated.

use std::collections::HashSet;
use std::ops::Sub;

use super::cluster::mark_lowclusters;
use super::conc::dot_concentrate;
use super::fastgr::{fast_edge, find_fast_edge, virtual_node};
use super::flat::flat_edges;
use super::rank::iteration_limit;
use crate::graph::{Gv, GvError, GvResult};
use crate::model::{
    BOTTOM, BOTTOM_IX, Boxf, CL_OFFSET, EDGE_LABEL, EdgeId, GraphId, LEFT, LEFT_IX, NORMAL, NodeId,
    Pointf, RIGHT_IX, RatioKind, SELF_EDGE_SIZE, SLACKNODE, TOP, TOP_IX, VIRTUAL, c_int, c_max,
    c_min, fmax, fmin, round_int,
};
use crate::ns::{self, Balance, RankOutcome, fast_nodes};

/// `GD_rank(g)[r].v[0]`
fn first_node(gv: &Gv, g: GraphId, r: i32) -> GvResult<NodeId> {
    gv.rank_v(g, r, 0).ok_or_else(|| {
        GvError::Failed(format!(
            "rank {r} of {} has no node",
            gv.agnameof_graph(g).as_str()
        ))
    })
}

fn margin_of(gv: &Gv, g: GraphId) -> i32 {
    gv.late_int(g, gv.syms.g_margin, CL_OFFSET, 0)
}

/// Whether an edge in `list` has an end below rank `r`.
fn reaches_below(gv: &Gv, list: &[EdgeId], r: i32) -> bool {
    list.iter()
        .any(|&e| gv[gv.aghead(e)].rank > r || gv[gv.agtail(e)].rank > r)
}

/// When source and/or sink nodes are defined, it is possible that after the auxiliary edges are added, the graph may still
/// have 2 or 3 components. To fix this, we put trivial constraints connecting the first items of each rank.
fn connect_graph(gv: &mut Gv, g: GraphId) -> GvResult<()> {
    for r in gv[g].minrank..=gv[g].maxrank {
        let nodes = super::mincross::rank_nodes(gv, g, r);
        let found = nodes.iter().any(|&tp| {
            reaches_below(gv, &gv[tp].save_out, r) || reaches_below(gv, &gv[tp].save_in, r)
        });
        let Some(&tp) = nodes.first().filter(|_| !found) else {
            continue;
        };
        let other = if r < gv[g].maxrank { r + 1 } else { r - 1 };
        let hp = first_node(gv, g, other)?;
        let sn = virtual_node(gv, g)?;
        gv[sn].node_type = SLACKNODE;
        make_aux_edge(gv, sn, tp, 0.0, 0)?;
        make_aux_edge(gv, sn, hp, 0.0, 0)?;
        gv[sn].rank = gv[tp].rank.min(gv[hp].rank);
    }
    Ok(())
}

pub fn dot_position(gv: &mut Gv, g: GraphId) -> GvResult<()> {
    if gv[g].nlist.is_none() {
        return Ok(()); // ignore empty graph
    }
    mark_lowclusters(gv, g)?; // we could remove from splines.c now
    set_ycoords(gv, g)?;
    if gv.concentrate {
        dot_concentrate(gv, g)?;
    }
    expand_leaves(gv, g);
    if flat_edges(gv, g)? {
        set_ycoords(gv, g)?;
    }
    create_aux_edges(gv, g)?;
    let maxiter = iteration_limit(gv, g, "nslimit");
    if ns::rank(gv, g, Balance::LeftRight, maxiter)? != RankOutcome::Done {
        connect_graph(gv, g)?;
        if ns::rank(gv, g, Balance::LeftRight, maxiter)? != RankOutcome::Done {
            return Err(GvError::Failed(
                "no x coordinates satisfy the constraints".into(),
            ));
        }
    }
    set_xcoords(gv, g);
    set_aspect(gv, g)?;
    // must come after set_aspect since we now use GD_ln and GD_rn for bbox width.
    remove_aux_edges(gv, g);
    Ok(())
}

/// `canreach`: whether there is a path of fast edges.
fn canreach(gv: &Gv, u: NodeId, v: NodeId) -> bool {
    let mut seen = HashSet::from([u]);
    let mut todo = vec![u];
    while let Some(n) = todo.pop() {
        if n == v {
            return true;
        }
        for &e in &gv[n].out {
            let head = gv.aghead(e);
            if seen.insert(head) {
                todo.push(head);
            }
        }
    }
    false
}

pub fn make_aux_edge(gv: &mut Gv, u: NodeId, v: NodeId, mut len: f64, wt: i32) -> GvResult<EdgeId> {
    let e = gv.new_loose_edge(u, v, 0)?;
    if len > f64::from(i32::MAX) {
        gv.warn(format!(
            "Edge length {len:.6} larger than maximum {} allowed.\nCheck for overwide node(s).",
            i32::MAX
        ));
        len = f64::from(i32::MAX);
    }
    gv[e].minlen = round_int(len);
    gv[e].weight = wt;
    fast_edge(gv, e);
    Ok(e)
}

fn allocate_aux_edges(gv: &mut Gv, g: GraphId) {
    for n in fast_nodes(gv, g).collect::<Vec<_>>() {
        let info = &mut gv[n];
        info.save_in = std::mem::take(&mut info.in_);
        info.save_out = std::mem::take(&mut info.out);
    }
}

/// `selfRightSpace`: the space on the right of a node that a loop takes.
fn self_right_space(gv: &Gv, e: EdgeId) -> f64 {
    let (tail, head) = (&gv[e].tail_port, &gv[e].head_port);
    let is_right = (!tail.defined && !head.defined)
        || (tail.side & LEFT == 0
            && head.side & LEFT == 0
            && (tail.side != head.side || tail.side & (TOP | BOTTOM) == 0));
    if !is_right {
        return 0.0;
    }
    let label_width = gv[e].label.map_or(0.0, |label| {
        let dimen = gv[label].dimen;
        if gv[gv.edge_root(e)].flip() {
            dimen.y
        } else {
            dimen.x
        }
    });
    f64::from(SELF_EDGE_SIZE) + label_width
}

/// compute self size
///
/// FIX: dot assumes all self-edges go to the right. This is no longer true, though makeSelfEdge still attempts to put as many
/// as reasonable on the right. The dot code should be modified to allow a box reflecting the placement of all self-edges, and
/// use that to reposition the nodes. Note that this would not only affect left and right positioning but may also affect
/// interrank spacing.
fn self_width(gv: &Gv, u: NodeId) -> f64 {
    let loops = gv[u]
        .other
        .iter()
        .filter(|&&e| gv.agtail(e) == gv.aghead(e));
    loops.fold(0.0, |sw, &e| sw + self_right_space(gv, e))
}

/// constraints from labels of flat edges on previous rank
fn constrain_flat_label(gv: &mut Gv, g: GraphId, u: NodeId, e: EdgeId) -> GvResult<()> {
    let [mut e0, mut e1, ..] = gv[u].save_out[..] else {
        return Ok(());
    };
    if gv[gv.aghead(e0)].order > gv[gv.aghead(e1)].order {
        std::mem::swap(&mut e0, &mut e1);
    }
    let m0 = f64::from(gv[e].minlen.wrapping_mul(gv[g].nodesep) / 2);
    let weight = gv[e].weight;
    let (left, right) = (gv.aghead(e0), gv.aghead(e1));
    let m1 = m0 + gv[left].rw + gv[u].lw;
    // these guards are needed because the flat edges work very poorly with cluster layout
    if !canreach(gv, u, left) {
        make_aux_edge(gv, left, u, m1, weight)?;
    }
    let m1 = m0 + gv[u].rw + gv[right].lw;
    if !canreach(gv, right, u) {
        make_aux_edge(gv, u, right, m1, weight)?;
    }
    Ok(())
}

/// position flat edge endpoints
fn constrain_flat_edge(gv: &mut Gv, g: GraphId, e: EdgeId) -> GvResult<()> {
    let (tail, head) = (gv.agtail(e), gv.aghead(e));
    let (t0, h0) = if gv[tail].order < gv[head].order {
        (tail, head)
    } else {
        (head, tail)
    };
    let nodesep = gv[g].nodesep;
    let width = gv[t0].rw + gv[h0].lw;
    let m0 = c_int(f64::from(gv[e].minlen.wrapping_mul(nodesep)) + width);

    if let Some(e0) = find_fast_edge(gv, t0, h0) {
        // flat edge between adjacent neighbors. ED_dist contains the largest label width.
        let with_label = width + f64::from(nodesep) + f64::from(round_int(gv[e].dist));
        let m0 = c_int(c_max(f64::from(m0), with_label));
        gv[e0].minlen = gv[e0].minlen.max(m0);
        gv[e0].weight = gv[e0].weight.max(gv[e].weight);
    } else if gv[e].label.is_none() {
        // unlabeled flat edge between non-neighbors. ED_minlen(e) is max of ED_minlen of all equivalent edges.
        make_aux_edge(gv, t0, h0, f64::from(m0), gv[e].weight)?;
    }
    // labeled flat edges between non-neighbors have already been constrained by the label above.
    Ok(())
}

fn make_lr_constraints(gv: &mut Gv, g: GraphId) -> GvResult<()> {
    let nodesep = gv[g].nodesep;
    // Use smaller separation on odd ranks if g has edge labels
    let has_labels = gv[gv.agroot(g)].has_labels & EDGE_LABEL != 0;
    let sep = [nodesep, if has_labels { 5 } else { nodesep }];
    // make edges to constrain left-to-right ordering
    for i in gv[g].minrank..=gv[g].maxrank {
        gv.poll()?;
        let first = first_node(gv, g, i)?;
        gv[first].rank = 0;
        let mut last = 0.0;
        let nodesep = f64::from(sep[(i & 1) as usize]);
        for j in 0..gv[g].rank[i].n {
            let Some(u) = gv.rank_v(g, i, j) else { break };
            gv[u].mval = gv[u].rw; // keep it somewhere safe
            if !gv[u].other.is_empty() {
                gv[u].rw += self_width(gv, u); // increment to include self edges
            }
            if let Some(v) = gv.rank_v(g, i, j + 1) {
                let width = gv[u].rw + gv[v].lw + nodesep;
                make_aux_edge(gv, u, v, width, 0)?;
                gv[v].rank = c_int(last + width);
                last = f64::from(gv[v].rank);
            }
            if let Some(e) = gv[u].alg {
                constrain_flat_label(gv, g, u, e)?;
            }
            for e in gv[u].flat_out.clone() {
                constrain_flat_edge(gv, g, e)?;
            }
        }
    }
    Ok(())
}

/// make virtual edge pairs corresponding to input edges
fn make_edge_pairs(gv: &mut Gv, g: GraphId) -> GvResult<()> {
    for n in fast_nodes(gv, g).collect::<Vec<_>>() {
        for e in gv[n].save_out.clone() {
            let sn = virtual_node(gv, g)?;
            gv[sn].node_type = SLACKNODE;
            let offset = c_int(gv[e].head_port.p.x - gv[e].tail_port.p.x);
            let (m0, m1) = if offset > 0 {
                (offset, 0)
            } else {
                (0, offset.wrapping_neg())
            };
            let (tail, head, weight) = (gv.agtail(e), gv.aghead(e), gv[e].weight);
            make_aux_edge(gv, sn, tail, f64::from(m0.wrapping_add(1)), weight)?;
            make_aux_edge(gv, sn, head, f64::from(m1.wrapping_add(1)), weight)?;
            let tail_rank = gv[tail].rank.wrapping_sub(m0).wrapping_sub(1);
            let head_rank = gv[head].rank.wrapping_sub(m1).wrapping_sub(1);
            gv[sn].rank = tail_rank.min(head_rank);
        }
    }
    Ok(())
}

/// `GD_ln(g)` and `GD_rn(g)`, made when missing.
fn boundary(gv: &mut Gv, g: GraphId) -> GvResult<(NodeId, NodeId)> {
    make_lrvn(gv, g)?;
    match (gv[g].ln, gv[g].rn) {
        (Some(ln), Some(rn)) => Ok((ln, rn)),
        _ => Err(GvError::Failed(
            "cluster without left and right boundary".into(),
        )),
    }
}

fn contain_clustnodes(gv: &mut Gv, g: GraphId) -> GvResult<()> {
    gv.poll()?;
    if g != gv.dot_root(g) {
        contain_nodes(gv, g)?;
        let (ln, rn) = boundary(gv, g)?;
        if let Some(e) = find_fast_edge(gv, ln, rn) {
            // maybe from lrvn()?
            gv[e].weight = gv[e].weight.wrapping_add(128);
        } else {
            make_aux_edge(gv, ln, rn, 1.0, 128)?; // clust compaction edge
        }
    }
    for clust in gv[g].clust.clone() {
        contain_clustnodes(gv, clust)?;
    }
    Ok(())
}

fn vnode_not_related_to(gv: &Gv, g: GraphId, v: NodeId) -> bool {
    if gv[v].node_type != VIRTUAL {
        return false;
    }
    let Some(&first) = gv[v].save_out.first() else {
        return false;
    };
    let mut e = first;
    while let Some(orig) = gv[e].to_orig {
        e = orig;
    }
    !gv.agcontains(g, gv.agtail(e)) && !gv.agcontains(g, gv.aghead(e))
}

/// Guarantee nodes outside the cluster g are placed outside of it. This is done by adding constraints to make sure such nodes
/// have a gap of margin from the left or right bounding box node ln or rn.
///
/// We could probably reduce some of these constraints by checking if the node is in a cluster, since elsewhere we make
/// constrain a separate between clusters. Also, we should be able to skip the first loop if g is the root graph.
fn keepout_othernodes(gv: &mut Gv, g: GraphId) -> GvResult<()> {
    let margin = f64::from(margin_of(gv, g));
    let root = gv.dot_root(g);
    for r in gv[g].minrank..=gv[g].maxrank {
        gv.poll()?;
        let n = gv[g].rank[r].n;
        let Some(v) = gv.rank_v(g, r, 0).filter(|_| n != 0) else {
            continue;
        };
        let order = gv[v].order;
        // can't use "is_a_vnode_of" because elists are swapped
        let is_outside =
            |gv: &Gv, u: NodeId| gv[u].node_type == NORMAL || vnode_not_related_to(gv, g, u);
        let left = (0..order)
            .rev()
            .filter_map(|i| gv.rank_v(root, r, i))
            .find(|&u| is_outside(gv, u));
        let after = order + n..gv[root].rank[r].n;
        let right = after
            .filter_map(|i| gv.rank_v(root, r, i))
            .find(|&u| is_outside(gv, u));
        if let Some(u) = left {
            let (ln, _) = boundary(gv, g)?;
            make_aux_edge(gv, u, ln, margin + gv[u].rw, 0)?;
        }
        if let Some(u) = right {
            let (_, rn) = boundary(gv, g)?;
            make_aux_edge(gv, rn, u, margin + gv[u].lw, 0)?;
        }
    }

    for clust in gv[g].clust.clone() {
        keepout_othernodes(gv, clust)?;
    }
    Ok(())
}

/// Make sure boxes of subclusters of g are offset from the box of g. This is done by a constraint between the left and right
/// bounding box nodes ln and rn of g and a subcluster. The gap needs to include any left or right labels.
fn contain_subclust(gv: &mut Gv, g: GraphId) -> GvResult<()> {
    let margin = f64::from(margin_of(gv, g));
    let (ln, rn) = boundary(gv, g)?;
    for subg in gv[g].clust.clone() {
        let (sub_ln, sub_rn) = boundary(gv, subg)?;
        make_aux_edge(gv, ln, sub_ln, margin + gv[g].border[LEFT_IX].x, 0)?;
        make_aux_edge(gv, sub_rn, rn, margin + gv[g].border[RIGHT_IX].x, 0)?;
        contain_subclust(gv, subg)?;
    }
    Ok(())
}

/// Guarantee space between subcluster of g. This is done by adding a constraint between the right bbox node rn of the left
/// cluster and the left bbox node ln of the right cluster. This is only done if the two clusters overlap in some rank.
fn separate_subclust(gv: &mut Gv, g: GraphId) -> GvResult<()> {
    let margin = f64::from(margin_of(gv, g));
    let clusters = gv[g].clust.clone();
    for &clust in &clusters {
        make_lrvn(gv, clust)?;
    }
    for (i, &clust) in clusters.iter().enumerate() {
        gv.poll()?;
        for &other in &clusters[i + 1..] {
            let (low, high) = if gv[clust].minrank > gv[other].minrank {
                (other, clust)
            } else {
                (clust, other)
            };
            let r = gv[high].minrank;
            if gv[low].maxrank < r {
                continue;
            }
            let low_order = gv[first_node(gv, low, r)?].order;
            let high_order = gv[first_node(gv, high, r)?].order;
            let (left, right) = if low_order < high_order {
                (low, high)
            } else {
                (high, low)
            };
            let (_, rn) = boundary(gv, left)?;
            let (ln, _) = boundary(gv, right)?;
            make_aux_edge(gv, rn, ln, margin, 0)?;
        }
        separate_subclust(gv, clust)?;
    }
    Ok(())
}

/// create constraints for: node containment in clusters, cluster containment in clusters, separation of sibling clusters.
fn pos_clusters(gv: &mut Gv, g: GraphId) -> GvResult<()> {
    if gv[g].n_cluster() == 0 {
        return Ok(());
    }
    contain_clustnodes(gv, g)?;
    keepout_othernodes(gv, g)?;
    contain_subclust(gv, g)?;
    separate_subclust(gv, g)
}

fn compress_graph(gv: &mut Gv, g: GraphId) -> GvResult<()> {
    let Some(drawing) = gv[g]
        .drawing
        .as_ref()
        .filter(|drawing| drawing.ratio_kind == RatioKind::Compress)
    else {
        return Ok(());
    };
    let p = drawing.size;
    if p.x * p.y <= 1.0 {
        return Ok(());
    }
    contain_nodes(gv, g)?;
    let x = if gv[g].flip() { p.y } else { p.x };

    // Guard against huge size attribute since max. edge length is USHRT_MAX. A warning might be called for. Also, one could
    // check that the graph already fits GD_drawing(g)->size and return immediately.
    let x = c_min(x, f64::from(u16::MAX));
    let (ln, rn) = boundary(gv, g)?;
    make_aux_edge(gv, ln, rn, x, 1000)?;
    Ok(())
}

fn create_aux_edges(gv: &mut Gv, g: GraphId) -> GvResult<()> {
    allocate_aux_edges(gv, g);
    make_lr_constraints(gv, g)?;
    make_edge_pairs(gv, g)?;
    pos_clusters(gv, g)?;
    compress_graph(gv, g)
}

fn remove_aux_edges(gv: &mut Gv, g: GraphId) {
    let nodes: Vec<NodeId> = fast_nodes(gv, g).collect();
    for &n in &nodes {
        let info = &mut gv[n];
        info.out = std::mem::take(&mut info.save_out);
        info.in_ = std::mem::take(&mut info.save_in);
    }
    let mut nprev: Option<NodeId> = None;
    for n in nodes {
        if gv[n].node_type != SLACKNODE {
            nprev = Some(n);
            continue;
        }
        let nnext = gv[n].next;
        match nprev {
            Some(nprev) => gv[nprev].next = nnext,
            None => gv[g].nlist = nnext,
        }
        if let Some(nnext) = nnext {
            gv[nnext].prev = nprev;
        }
    }
}

/// Set x coords of nodes.
fn set_xcoords(gv: &mut Gv, g: GraphId) {
    for i in gv[g].minrank..=gv[g].maxrank {
        for v in super::mincross::rank_nodes(gv, g, i) {
            gv[v].coord.x = f64::from(gv[v].rank);
            gv[v].rank = i;
        }
    }
}

/// Moves the first node of rank `r` up.
fn raise_rank(gv: &mut Gv, root: GraphId, r: i32, delta: f64) {
    if let Some(v) = gv.rank_v(root, r, 0).filter(|_| gv[root].rank[r].n > 0) {
        gv[v].coord.y += delta;
    }
}

/// Expand cluster height by delta, adding half to top and half to bottom. If the bottom expansion exceeds the ht1 of the
/// rank, shift the ranks in the cluster up. If the top expansion, including any shift from the bottom expansion, exceeds to
/// ht2 of the rank, shift the ranks above the cluster up.
///
/// FIX: There can be excess space between ranks. Not sure where this is coming from but it could be cleaned up.
fn adjust_simple(gv: &mut Gv, g: GraphId, delta: f64, margin_total: i32) {
    let root = gv.dot_root(g);
    let (minr, maxr) = (gv[g].minrank, gv[g].maxrank);
    let margin_total = f64::from(margin_total);

    let bottom = (delta + 1.0) / 2.0;
    let delbottom = gv[g].ht1 + bottom - (gv[root].rank[maxr].ht1 - margin_total);
    let top_space = gv[root].rank[minr].ht2 - margin_total;
    let deltop = if delbottom > 0.0 {
        for r in (minr..=maxr).rev() {
            raise_rank(gv, root, r, delbottom);
        }
        gv[g].ht2 + (delta - bottom) + delbottom - top_space
    } else {
        gv[g].ht2 + (delta - bottom) - top_space
    };
    if deltop > 0.0 {
        for r in (gv[root].minrank..minr).rev() {
            raise_rank(gv, root, r, deltop);
        }
    }
    gv[g].ht2 += delta - bottom;
    gv[g].ht1 += bottom;
}

/// Recursively adjust ranks to take into account wide cluster labels when rankdir=LR. We divide the extra space between the
/// top and bottom. Adjust the ht1 and ht2 values in the process.
fn adjust_ranks(gv: &mut Gv, g: GraphId, margin_total: i32) -> GvResult<()> {
    let root = gv.dot_root(g);
    let margin = if g == root { 0 } else { margin_of(gv, g) };
    let (minr, maxr) = (gv[g].minrank, gv[g].maxrank);
    let mut ht1 = gv[g].ht1;
    let mut ht2 = gv[g].ht2;

    for subg in gv[g].clust.clone() {
        adjust_ranks(gv, subg, margin.wrapping_add(margin_total))?;
        if gv[subg].maxrank == maxr {
            ht1 = fmax(ht1, gv[subg].ht1 + f64::from(margin));
        }
        if gv[subg].minrank == minr {
            ht2 = fmax(ht2, gv[subg].ht2 + f64::from(margin));
        }
    }

    gv[g].ht1 = ht1;
    gv[g].ht2 = ht2;
    if g == root {
        return Ok(());
    }

    if gv[g].label.is_some() {
        // label height
        let lht = c_max(gv[g].border[LEFT_IX].y, gv[g].border[RIGHT_IX].y);
        // height between top and bottom ranks
        let rht = gv[first_node(gv, root, minr)?].coord.y - gv[first_node(gv, root, maxr)?].coord.y;
        let delta = lht - (rht + ht1 + ht2);
        if delta > 0.0 {
            adjust_simple(gv, g, delta, margin_total);
        }
    }

    // update the global ranks
    let (ht1, ht2) = (gv[g].ht1, gv[g].ht2);
    let top = &mut gv[root].rank[minr];
    top.ht2 = fmax(top.ht2, ht2);
    let bottom = &mut gv[root].rank[maxr];
    bottom.ht1 = fmax(bottom.ht1, ht1);
    Ok(())
}

/// recursively compute cluster ht requirements. assumes GD_ht1(subg) and ht2 are computed from primitive nodes only. updates
/// ht1 and ht2 to reflect cluster nesting and labels. also maintains global rank ht1 and ht2. Return true if some cluster has
/// a label.
fn clust_ht(gv: &mut Gv, g: GraphId) -> bool {
    let root = gv.dot_root(g);
    let margin = f64::from(if g == root {
        CL_OFFSET
    } else {
        margin_of(gv, g)
    });
    let (minr, maxr) = (gv[g].minrank, gv[g].maxrank);
    let mut have_clust_label = false;
    let mut ht1 = gv[g].ht1;
    let mut ht2 = gv[g].ht2;

    // account for sub-clusters
    for subg in gv[g].clust.clone() {
        have_clust_label |= clust_ht(gv, subg);
        if gv[subg].maxrank == maxr {
            ht1 = c_max(ht1, gv[subg].ht1 + margin);
        }
        if gv[subg].minrank == minr {
            ht2 = c_max(ht2, gv[subg].ht2 + margin);
        }
    }

    // account for a possible cluster label in clusters. room for root graph label is handled in dotneato_postprocess
    if g != root && gv[g].label.is_some() {
        have_clust_label = true;
        if !gv[gv.agroot(g)].flip() {
            ht1 += gv[g].border[BOTTOM_IX].y;
            ht2 += gv[g].border[TOP_IX].y;
        }
    }
    gv[g].ht1 = ht1;
    gv[g].ht2 = ht2;

    // update the global ranks
    if g != root {
        // a cluster that has lost all its nodes has no ranks
        if let Some(top) = gv[root].rank.get_mut(minr) {
            top.ht2 = c_max(top.ht2, ht2);
        }
        if let Some(bottom) = gv[root].rank.get_mut(maxr) {
            bottom.ht1 = c_max(bottom.ht1, ht1);
        }
    }

    have_clust_label
}

/// Raises the heights of rank `r` and of the cluster around `n` to what `n` needs.
fn update_heights(gv: &mut Gv, g: GraphId, r: i32, n: NodeId) {
    // assumes symmetry, ht1 = ht2
    let mut ht2 = gv[n].ht / 2.0;

    // have to look for high self-edge labels, too
    for &e in &gv[n].other {
        if let Some(label) = gv[e].label.filter(|_| gv.agtail(e) == gv.aghead(e)) {
            ht2 = fmax(ht2, gv[label].dimen.y / 2.0);
        }
    }

    // update global rank ht
    let rank = &mut gv[g].rank[r];
    if rank.pht2 < ht2 {
        rank.pht2 = ht2;
        rank.ht2 = ht2;
    }
    if rank.pht1 < ht2 {
        rank.pht1 = ht2;
        rank.ht1 = ht2;
    }

    // update nearest enclosing cluster rank ht
    let Some(clust) = gv[n].clust else { return };
    let yoff = f64::from(if clust == g { 0 } else { margin_of(gv, clust) });
    if gv[n].rank == gv[clust].minrank {
        gv[clust].ht2 = fmax(gv[clust].ht2, ht2 + yoff);
    }
    if gv[n].rank == gv[clust].maxrank {
        gv[clust].ht1 = fmax(gv[clust].ht1, ht2 + yoff);
    }
}

/// set y coordinates of nodes, a rank at a time
fn set_ycoords(gv: &mut Gv, g: GraphId) -> GvResult<()> {
    let (minrank, maxrank) = (gv[g].minrank, gv[g].maxrank);
    // scan ranks for tallest nodes.
    for r in minrank..=maxrank {
        for n in super::mincross::rank_nodes(gv, g, r) {
            update_heights(gv, g, r, n);
        }
    }

    // scan sub-clusters
    let lbl = clust_ht(gv, g);

    // make the initial assignment of ycoords to leftmost nodes by ranks
    let mut maxht = 0.0;
    let lowest = first_node(gv, g, maxrank)?;
    gv[lowest].coord.y = gv[g].rank[maxrank].ht1;
    for r in (minrank..maxrank).rev() {
        let (below, rank) = (&gv[g].rank[r + 1], &gv[g].rank[r]);
        let d0 = below.pht2 + rank.pht1 + f64::from(gv[g].ranksep); // prim node sep
        let d1 = below.ht2 + rank.ht1 + f64::from(CL_OFFSET); // cluster sep
        let delta = fmax(d0, d1);
        // an empty rank may reflect some problem
        if rank.n > 0 {
            let (v, under) = (first_node(gv, g, r)?, first_node(gv, g, r + 1)?);
            gv[v].coord.y = gv[under].coord.y + delta;
        }
        maxht = fmax(maxht, delta);
    }

    // If there are cluster labels and the drawing is rotated, we need special processing to allocate enough room. We use
    // adjustRanks for this, and then recompute the maxht if the ranks are to be equally spaced. This seems simpler and appears
    // to work better than handling equal spacing as a special case.
    if lbl && gv[g].flip() {
        adjust_ranks(gv, g, 0)?;
        if gv[g].exact_ranksep {
            // recompute maxht
            maxht = 0.0;
            let mut d0 = gv[lowest].coord.y;
            for r in (minrank..maxrank).rev() {
                let d1 = gv[first_node(gv, g, r)?].coord.y;
                maxht = fmax(maxht, d1 - d0);
                d0 = d1;
            }
        }
    }

    // re-assign if ranks are equally spaced
    if gv[g].exact_ranksep {
        for r in (minrank..maxrank).rev() {
            // an empty rank may reflect the same problem :-()
            if gv[g].rank[r].n > 0 {
                let (v, under) = (first_node(gv, g, r)?, first_node(gv, g, r + 1)?);
                gv[v].coord.y = gv[under].coord.y + maxht;
            }
        }
    }

    // copy ycoord assignment from leftmost nodes to others
    for n in fast_nodes(gv, g).collect::<Vec<_>>() {
        gv[n].coord.y = gv[first_node(gv, g, gv[n].rank)?].coord.y;
    }
    Ok(())
}

/// The x limits of the real nodes and the clusters of the root graph.
fn root_limits(gv: &Gv, g: GraphId) -> (f64, f64) {
    let mut left = f64::from(i32::MAX);
    let mut right = -f64::from(i32::MAX);
    for r in gv[g].minrank..=gv[g].maxrank {
        let nodes = super::mincross::rank_nodes(gv, g, r);
        let mut real = nodes.iter().filter(|&&v| gv[v].node_type == NORMAL);
        let Some(&first) = real.next() else { continue };
        let last = real.next_back().copied().unwrap_or(first);
        left = c_min(left, gv[first].coord.x - gv[first].lw);
        right = c_max(right, gv[last].coord.x + gv[last].rw);
    }
    let offset = f64::from(CL_OFFSET);
    for &clust in &gv[g].clust {
        left = c_min(left, gv[clust].bb.ll.x - offset);
        right = c_max(right, gv[clust].bb.ur.x + offset);
    }
    (left, right)
}

/// Compute bounding box of g. The x limits of clusters are given by the x positions of ln and rn. This information is stored
/// in the rank field, since it was calculated using network simplex. For the root graph, we don't enforce all the constraints
/// on lr and rn, so we traverse the nodes and subclusters.
fn dot_compute_bb(gv: &mut Gv, g: GraphId, root: GraphId) -> GvResult<()> {
    let (left, right) = if g == gv.dot_root(g) {
        root_limits(gv, g)
    } else {
        let (ln, rn) = boundary(gv, g)?;
        (f64::from(gv[ln].rank), f64::from(gv[rn].rank))
    };
    let bottom = gv[first_node(gv, root, gv[g].maxrank)?].coord.y - gv[g].ht1;
    let top = gv[first_node(gv, root, gv[g].minrank)?].coord.y + gv[g].ht2;
    gv[g].bb = Boxf {
        ll: Pointf::new(left, bottom),
        ur: Pointf::new(right, top),
    };
    Ok(())
}

fn rec_bb(gv: &mut Gv, g: GraphId, root: GraphId) -> GvResult<()> {
    for clust in gv[g].clust.clone() {
        rec_bb(gv, clust, root)?;
    }
    dot_compute_bb(gv, g, root)
}

/// Recursively rescale all bounding boxes using scale factors xf and yf. We assume all the bboxes have been computed.
fn scale_bb(gv: &mut Gv, g: GraphId, xf: f64, yf: f64) {
    for clust in gv[g].clust.clone() {
        scale_bb(gv, clust, xf, yf);
    }
    let bb = &mut gv[g].bb;
    bb.ll.x *= xf;
    bb.ll.y *= yf;
    bb.ur.x *= xf;
    bb.ur.y *= yf;
}

/// The factors for a drawing of `sz` that has to fill `size`. Both X and Y can stretch.
fn fill_factors(size: Pointf, sz: Pointf) -> (f64, f64) {
    let xf = size.x / sz.x;
    let yf = size.y / sz.y;
    if xf < 1.0 || yf < 1.0 {
        if xf < yf {
            return (1.0, yf / xf);
        }
        return (xf / yf, 1.0);
    }
    (xf, yf)
}

/// The factors by which `ratio` stretches the drawing, `None` when it stays as it is.
fn aspect_factors(gv: &mut Gv, g: GraphId) -> Option<(f64, f64)> {
    let bb = gv[g].bb;
    let sz = bb.ur.sub(bb.ll); // normalize
    let sz = if gv[g].flip() { sz.exch_xy() } else { sz };
    let kind = gv[g].drawing.as_ref()?.ratio_kind;
    let filled = if kind == RatioKind::Auto {
        idealsize(gv, g, 0.5)
    } else {
        kind == RatioKind::Fill
    };
    let drawing = gv[g].drawing.as_ref()?;
    let size = drawing.size;
    if filled {
        return (size.x > 0.0).then(|| fill_factors(size, sz));
    }
    if kind == RatioKind::Expand {
        let (xf, yf) = (size.x / bb.ur.x, size.y / bb.ur.y);
        let scale = fmin(xf, yf);
        return (size.x > 0.0 && xf > 1.0 && yf > 1.0).then_some((scale, scale));
    }
    if kind != RatioKind::Value {
        return None;
    }
    let desired = drawing.ratio;
    let actual = sz.y / sz.x;
    if actual < desired {
        return Some((1.0, desired / actual));
    }
    Some((actual / desired, 1.0))
}

/// Set bounding boxes and, if ratio is set, rescale graph. Note that if some dimension shrinks, there may be problems with
/// labels.
fn set_aspect(gv: &mut Gv, g: GraphId) -> GvResult<()> {
    rec_bb(gv, g, g)?;
    if gv[g].maxrank <= 0 {
        return Ok(());
    }
    let Some((xf, yf)) = aspect_factors(gv, g) else {
        return Ok(());
    };
    let (xf, yf) = if gv[g].flip() { (yf, xf) } else { (xf, yf) };
    for n in fast_nodes(gv, g).collect::<Vec<_>>() {
        let coord = &mut gv[n].coord;
        coord.x = (coord.x * xf).round();
        coord.y = (coord.y * yf).round();
    }
    scale_bb(gv, g, xf, yf);
    Ok(())
}

pub fn ports_eq(gv: &Gv, e: EdgeId, f: EdgeId) -> bool {
    let (e, f) = (&gv[e], &gv[f]);
    e.head_port.defined == f.head_port.defined
        && (e.head_port.p == f.head_port.p || !e.head_port.defined)
        && (e.tail_port.p == f.tail_port.p || !e.tail_port.defined)
}

/// make space for the leaf nodes of each rank
///
/// Nothing makes leaf sets (`LEAFSET`) any more, so only the renumbering of `make_leafslots` is left. The loop of the original
/// that follows does nothing either: it compares the rank of a node with itself.
fn expand_leaves(gv: &mut Gv, g: GraphId) {
    for r in gv[g].minrank..=gv[g].maxrank {
        for (i, v) in (0..).zip(super::mincross::rank_nodes(gv, g, r)) {
            gv[v].order = i;
        }
    }
}

/// Add left and right slacknodes to a cluster which are used in the LP to constrain nodes not in g but sharing its ranks to
/// be to the left or right of g by a specified amount. The slacknodes ln and rn give the x position of the left and right side
/// of the cluster's bounding box. In particular, any cluster labels on the left or right side are inside. If a cluster has a
/// label, and we have rankdir!=LR, we make sure the cluster is wide enough for the label. Note that if the label is wider than
/// the cluster, the nodes in the cluster may not be centered.
fn make_lrvn(gv: &mut Gv, g: GraphId) -> GvResult<()> {
    if gv[g].ln.is_some() {
        return Ok(());
    }
    let root = gv.dot_root(g);
    let ln = virtual_node(gv, root)?;
    gv[ln].node_type = SLACKNODE;
    let rn = virtual_node(gv, root)?;
    gv[rn].node_type = SLACKNODE;

    if gv[g].label.is_some() && g != root && !gv[gv.agroot(g)].flip() {
        let w = fmax(gv[g].border[BOTTOM_IX].x, gv[g].border[TOP_IX].x);
        make_aux_edge(gv, ln, rn, w, 0)?;
    }

    gv[g].ln = Some(ln);
    gv[g].rn = Some(rn);
    Ok(())
}

/// make left and right bounding box virtual nodes ln and rn. constrain interior nodes
fn contain_nodes(gv: &mut Gv, g: GraphId) -> GvResult<()> {
    let margin = f64::from(margin_of(gv, g));
    let (ln, rn) = boundary(gv, g)?;
    for r in gv[g].minrank..=gv[g].maxrank {
        let n = gv[g].rank[r].n;
        if n == 0 {
            continue;
        }
        let (Some(first), Some(last)) = (gv.rank_v(g, r, 0), gv.rank_v(g, r, n - 1)) else {
            let message = format!(
                "contain_nodes clust {} rank {r} missing node",
                gv.agnameof_graph(g).as_str()
            );
            gv.warn(message);
            continue;
        };
        make_aux_edge(
            gv,
            ln,
            first,
            gv[first].lw + margin + gv[g].border[LEFT_IX].x,
            0,
        )?;
        make_aux_edge(
            gv,
            last,
            rn,
            gv[last].rw + margin + gv[g].border[RIGHT_IX].x,
            0,
        )?;
    }
    Ok(())
}

/// set g->drawing->size to a reasonable default. returns a boolean to indicate if drawing is to be scaled and filled
fn idealsize(gv: &mut Gv, g: GraphId, minallowed: f64) -> bool {
    let b = gv[g].bb.ur;
    let Some(drawing) = gv[g].drawing.as_mut() else {
        return false;
    };
    // try for one page
    let relpage = drawing.page;
    if relpage.x < 0.001 || relpage.y < 0.001 {
        return false; // no page was specified
    }
    let margin = drawing.margin;
    let relpage = relpage.sub(margin).sub(margin);
    let xf = relpage.x / b.x;
    let yf = relpage.y / b.y;
    if xf >= 1.0 && yf >= 1.0 {
        return false; // fits on one page
    }

    let f = c_max(c_min(xf, yf), minallowed);
    let xf = (f * b.x / relpage.x).ceil() * relpage.x / b.x;
    let yf = (f * b.y / relpage.y).ceil() * relpage.y / b.y;
    drawing.size = Pointf::new(b.x * xf, b.y * yf);
    true
}
