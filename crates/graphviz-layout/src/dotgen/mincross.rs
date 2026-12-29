/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, dotgen/mincross.c.
//!
//! dot_mincross(g) takes a ranked graphs, and finds an ordering that avoids edge crossings. clusters are expanded.
//! N.B. the rank structure is global (not allocated per cluster) because mincross may compare nodes in different clusters.
//!
//! `Root` of the original is always the graph being laid out, here `gv.dot_root(g)`.

use std::collections::VecDeque;

use super::class2::class2;
use super::cluster::{expand_cluster, install_cluster, mark_lowclusters};
use super::decomp::decompose;
use super::fastgr::{
    delete_flat_edge, find_flat_edge, flat_edge, merge_oneway, new_virtual_edge, other_edge,
};
use crate::graph::{Gv, GvError, GvResult, atof, mapbool, qsort, scale_clamp};
use crate::model::{
    AdjMatrix, CLUSTER, EdgeId, FLATORDER, GraphId, MC_SCALE, NEW_RANK, NORMAL, NodeId, REVERSED,
    Ranks, VIRTUAL, c_int,
};

/// A matrix of flat edges larger than this is refused: 256 MiB.
const MAX_MATRIX_BYTES: usize = 1 << 28;

/// `MinQuit`, `MaxIter` and `ReMincross`
#[derive(Clone, Copy, Default, Debug)]
pub struct MincrossOptions {
    pub min_quit: i32,
    pub max_iter: i32,
    pub re_mincross: bool,
}

impl AdjMatrix {
    fn bytes(nrows: usize, ncols: usize) -> GvResult<usize> {
        nrows
            .checked_mul(ncols)
            .map(|bits| bits.div_ceil(8))
            .filter(|&bytes| bytes <= MAX_MATRIX_BYTES)
            .ok_or_else(|| GvError::Limit(format!("{nrows} nodes in a rank with flat edges")))
    }

    /// `new_matrix`
    fn new(nrows: usize, ncols: usize) -> GvResult<Self> {
        Ok(Self {
            nrows,
            ncols,
            data: vec![0; Self::bytes(nrows, ncols)?],
        })
    }

    /// `matrix_get`
    fn get(&self, row: usize, col: usize) -> bool {
        // if this index is beyond anything allocated, infer it as unset
        if row >= self.nrows || col >= self.ncols {
            return false;
        }
        let index = row * self.ncols + col;
        (self.data[index / 8] >> (index % 8)) & 1 != 0
    }

    /// `matrix_set`
    fn set(&mut self, row: usize, col: usize) -> GvResult<()> {
        // if we are updating beyond allocated space, expand the backing store
        if row >= self.nrows || col >= self.ncols {
            let mut larger = Self::new(
                self.nrows.max(row.saturating_add(1)),
                self.ncols.max(col.saturating_add(1)),
            )?;
            for r in 0..self.nrows {
                for c in (0..self.ncols).filter(|&c| self.get(r, c)) {
                    larger.put(r, c);
                }
            }
            *self = larger;
        }
        self.put(row, col);
        Ok(())
    }

    fn put(&mut self, row: usize, col: usize) {
        let index = row * self.ncols + col;
        self.data[index / 8] |= 1 << (index % 8);
    }
}

/// `flatindex`
fn flatindex(gv: &Gv, v: NodeId) -> usize {
    gv[v].low as usize
}

/// The nodes in rank `r` of `g` in order.
pub fn rank_nodes(gv: &Gv, g: GraphId, r: i32) -> Vec<NodeId> {
    let n = gv[g].rank.get(r).map_or(0, |rank| rank.n);
    (0..n).map_while(|i| gv.rank_v(g, r, i)).collect()
}

/// A label of a flat edge in `checkLabelOrder` (`info_t`): the orders of the ends of the edge and the label's node.
struct LabelInfo {
    lo: i32,
    hi: i32,
    np: NodeId,
}

impl LabelInfo {
    /// Whether the original's graph of labels has an edge from `self` to `other`.
    fn is_before(&self, other: &Self) -> bool {
        self.hi <= other.lo
    }
}

/// The labels connected with `start`, in order, and whether one of them has an edge to a node further right. The original
/// calls that a back edge (`getComp`).
fn get_comp(gv: &Gv, labels: &[LabelInfo], seen: &mut [bool], start: usize) -> (Vec<usize>, bool) {
    let mut comp = vec![];
    let mut todo = vec![start];
    let mut has_backedge = false;
    seen[start] = true;
    while let Some(n) = todo.pop() {
        comp.push(n);
        let this = &labels[n];
        for (v, other) in labels.iter().enumerate() {
            let goes_right = gv[other.np].order > gv[this.np].order;
            if this.is_before(other) {
                has_backedge |= goes_right;
            } else if !other.is_before(this) {
                continue;
            }
            if !seen[v] {
                seen[v] = true;
                todo.push(v);
            }
        }
    }
    comp.sort_unstable();
    (comp, has_backedge)
}

/// The labels of `comp` in topological order, always the first that has no predecessor left.
fn topsort(labels: &[LabelInfo], mut comp: Vec<usize>) -> Vec<NodeId> {
    let mut arr = Vec::with_capacity(comp.len());
    while let Some(at) = comp.iter().position(|&n| {
        comp.iter()
            .all(|&u| u == n || !labels[u].is_before(&labels[n]))
    }) {
        arr.push(labels[comp.remove(at)].np);
    }
    arr
}

/// for each pair of nodes (labels), we add an edge. The original builds a graph; the edges follow from the intervals.
fn fix_label_order(gv: &mut Gv, g: GraphId, r: i32, labels: &[LabelInfo]) -> GvResult<()> {
    let have_backedge = labels
        .iter()
        .enumerate()
        .any(|(i, n)| labels[i + 1..].iter().any(|v| v.is_before(n)));
    if !have_backedge {
        return Ok(());
    }
    let mut seen = vec![false; labels.len()];
    for n in 0..labels.len() {
        gv.poll()?;
        if seen[n] {
            continue;
        }
        let (comp, has_backedge) = get_comp(gv, labels, &mut seen, n);
        if comp.len() == 1 || !has_backedge {
            continue;
        }
        let mut indices: Vec<i32> = comp.iter().map(|&n| gv[labels[n].np].order).collect();
        indices.sort_unstable();
        for (v, index) in topsort(labels, comp).into_iter().zip(indices) {
            gv[v].order = index;
            gv.set_rank_v(g, r, index, Some(v));
        }
    }
    Ok(())
}

/// Check that the ordering of labels for flat edges is consistent. This is necessary because dot_position will attempt to
/// force the label to be between the edge's vertices. This can lead to an infeasible problem.
///
/// We check each rank for any flat edge labels (as dummy nodes) and create a graph with a node for each label. If the graph
/// contains more than 1 node, we call fix_label_order to see if there really is a problem and, if so, fix it.
pub fn check_label_order(gv: &mut Gv, g: GraphId) -> GvResult<()> {
    for r in gv[g].minrank..=gv[g].maxrank {
        let mut labels = vec![];
        for u in rank_nodes(gv, g, r) {
            if gv[u].alg.is_none() {
                continue;
            }
            if let [e0, e1, ..] = gv[u].out[..] {
                let (a, b) = (gv[gv.aghead(e0)].order, gv[gv.aghead(e1)].order);
                labels.push(LabelInfo {
                    lo: a.min(b),
                    hi: a.max(b),
                    np: u,
                });
            }
        }
        if labels.len() > 1 {
            fix_label_order(gv, g, r, &labels)?;
        }
    }
    Ok(())
}

/// Minimize edge crossings. Note that nodes are not placed into GD_rank(g) until mincross() is called.
pub fn dot_mincross(gv: &mut Gv, g: GraphId) -> GvResult<()> {
    // check whether malformed input has led to empty cluster that the crossing functions will not anticipate
    let clusters = gv[g].clust.clone();
    for clust in clusters {
        if gv.agfstnode(clust).is_none() {
            gv.warn("removing empty cluster");
            gv[g].clust.retain(|&c| c != clust);
        }
    }

    init_mincross(gv, g)?;

    for c in 0..gv[g].comp.len() {
        init_mccomp(gv, g, c);
        mincross(gv, g, 0)?;
    }

    merge2(gv, g);

    // run mincross on contents of each cluster
    let clusters = gv[g].clust.clone();
    for &clust in &clusters {
        mincross_clust(gv, clust)?;
    }

    let remincross = gv.agget(g, "remincross").is_none_or(mapbool);
    if !clusters.is_empty() && remincross {
        mark_lowclusters(gv, g)?;
        gv.mincross.re_mincross = true;
        mincross(gv, g, 2)?;
    }
    cleanup2(gv, g)
}

fn init_mccomp(gv: &mut Gv, g: GraphId, c: usize) {
    gv[g].nlist = gv[g].comp[c];
    if c > 0 {
        for r in gv[g].minrank..=gv[g].maxrank {
            let rank = &mut gv[g].rank[r];
            rank.v.offset += rank.n;
            rank.n = 0;
        }
    }
}

fn betweenclust(gv: &Gv, mut e: EdgeId) -> bool {
    while let Some(orig) = gv[e].to_orig {
        e = orig;
    }
    gv[gv.agtail(e)].clust != gv[gv.aghead(e)].clust
}

/// The edges `ordering` is about.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Ordering {
    Out,
    In,
}

fn do_ordering_node(gv: &mut Gv, g: GraphId, n: NodeId, which: Ordering) -> GvResult<()> {
    if gv[n].clust.is_some() {
        return Ok(());
    }
    let list = if which == Ordering::Out {
        &gv[n].out
    } else {
        &gv[n].in_
    };
    let mut sortlist: Vec<EdgeId> = list
        .iter()
        .copied()
        .filter(|&e| !betweenclust(gv, e))
        .collect();
    if sortlist.len() <= 1 {
        return Ok(());
    }
    qsort(&mut sortlist, &mut |&e0, &e1| {
        gv.edge_seq(e0).cmp(&gv.edge_seq(e1)) as i32
    });
    for pair in sortlist.windows(2) {
        let other = |e| {
            if which == Ordering::Out {
                gv.aghead(e)
            } else {
                gv.agtail(e)
            }
        };
        let (u, v) = (other(pair[0]), other(pair[1]));
        if find_flat_edge(gv, u, v).is_some() {
            return Ok(());
        }
        let fe = new_virtual_edge(gv, u, v, None)?;
        gv[fe].edge_type = FLATORDER;
        flat_edge(gv, g, fe);
    }
    Ok(())
}

/// Order all nodes in graph
fn do_ordering(gv: &mut Gv, g: GraphId, which: Ordering) -> GvResult<()> {
    for n in gv.agnodes(g) {
        do_ordering_node(gv, g, n, which)?;
    }
    Ok(())
}

/// Order nodes which have the "ordered" attribute
fn do_ordering_for_nodes(gv: &mut Gv, g: GraphId) -> GvResult<()> {
    for n in gv.agnodes(g) {
        let Some(ordering) = gv.late_string(n, gv.syms.n_ordering).cloned() else {
            continue;
        };
        match ordering.as_str() {
            "out" => do_ordering_node(gv, g, n, Ordering::Out)?,
            "in" => do_ordering_node(gv, g, n, Ordering::In)?,
            "" => {}
            other => {
                let message = format!(
                    "ordering '{other}' not recognized for node '{}'.",
                    gv.agnameof(n).as_str()
                );
                gv.warn(message);
            }
        }
    }
    Ok(())
}

/// handle case where graph specifies edge ordering. If the graph does not have an ordering attribute, we then check for
/// nodes having the attribute. Note that, in this implementation, the value of G_ordering dominates the value of N_ordering.
fn ordered_edges(gv: &mut Gv, g: GraphId) -> GvResult<()> {
    if gv.syms.g_ordering.is_none() && gv.syms.n_ordering.is_none() {
        return Ok(());
    }
    if let Some(ordering) = gv.late_string(g, gv.syms.g_ordering).cloned() {
        match ordering.as_str() {
            "out" => do_ordering(gv, g, Ordering::Out)?,
            "in" => do_ordering(gv, g, Ordering::In)?,
            "" => {}
            other => gv.warn(format!("ordering '{other}' not recognized.")),
        }
        return Ok(());
    }
    for subg in gv.agsubgs(g).to_vec() {
        // clusters are processed by separate calls to ordered_edges
        if !gv.is_a_cluster(subg) {
            ordered_edges(gv, subg)?;
        }
    }
    if gv.syms.n_ordering.is_some() {
        do_ordering_for_nodes(gv, g)?;
    }
    Ok(())
}

fn mincross_clust(gv: &mut Gv, g: GraphId) -> GvResult<()> {
    expand_cluster(gv, g)?;
    ordered_edges(gv, g)?;
    flat_breakcycles(gv, g)?;
    flat_reorder(gv, g)?;
    mincross(gv, g, 2)?;
    for clust in gv[g].clust.clone() {
        mincross_clust(gv, clust)?;
    }
    save_vlist(gv, g);
    Ok(())
}

fn left2right(gv: &Gv, g: GraphId, v: NodeId, w: NodeId) -> bool {
    LeftToRight::new(gv, g, gv[v].rank).holds(&Placed::new(gv, v), &Placed::new(gv, w))
}

/// Where an edge ends in the next rank.
struct EdgeEnd {
    order: i32,
    port_x: f64,
    penalty: i32,
}

/// The ends of the edges of a node, close together in memory for `in_cross` and `out_cross`.
#[derive(Default)]
struct EdgeEnds {
    of: Option<NodeId>,
    in_: Vec<EdgeEnd>,
    out: Vec<EdgeEnd>,
}

impl EdgeEnds {
    /// Reads the ends of `v`, unless they are here already. The other ranks must not have changed in between.
    fn read(&mut self, gv: &Gv, v: NodeId, (has_in, has_out): (bool, bool)) {
        if self.of == Some(v) {
            return;
        }
        self.of = Some(v);
        self.in_.clear();
        self.out.clear();
        if has_in {
            self.in_.extend(gv[v].in_.iter().map(|&e| EdgeEnd {
                order: gv[gv.agtail(e)].order,
                port_x: gv[e].tail_port.p.x,
                penalty: i32::from(gv[e].xpenalty),
            }));
        }
        if has_out {
            self.out.extend(gv[v].out.iter().map(|&e| EdgeEnd {
                order: gv[gv.aghead(e)].order,
                port_x: gv[e].head_port.p.x,
                penalty: i32::from(gv[e].xpenalty),
            }));
        }
    }
}

/// The crossings between the edges of neighbours `v` and `w`, as they are and with `v` and `w` exchanged.
fn pair_cross(v: &[EdgeEnd], w: &[EdgeEnd]) -> (i64, i64) {
    let (mut cross, mut exchanged) = (0_i64, 0_i64);
    for e2 in w {
        for e1 in v {
            let penalty = i64::from(e1.penalty.wrapping_mul(e2.penalty));
            let t = e1.order - e2.order;
            if t > 0 || (t == 0 && e1.port_x > e2.port_x) {
                cross += penalty;
            } else if t < 0 || e2.port_x > e1.port_x {
                exchanged += penalty;
            }
        }
    }
    (cross, exchanged)
}

fn exchange(gv: &mut Gv, v: NodeId, w: NodeId) {
    let root = gv.dot_root_of_node(v);
    let r = gv[v].rank;
    let (vi, wi) = (gv[v].order, gv[w].order);
    gv[v].order = wi;
    gv.set_rank_v(root, r, wi, Some(v));
    gv[w].order = vi;
    gv.set_rank_v(root, r, vi, Some(w));
}

fn transpose_step(gv: &mut Gv, g: GraphId, r: i32, reverse: bool) -> GvResult<i64> {
    let root = gv.dot_root(g);
    let mut rv = 0;
    let sides = (r > 0, gv[g].rank.get(r + 1).is_some_and(|rank| rank.n > 0));
    let (mut left, mut right) = (EdgeEnds::default(), EdgeEnds::default());
    gv[g].rank[r].candidate = false;
    for i in 0..gv[g].rank[r].n - 1 {
        let (Some(v), Some(w)) = (gv.rank_v(g, r, i), gv.rank_v(g, r, i + 1)) else {
            break;
        };
        if left2right(gv, g, v, w) {
            continue;
        }
        gv.poll()?;
        left.read(gv, v, sides);
        right.read(gv, w, sides);
        let (in0, in1) = pair_cross(&left.in_, &right.in_);
        let (out0, out1) = pair_cross(&left.out, &right.out);
        // `out_cross` counts in an int
        let c0 = in0 + i64::from(out0 as i32);
        let c1 = in1 + i64::from(out1 as i32);
        if c1 < c0 || (c0 > 0 && reverse && c1 == c0) {
            exchange(gv, v, w);
            rv += c0 - c1;
            gv[root].rank[r].valid = false;
            gv[g].rank[r].candidate = true;

            if r > gv[g].minrank {
                gv[root].rank[r - 1].valid = false;
                gv[g].rank[r - 1].candidate = true;
            }
            if r < gv[g].maxrank {
                gv[root].rank[r + 1].valid = false;
                gv[g].rank[r + 1].candidate = true;
            }
        } else {
            std::mem::swap(&mut left, &mut right);
        }
    }
    Ok(rv)
}

fn transpose(gv: &mut Gv, g: GraphId, reverse: bool) -> GvResult<()> {
    for r in gv[g].minrank..=gv[g].maxrank {
        gv[g].rank[r].candidate = true;
    }
    loop {
        gv.poll()?;
        let mut delta = 0;
        for r in gv[g].minrank..=gv[g].maxrank {
            if gv[g].rank[r].candidate {
                delta += transpose_step(gv, g, r, reverse)?;
            }
        }
        if delta < 1 {
            return Ok(());
        }
    }
}

fn mincross(gv: &mut Gv, g: GraphId, startpass: i32) -> GvResult<i64> {
    const ENDPASS: i32 = 2;
    const CONVERGENCE: f64 = 0.995;
    let options = gv.mincross;
    let mut cur_cross = i64::MAX;
    let mut best_cross = i64::MAX;
    if startpass > 1 {
        cur_cross = ncross(gv, g)?;
        best_cross = cur_cross;
        save_best(gv, g);
    }
    for pass in startpass..=ENDPASS {
        let maxthispass = if pass <= 1 {
            if g == gv.dot_root(g) {
                build_ranks(gv, g, pass)?;
            }
            if pass == 0 {
                flat_breakcycles(gv, g)?;
            }
            flat_reorder(gv, g)?;

            cur_cross = ncross(gv, g)?;
            if cur_cross <= best_cross {
                save_best(gv, g);
                best_cross = cur_cross;
            }
            options.max_iter.min(4)
        } else {
            if cur_cross > best_cross {
                restore_best(gv, g);
            }
            cur_cross = best_cross;
            options.max_iter
        };
        let mut trying = 0;
        for iter in 0..maxthispass {
            if trying >= options.min_quit {
                break;
            }
            trying += 1;
            if cur_cross == 0 {
                break;
            }
            mincross_step(gv, g, iter)?;
            cur_cross = ncross(gv, g)?;
            if cur_cross <= best_cross {
                save_best(gv, g);
                if (cur_cross as f64) < CONVERGENCE * best_cross as f64 {
                    trying = 0;
                }
                best_cross = cur_cross;
            }
        }
        if cur_cross == 0 {
            break;
        }
    }
    if cur_cross > best_cross {
        restore_best(gv, g);
    }
    if best_cross > 0 {
        transpose(gv, g, false)?;
        best_cross = ncross(gv, g)?;
    }
    Ok(best_cross)
}

/// `saveorder(v)` is `ND_coord(v).x`.
fn restore_best(gv: &mut Gv, g: GraphId) {
    let root = gv.dot_root(g);
    for r in gv[g].minrank..=gv[g].maxrank {
        let mut list = rank_nodes(gv, g, r);
        for &n in &list {
            gv[n].order = c_int(gv[n].coord.x);
        }
        gv[root].rank[r].valid = false;
        qsort(&mut list, &mut |&n0, &n1| {
            gv[n0].order.cmp(&gv[n1].order) as i32
        });
        for (i, n) in (0..).zip(list) {
            gv.set_rank_v(g, r, i, Some(n));
        }
    }
}

fn save_best(gv: &mut Gv, g: GraphId) {
    for r in gv[g].minrank..=gv[g].maxrank {
        for i in 0..gv[g].rank[r].n {
            let Some(n) = gv.rank_v(g, r, i) else { break };
            gv[n].coord.x = f64::from(gv[n].order);
        }
    }
}

/// merges the connected components of g
fn merge_components(gv: &mut Gv, g: GraphId) {
    if gv[g].comp.len() <= 1 {
        return;
    }
    let mut u: Option<NodeId> = None;
    for v in gv[g].comp.clone().into_iter().flatten() {
        if let Some(u) = u {
            gv[u].next = Some(v);
        }
        gv[v].prev = u;
        let mut last = v;
        while let Some(next) = gv[last].next {
            last = next;
        }
        u = Some(last);
    }
    // GlobalMinRank and GlobalMaxRank are what the graph still has.
    gv[g].comp.truncate(1);
    gv[g].nlist = gv[g].comp[0];
}

/// merge connected components, create globally consistent rank lists
fn merge2(gv: &mut Gv, g: GraphId) {
    // merge the components and rank limits
    merge_components(gv, g);

    // install complete ranks
    for r in gv[g].minrank..=gv[g].maxrank {
        let rank = &mut gv[g].rank[r];
        rank.n = rank.an;
        rank.v = rank.av;
        for i in 0..gv[g].rank[r].n {
            let Some(v) = gv.rank_v(g, r, i) else {
                gv[g].rank[r].n = i;
                break;
            };
            gv[v].order = i;
        }
    }
}

fn cleanup2(gv: &mut Gv, g: GraphId) -> GvResult<()> {
    // fix vlists of clusters
    for clust in gv[g].clust.clone() {
        rec_reset_vlists(gv, clust)?;
    }

    // remove node temporary edges for ordering nodes
    for r in gv[g].minrank..=gv[g].maxrank {
        for (i, v) in (0..).zip(rank_nodes(gv, g, r)) {
            gv[v].order = i;
            let mut j = 0;
            while let Some(&e) = gv[v].flat_out.get(j) {
                if gv[e].edge_type == FLATORDER {
                    delete_flat_edge(gv, e);
                } else {
                    j += 1;
                }
            }
        }
        // C frees the matrix but keeps the pointer, and flat_edges tests it.
        if let Some(flat) = &mut gv[g].rank[r].flat {
            **flat = AdjMatrix::default();
        }
    }
    Ok(())
}

/// The node to the left (`dir` < 0) or right of `v`.
fn neighbor(gv: &Gv, v: NodeId, dir: i32) -> Option<NodeId> {
    let root = gv.dot_root_of_node(v);
    gv.rank_v(root, gv[v].rank, gv[v].order + dir)
        .filter(|_| dir > 0 || gv[v].order > 0)
}

fn is_a_normal_node_of(gv: &Gv, g: GraphId, v: NodeId) -> bool {
    gv[v].node_type == NORMAL && gv.agcontains(g, v)
}

fn is_a_vnode_of_an_edge_of(gv: &Gv, g: GraphId, v: NodeId) -> bool {
    if gv[v].node_type != VIRTUAL || gv[v].in_.len() != 1 || gv[v].out.len() != 1 {
        return false;
    }
    let mut e = gv[v].out[0];
    while gv[e].edge_type != NORMAL {
        let Some(orig) = gv[e].to_orig else {
            return false;
        };
        e = orig;
    }
    gv.agcontains(g, e)
}

fn inside_cluster(gv: &Gv, g: GraphId, v: NodeId) -> bool {
    is_a_normal_node_of(gv, g, v) || is_a_vnode_of_an_edge_of(gv, g, v)
}

fn furthestnode(gv: &Gv, g: GraphId, v: NodeId, dir: i32) -> NodeId {
    let mut rv = v;
    let mut next = neighbor(gv, v, dir);
    while let Some(u) = next {
        if inside_cluster(gv, g, u) {
            rv = u;
        }
        next = neighbor(gv, u, dir);
    }
    rv
}

/// Whether there is a leader for rank `r` (`GD_rankleader(g)` is not NULL).
fn has_leader_slot(gv: &Gv, g: GraphId, r: i32) -> bool {
    usize::try_from(r).is_ok_and(|r| r < gv[g].rankleader.len())
}

pub fn save_vlist(gv: &mut Gv, g: GraphId) {
    for r in gv[g].minrank..=gv[g].maxrank {
        if has_leader_slot(gv, g, r) {
            gv[g].rankleader[r as usize] = gv.rank_v(g, r, 0);
        }
    }
}

pub fn rec_save_vlists(gv: &mut Gv, g: GraphId) {
    save_vlist(gv, g);
    for clust in gv[g].clust.clone() {
        rec_save_vlists(gv, clust);
    }
}

pub fn rec_reset_vlists(gv: &mut Gv, g: GraphId) -> GvResult<()> {
    // fix vlists of sub-clusters
    for clust in gv[g].clust.clone() {
        rec_reset_vlists(gv, clust)?;
    }
    let root = gv.dot_root(g);
    for r in gv[g].minrank..=gv[g].maxrank {
        if !has_leader_slot(gv, g, r) {
            continue;
        }
        let Some(v) = gv[g].rankleader[r as usize] else {
            continue;
        };
        gv.poll()?;
        let u = furthestnode(gv, g, v, -1);
        let w = furthestnode(gv, g, v, 1);
        gv[g].rankleader[r as usize] = Some(u);
        let (first, last) = (gv[u].order, gv[w].order);
        let mut list = gv[root].rank[r].v;
        list.offset += first;
        let rank = &mut gv[g].rank[r];
        rank.v = list;
        rank.n = last - first + 1;
    }
    Ok(())
}

/// The structures in crossing minimization and positioning require that clusters have some node on each rank. This function
/// recursively guarantees this property. It takes into account nodes and edges in a cluster, the latter causing dummy nodes
/// for intervening ranks. For any rank without node, we create a real node of small size. This is stored in the subgraph sg,
/// for easy removal later.
///
/// I believe it is not necessary to do this for the root graph, as these are laid out one component at a time and these will
/// necessarily have a node on each rank from source to sink levels.
fn real_fill_ranks(gv: &mut Gv, g: GraphId, mut sg: Option<GraphId>) -> GvResult<Option<GraphId>> {
    for clust in gv[g].clust.clone() {
        sg = real_fill_ranks(gv, clust, sg)?;
    }
    let root = gv.dot_root(g);
    if root == g {
        return Ok(sg);
    }
    let mut ranks = vec![false; usize::try_from(gv[root].maxrank + 2).unwrap_or(0)];
    let mut mark = |r: i32| {
        if let Some(slot) = usize::try_from(r).ok().and_then(|r| ranks.get_mut(r)) {
            *slot = true;
        }
    };
    for n in gv.agnodes(g) {
        mark(gv[n].rank);
        for e in gv.agoutedges(g, n) {
            for r in gv[n].rank + 1..=gv[gv.aghead(e)].rank {
                mark(r);
            }
        }
    }
    for r in gv[g].minrank..=gv[g].maxrank {
        if ranks[r as usize] {
            continue;
        }
        let fill = match sg {
            Some(fill) => fill,
            None => gv.agsubg(root, Some("_new_rank"))?,
        };
        sg = Some(fill);
        let n = gv.agnode(fill, None)?;
        let info = &mut gv[n];
        info.rank = r;
        info.lw = 0.5;
        info.rw = 0.5;
        info.ht = 1.0;
        info.uf_size = 1;
        gv.agsubnode(g, n);
    }
    Ok(sg)
}

fn init_mincross(gv: &mut Gv, g: GraphId) -> GvResult<()> {
    gv.mincross = mincross_options(gv, g);
    if gv[g].flags & NEW_RANK != 0 {
        real_fill_ranks(gv, g, None)?;
    }
    class2(gv, g)?;
    decompose(gv, g, 1);
    allocate_ranks(gv, g)?;
    ordered_edges(gv, g)
}

fn flat_rev(gv: &mut Gv, g: GraphId, e: EdgeId) -> GvResult<()> {
    let (tail, head) = (gv.agtail(e), gv.aghead(e));
    let found = gv[head]
        .flat_out
        .iter()
        .copied()
        .find(|&rev| gv.aghead(rev) == tail);
    if let Some(rev) = found {
        merge_oneway(gv, e, rev);
        if gv[rev].edge_type == FLATORDER && gv[rev].to_orig.is_none() {
            gv[rev].to_orig = Some(e);
        }
        other_edge(gv, e);
        return Ok(());
    }
    let rev = new_virtual_edge(gv, head, tail, Some(e))?;
    gv[rev].edge_type = if gv[e].edge_type == FLATORDER {
        FLATORDER
    } else {
        REVERSED
    };
    gv[rev].label = gv[e].label;
    flat_edge(gv, g, rev);
    Ok(())
}

fn set_flat(gv: &mut Gv, g: GraphId, left: NodeId, right: NodeId) -> GvResult<()> {
    let (row, col, r) = (flatindex(gv, left), flatindex(gv, right), gv[left].rank);
    match &mut gv[g].rank[r].flat {
        Some(matrix) => matrix.set(row, col),
        None => Ok(()),
    }
}

fn flat_search(gv: &mut Gv, g: GraphId, v: NodeId) -> GvResult<()> {
    let hascl = gv[gv.dot_root(g)].n_cluster() > 0;
    gv[v].mark = 1;
    gv[v].onstack = true;
    // The lists change while we walk them, so the position is kept and the list read again.
    let mut stack = vec![(v, 0)];
    while let Some((v, i)) = stack.last_mut() {
        let Some(&e) = gv[*v].flat_out.get(*i) else {
            gv[*v].onstack = false;
            stack.pop();
            continue;
        };
        let (tail, head) = (gv.agtail(e), gv.aghead(e));
        let is_outside = hascl && !(gv.agcontains(g, tail) && gv.agcontains(g, head));
        if is_outside || gv[e].weight == 0 {
            *i += 1;
            continue;
        }
        if gv[head].onstack {
            set_flat(gv, g, head, tail)?;
            delete_flat_edge(gv, e);
            if gv[e].edge_type != FLATORDER {
                flat_rev(gv, g, e)?;
            }
            continue;
        }
        *i += 1;
        set_flat(gv, g, tail, head)?;
        if gv[head].mark == 0 {
            gv[head].mark = 1;
            gv[head].onstack = true;
            stack.push((head, 0));
        }
    }
    Ok(())
}

fn flat_breakcycles(gv: &mut Gv, g: GraphId) -> GvResult<()> {
    for r in gv[g].minrank..=gv[g].maxrank {
        gv.poll()?;
        let nodes = rank_nodes(gv, g, r);
        let mut flat = false;
        for (i, &v) in (0..).zip(&nodes) {
            let info = &mut gv[v];
            info.mark = 0;
            info.onstack = false;
            info.low = i;
            flat |= !info.flat_out.is_empty();
        }
        if !flat {
            continue;
        }
        let n = gv[g].rank[r].n as usize;
        gv[g].rank[r].flat = Some(Box::new(AdjMatrix::new(n, n)?));
        for v in nodes {
            if gv[v].mark == 0 {
                flat_search(gv, g, v)?;
            }
        }
    }
    Ok(())
}

/// Allocate rank structure, determining number of nodes per rank. Note that no nodes are put into the structure yet.
pub fn allocate_ranks(gv: &mut Gv, g: GraphId) -> GvResult<()> {
    let len = usize::try_from(gv[g].maxrank + 2).unwrap_or(1);
    // must be 0 based, not GD_minrank
    let mut cn = vec![0_i32; len];
    for n in gv.agnodes(g) {
        // C writes outside the array when the ranks do not fit, which only happens after ranking has failed
        for m in std::iter::once(n).chain(gv.agoutedges(g, n).into_iter().map(|e| gv.aghead(e))) {
            if usize::try_from(gv[m].rank).is_ok_and(|r| r < len) {
                continue;
            }
            let (node, graph) = (gv.agnameof(m).as_str(), gv.agnameof_graph(g).as_str());
            return Err(GvError::Failed(format!(
                "node {node} has rank {}, outside of {graph}",
                gv[m].rank
            )));
        }
        cn[gv[n].rank as usize] += 1;
        for e in gv.agoutedges(g, n) {
            let (tail, head) = (gv[gv.agtail(e)].rank, gv[gv.aghead(e)].rank);
            for r in tail.min(head) + 1..tail.max(head) {
                cn[r as usize] += 1;
            }
        }
    }
    let mut ranks = Ranks::new(len);
    for r in gv[g].minrank..=gv[g].maxrank {
        let an = cn[r as usize] + 1;
        let list = gv.new_node_array(an as usize);
        let rank = &mut ranks[r];
        rank.an = an;
        rank.n = an;
        rank.av = list;
        rank.v = list;
    }
    gv[g].rank = ranks;
    Ok(())
}

/// install a node at the current right end of its rank
pub fn install_in_rank(gv: &mut Gv, g: GraphId, n: NodeId) -> GvResult<()> {
    let r = gv[n].rank;
    let root = gv.dot_root(g);
    let fail = |gv: &Gv, why: String| {
        let (graph, node) = (gv.agnameof_graph(g).as_str(), gv.agnameof(n).as_str());
        Err(GvError::Failed(format!(
            "install_in_rank: {graph} {node} rank {r}: {why}"
        )))
    };
    let Some(rank) = gv[g].rank.get(r).filter(|rank| rank.an > 0).cloned() else {
        return fail(gv, "an = 0".into());
    };
    let i = rank.n;
    gv.set_rank_v(g, r, i, Some(n));
    gv[n].order = i;
    gv[g].rank[r].n += 1;
    if i >= rank.an {
        // an assertion in C
        return fail(gv, format!("more than the {} places of the rank", rank.an));
    }
    let root_an = gv[root].rank.get(r).map_or(0, |rank| rank.an);
    if i > root_an || rank.v.offset + i > rank.av.offset + root_an {
        return fail(
            gv,
            format!("order {i} is above the {root_an} nodes of the rank"),
        );
    }
    if r < gv[g].minrank || r > gv[g].maxrank {
        return fail(
            gv,
            format!("not in rank range [{},{}]", gv[g].minrank, gv[g].maxrank),
        );
    }
    Ok(())
}

/// install nodes in ranks. the initial ordering ensure that series-parallel graphs such as trees are drawn with no
/// crossings. it tries searching in- and out-edges and takes the better of the two initial orderings.
pub fn build_ranks(gv: &mut Gv, g: GraphId, pass: i32) -> GvResult<()> {
    let mut nodes: Vec<NodeId> = crate::ns::fast_nodes(gv, g).collect();
    for &n in &nodes {
        gv[n].mark = 0;
    }
    for r in gv[g].minrank..=gv[g].maxrank {
        gv[g].rank[r].n = 0;
    }

    // if this is a cluster, need to walk GD_nlist backward to preserve input node order
    if g != gv.agroot(g) {
        nodes.reverse();
    }
    let mut q = VecDeque::new();
    for n in nodes {
        let otheredges = if pass == 0 { &gv[n].in_ } else { &gv[n].out };
        if !otheredges.is_empty() || gv[n].mark != 0 {
            continue;
        }
        gv[n].mark = 1;
        q.push_back(n);
        while let Some(n0) = q.pop_front() {
            if gv[n0].ranktype == CLUSTER {
                install_cluster(gv, g, n0, pass, &mut q)?;
            } else {
                install_in_rank(gv, g, n0)?;
                enqueue_neighbors(gv, &mut q, n0, pass);
            }
        }
    }
    let root = gv.dot_root(g);
    for r in gv[g].minrank..=gv[g].maxrank {
        gv[root].rank[r].valid = false;
        let n = gv[g].rank[r].n;
        if gv[g].flip() && n > 0 {
            for j in 0..=(n - 1) / 2 {
                if let (Some(v), Some(w)) = (gv.rank_v(g, r, j), gv.rank_v(g, r, n - 1 - j)) {
                    exchange(gv, v, w);
                }
            }
        }
    }

    if g == root && ncross(gv, g)? > 0 {
        transpose(gv, g, false)?;
    }
    Ok(())
}

pub fn enqueue_neighbors(gv: &mut Gv, q: &mut VecDeque<NodeId>, n0: NodeId, pass: i32) {
    let len = if pass == 0 {
        gv[n0].out.len()
    } else {
        gv[n0].in_.len()
    };
    for i in 0..len {
        let other = if pass == 0 {
            gv.aghead(gv[n0].out[i])
        } else {
            gv.agtail(gv[n0].in_[i])
        };
        if gv[other].mark == 0 {
            gv[other].mark = 1;
            q.push_back(other);
        }
    }
}

fn constraining_flat_edge(gv: &Gv, g: GraphId, e: EdgeId) -> bool {
    gv[e].weight != 0 && inside_cluster(gv, g, gv.agtail(e)) && inside_cluster(gv, g, gv.aghead(e))
}

/// construct nodes reachable from 'here' in post-order. This is the same as doing a topological sort in reverse order.
fn postorder(gv: &mut Gv, g: GraphId, v: NodeId, list: &mut Vec<NodeId>) {
    gv[v].mark = 1;
    let mut stack = vec![(v, 0)];
    while let Some((v, i)) = stack.last_mut() {
        let Some(&e) = gv[*v].flat_out.get(*i) else {
            list.push(*v);
            stack.pop();
            continue;
        };
        *i += 1;
        let head = gv.aghead(e);
        if gv[head].mark == 0 && constraining_flat_edge(gv, g, e) {
            gv[head].mark = 1;
            stack.push((head, 0));
        }
    }
}

/// construct reverse topological sort order
fn reverse_topological_order(gv: &mut Gv, g: GraphId, r: i32) -> Vec<NodeId> {
    let mut nodes = rank_nodes(gv, g, r);
    for &v in &nodes {
        gv[v].mark = 0;
    }
    if !gv[g].flip() {
        nodes.reverse();
    }
    let mut temprank = Vec::with_capacity(nodes.len());
    for v in nodes {
        let is_constrained =
            |list: &[EdgeId]| list.iter().any(|&e| constraining_flat_edge(gv, g, e));
        let has_in = is_constrained(&gv[v].flat_in);
        if !has_in && !is_constrained(&gv[v].flat_out) {
            temprank.push(v);
        } else if gv[v].mark == 0 && !has_in {
            postorder(gv, g, v, &mut temprank);
        }
    }
    temprank
}

/// nonconstraint flat edges must be made LR
fn turn_nonconstraint_edges(gv: &mut Gv, g: GraphId, v: NodeId) -> GvResult<()> {
    let mut j = 0;
    while let Some(&e) = gv[v].flat_out.get(j) {
        let (tail, head) = (gv[gv.agtail(e)].order, gv[gv.aghead(e)].order);
        let is_backward = if gv[g].flip() {
            head > tail
        } else {
            head < tail
        };
        if is_backward {
            delete_flat_edge(gv, e);
            flat_rev(gv, g, e)?;
        } else {
            j += 1;
        }
    }
    Ok(())
}

fn flat_reorder(gv: &mut Gv, g: GraphId) -> GvResult<()> {
    if !gv[g].has_flat_edges {
        return Ok(());
    }
    let root = gv.dot_root(g);
    for r in gv[g].minrank..=gv[g].maxrank {
        gv.poll()?;
        let Some(first) = gv.rank_v(g, r, 0).filter(|_| gv[g].rank[r].n > 0) else {
            continue;
        };
        let base_order = gv[first].order;
        let mut temprank = reverse_topological_order(gv, g, r);
        if !temprank.is_empty() {
            if !gv[g].flip() {
                temprank.reverse();
            }
            let n = gv[g].rank[r].n;
            if temprank.len() < n as usize {
                return Err(GvError::Failed(format!(
                    "flat edges of rank {r} form a cycle"
                )));
            }
            temprank.truncate(n as usize);
            for (i, &v) in (0..).zip(&temprank) {
                gv.set_rank_v(g, r, i, Some(v));
                gv[v].order = i + base_order;
            }
            for v in temprank {
                turn_nonconstraint_edges(gv, g, v)?;
            }
            // postprocess to restore intended order
        }
        // else do no harm!
        gv[root].rank[r].valid = false;
    }
    Ok(())
}

/// What `reorder` needs to know of a node, close together in memory.
#[derive(Clone, Copy)]
struct Placed {
    node: NodeId,
    mval: f64,
    clust: Option<GraphId>,
    is_skeleton: bool,
    flatindex: usize,
}

impl Placed {
    fn new(gv: &Gv, node: NodeId) -> Self {
        let info = &gv[node];
        let is_skeleton = info.ranktype == CLUSTER && info.node_type == VIRTUAL;
        Self {
            node,
            mval: info.mval,
            clust: info.clust,
            is_skeleton,
            flatindex: flatindex(gv, node),
        }
    }
}

/// `left2right` for the nodes of one rank.
struct LeftToRight<'a> {
    re_mincross: bool,
    is_flipped: bool,
    flat: Option<&'a AdjMatrix>,
}

impl<'a> LeftToRight<'a> {
    fn new(gv: &'a Gv, g: GraphId, r: i32) -> Self {
        let flat = gv[g].rank.get(r).and_then(|rank| rank.flat.as_deref());
        Self {
            re_mincross: gv.mincross.re_mincross,
            is_flipped: gv[g].flip(),
            flat,
        }
    }

    fn holds(&self, v: &Placed, w: &Placed) -> bool {
        // CLUSTER indicates orig nodes of clusters, and vnodes of skeletons
        if self.re_mincross {
            if v.clust != w.clust {
                return true;
            }
        } else if v.clust != w.clust && v.clust.is_some() && w.clust.is_some() {
            // the following allows cluster skeletons to be swapped
            return !v.is_skeleton && !w.is_skeleton;
        }
        let Some(flat) = self.flat else { return false };
        let (v, w) = if self.is_flipped { (w, v) } else { (v, w) };
        flat.get(v.flatindex, w.flatindex)
    }
}

/// The first node after `lp` that `lp` can be compared with, and whether it must stay to the right. `None` at the end.
fn find_comparable(row: &[Placed], left2right: &LeftToRight, lp: usize) -> Option<(usize, bool)> {
    let left = row.get(lp)?;
    let mut sawclust = false;
    for (rp, right) in row.iter().enumerate().skip(lp + 1) {
        if sawclust && right.clust.is_some() {
            continue;
        }
        if left2right.holds(left, right) {
            return Some((rp, true));
        }
        if right.mval >= 0.0 {
            return Some((rp, false));
        }
        sawclust |= right.clust.is_some();
    }
    None
}

/// Sorts a rank by `mval`, as far as its nodes may pass each other. Returns whether anything moved.
fn sort_row(
    gv: &Gv,
    row: &mut [Placed],
    left2right: &LeftToRight,
    reverse: bool,
    hasfixed: bool,
) -> GvResult<bool> {
    let mut changed = false;
    let mut ep = row.len();
    for _ in 0..row.len() {
        gv.poll()?;
        let row = &mut row[..ep];
        let mut lp = 0;
        // find leftmost node that can be compared
        while let Some(skipped) = row[lp..]
            .iter()
            .position(|v| v.mval >= 0.0 || v.mval.is_nan())
        {
            lp += skipped;
            let Some((rp, muststay)) = find_comparable(row, left2right, lp) else {
                break;
            };
            if !muststay {
                let (p1, p2) = (row[lp].mval, row[rp].mval);
                if p1 > p2 || (p1 >= p2 && reverse) {
                    row.swap(lp, rp);
                    changed = true;
                }
            }
            lp = rp;
        }
        if !hasfixed && !reverse {
            ep -= 1;
        }
    }
    Ok(changed)
}

fn reorder(gv: &mut Gv, g: GraphId, r: i32, reverse: bool, hasfixed: bool) -> GvResult<()> {
    let nodes = rank_nodes(gv, g, r);
    let root = gv.dot_root(g);
    // `exchange` moves nodes by their order in the root's rank
    let orders: Vec<i32> = nodes.iter().map(|&v| gv[v].order).collect();
    let mut row: Vec<Placed> = nodes.iter().map(|&v| Placed::new(gv, v)).collect();
    if sort_row(gv, &mut row, &LeftToRight::new(gv, g, r), reverse, hasfixed)? {
        for (order, placed) in orders.into_iter().zip(row) {
            gv[placed.node].order = order;
            gv.set_rank_v(root, r, order, Some(placed.node));
        }
        gv[root].rank[r].valid = false;
        if r > 0 {
            gv[root].rank[r - 1].valid = false;
        }
    }
    Ok(())
}

fn mincross_step(gv: &mut Gv, g: GraphId, pass: i32) -> GvResult<()> {
    let root = gv.dot_root(g);
    let reverse = pass % 4 < 2;
    let (minrank, maxrank) = (gv[g].minrank, gv[g].maxrank);
    let (first, last, dir) = if pass % 2 == 0 {
        // down pass
        (
            if minrank > gv[root].minrank {
                minrank
            } else {
                minrank + 1
            },
            maxrank,
            1,
        )
    } else {
        // up pass
        (
            if maxrank < gv[root].maxrank {
                maxrank
            } else {
                maxrank - 1
            },
            minrank,
            -1,
        )
    };

    let mut r = first;
    // C tests r != last + dir; with one rank only, the first rank is already past the last one.
    while r != last + dir {
        let other = r - dir;
        let hasfixed = medians(gv, g, r, other);
        reorder(gv, g, r, reverse, hasfixed)?;
        r += dir;
    }
    transpose(gv, g, !reverse)
}

/// Crossings between the edges of one node that come from their ports.
fn local_cross(gv: &Gv, list: &[EdgeId], dir: i32) -> i32 {
    let is_out = dir > 0;
    let order = |e| gv[if is_out { gv.aghead(e) } else { gv.agtail(e) }].order;
    let port = |e: EdgeId| {
        if is_out {
            gv[e].tail_port.p.x
        } else {
            gv[e].head_port.p.x
        }
    };
    let mut cross = 0_i32;
    for (i, &e) in list.iter().enumerate() {
        for &f in &list[i + 1..] {
            if f64::from(order(f) - order(e)) * (port(f) - port(e)) < 0.0 {
                let penalty = i32::from(gv[e].xpenalty).wrapping_mul(i32::from(gv[f].xpenalty));
                cross = cross.wrapping_add(penalty);
            }
        }
    }
    cross
}

/// `Count` of `rcross`: the penalties of the edges so far by where they end, and their sums over blocks.
struct Crossed {
    count: Vec<i32>,
    blocks: Vec<i64>,
    max: usize,
    /// a sum over a block says nothing about single counts then
    has_negative: bool,
}

impl Crossed {
    const BLOCK: usize = 64;

    fn new(len: usize) -> Self {
        Self {
            count: vec![0; len],
            blocks: vec![0; len.div_ceil(Self::BLOCK)],
            max: 0,
            has_negative: false,
        }
    }

    fn add(&mut self, order: usize, penalty: i32) {
        self.max = self.max.max(order);
        if let Some(count) = self.count.get_mut(order) {
            let before = *count;
            *count = before.wrapping_add(penalty);
            self.blocks[order / Self::BLOCK] += i64::from(*count) - i64::from(before);
            self.has_negative |= penalty < 0 || *count < 0;
        }
    }

    /// The crossings of an edge with those that end behind it.
    fn beyond(&self, order: usize, penalty: i32) -> i64 {
        // as in C, where each product is an int
        let sum = |counts: &[i32]| {
            counts
                .iter()
                .map(|count| i64::from(count.wrapping_mul(penalty)))
                .sum::<i64>()
        };
        let Some(counts) = self.count.get(order.wrapping_add(1)..=self.max) else {
            return 0;
        };
        let start = order + 1;
        let first_block = start.div_ceil(Self::BLOCK);
        let last_block = (self.max + 1) / Self::BLOCK;
        let is_large = |sum: i64| sum > i64::from(i16::MAX);
        if self.has_negative
            || first_block >= last_block
            || self.blocks[first_block..last_block]
                .iter()
                .any(|&sum| is_large(sum))
        {
            return sum(counts);
        }
        let inner: i64 = self.blocks[first_block..last_block].iter().sum();
        let (head, rest) = counts.split_at(first_block * Self::BLOCK - start);
        let tail = &rest[(last_block - first_block) * Self::BLOCK..];
        sum(head) + inner * i64::from(penalty) + sum(tail)
    }
}

fn rcross(gv: &Gv, g: GraphId, r: i32) -> GvResult<i64> {
    let mut cross = 0_i64;
    let root = gv.dot_root(g);
    let below = gv[root].rank.get(r + 1).map_or(0, |rank| rank.n);
    let mut count = Crossed::new(usize::try_from(below).unwrap_or(0) + 1);
    let top = rank_nodes(gv, g, r);

    let mut ends = Vec::new();
    for &v in &top {
        gv.poll()?;
        ends.clear();
        ends.extend(
            gv[v]
                .out
                .iter()
                .map(|&e| (gv[gv.aghead(e)].order as usize, i32::from(gv[e].xpenalty))),
        );
        for &(order, penalty) in &ends {
            cross += count.beyond(order, penalty);
        }
        for &(order, penalty) in &ends {
            count.add(order, penalty);
        }
    }
    for v in top {
        gv.poll()?;
        if gv[v].has_port {
            cross += i64::from(local_cross(gv, &gv[v].out, 1));
        }
    }
    for v in rank_nodes(gv, g, r + 1) {
        gv.poll()?;
        if gv[v].has_port {
            cross += i64::from(local_cross(gv, &gv[v].in_, -1));
        }
    }
    Ok(cross)
}

/// The crossings of the whole graph that `g` is part of.
fn ncross(gv: &mut Gv, g: GraphId) -> GvResult<i64> {
    let g = gv.dot_root(g);
    let mut count = 0;
    for r in gv[g].minrank..gv[g].maxrank {
        if !gv[g].rank[r].valid {
            let nc = rcross(gv, g, r)?;
            gv[g].rank[r].cache_nc = nc;
            gv[g].rank[r].valid = true;
        }
        count += gv[g].rank[r].cache_nc;
    }
    Ok(count)
}

/// Calculate a mval for nodes with no in or out non-flat edges. Assume (ND_out(n).size == 0) && (ND_in(n).size == 0).
/// Find flat edge a->n where a has the largest order and set n.mval = a.mval+1, assuming a.mval is defined (>=0). If there
/// are no flat in edges, find flat edge n->a where a has the smallest order and set * n.mval = a.mval-1, assuming a.mval is
/// > 0. Return true if n.mval is left -1, indicating a fixed node for sorting.
fn flat_mval(gv: &mut Gv, n: NodeId) -> bool {
    if let Some((&first, rest)) = gv[n].flat_in.split_first() {
        let mut nn = gv.agtail(first);
        for &e in rest {
            if gv[gv.agtail(e)].order > gv[nn].order {
                nn = gv.agtail(e);
            }
        }
        if gv[nn].mval >= 0.0 {
            gv[n].mval = gv[nn].mval + 1.0;
            return false;
        }
    } else if let Some((&first, rest)) = gv[n].flat_out.split_first() {
        let mut nn = gv.aghead(first);
        for &e in rest {
            if gv[gv.aghead(e)].order < gv[nn].order {
                nn = gv.aghead(e);
            }
        }
        if gv[nn].mval > 0.0 {
            gv[n].mval = gv[nn].mval - 1.0;
            return false;
        }
    }
    true
}

/// `VAL`
fn port_value(gv: &Gv, n: NodeId, port_order: u8) -> i32 {
    MC_SCALE
        .wrapping_mul(gv[n].order)
        .wrapping_add(i32::from(port_order))
}

/// The position `n` would like, from the sorted positions of its neighbours.
fn median(list: &mut [i32]) -> f64 {
    match *list {
        [] => return -1.0,
        [only] => return f64::from(only),
        [a, b] => return f64::from(a.wrapping_add(b) / 2),
        _ => list.sort_unstable(),
    }
    let j = list.len();
    if j % 2 == 1 {
        return f64::from(list[j / 2]);
    }
    // weighted median
    let rm = j / 2;
    let lm = rm - 1;
    let rspan = list[j - 1] - list[rm];
    let lspan = list[lm] - list[0];
    if lspan == rspan {
        return f64::from((list[lm] + list[rm]) / 2);
    }
    let w = f64::from(list[lm]) * f64::from(rspan) + f64::from(list[rm]) * f64::from(lspan);
    w / f64::from(lspan + rspan)
}

fn medians(gv: &mut Gv, g: GraphId, r0: i32, r1: i32) -> bool {
    let nodes = rank_nodes(gv, g, r0);
    let mut list = vec![];
    for &n in &nodes {
        list.clear();
        if r1 > r0 {
            let edges = gv[n].out.iter().filter(|&&e| gv[e].xpenalty > 0);
            list.extend(edges.map(|&e| port_value(gv, gv.aghead(e), gv[e].head_port.order)));
        } else {
            let edges = gv[n].in_.iter().filter(|&&e| gv[e].xpenalty > 0);
            list.extend(edges.map(|&e| port_value(gv, gv.agtail(e), gv[e].tail_port.order)));
        }
        gv[n].mval = median(&mut list);
    }
    let mut hasfixed = false;
    for n in nodes {
        if gv[n].out.is_empty() && gv[n].in_.is_empty() {
            hasfixed |= flat_mval(gv, n);
        }
    }
    hasfixed
}

/// following code deals with weights of edges of "virtual" nodes: ordinary, singleton, virtual
const TABLE: [[i32; 3]; 3] = [[1, 1, 1], [1, 2, 2], [1, 2, 4]];

fn endpoint_class(gv: &Gv, n: NodeId) -> usize {
    if gv[n].node_type == VIRTUAL {
        return 2;
    }
    usize::from(gv[n].weight_class <= 1)
}

pub fn virtual_weight(gv: &mut Gv, e: EdgeId) -> GvResult<()> {
    let t = TABLE[endpoint_class(gv, gv.agtail(e))][endpoint_class(gv, gv.aghead(e))];

    // check whether the upcoming computation will overflow
    if i32::MAX / t < gv[e].weight {
        return Err(GvError::Failed(
            "overflow when calculating virtual weight of edge".into(),
        ));
    }
    gv[e].weight = gv[e].weight.wrapping_mul(t);
    Ok(())
}

fn mincross_options(gv: &Gv, g: GraphId) -> MincrossOptions {
    // set default values
    const MIN_QUIT: i32 = 8;
    const MAX_ITER: i32 = 24;
    let limit = gv.agget(g, "mclimit").map(atof).filter(|&f| f > 0.0);
    let scale = |value| limit.map_or(value, |f| scale_clamp(value, f).max(1));
    MincrossOptions {
        min_quit: scale(MIN_QUIT),
        max_iter: scale(MAX_ITER),
        re_mincross: false,
    }
}
