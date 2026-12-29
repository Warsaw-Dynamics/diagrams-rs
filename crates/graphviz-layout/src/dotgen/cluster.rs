/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, dotgen/cluster.c: collapse and expand clusters for mincross.

use std::collections::VecDeque;

use super::class2::{UpdateCount, class2, merge_chain, mergeable};
use super::fastgr::{
    delete_fast_edge, delete_fast_node, fast_node, find_fast_edge, find_flat_edge, flat_edge,
    merge_oneway, other_edge, safe_other_edge, virtual_edge, virtual_node,
};
use super::mincross::{allocate_ranks, build_ranks, enqueue_neighbors, install_in_rank};
use super::position::ports_eq;
use crate::graph::{Gv, GvError, GvResult};
use crate::model::{CL_CROSS, CLUSTER, CLUSTER_EDGE, EdgeId, GraphId, NORMAL, NodeId, VIRTUAL};

/// `GD_rankleader(g)[r]`
pub fn rankleader(gv: &Gv, g: GraphId, r: i32) -> Option<NodeId> {
    gv[g]
        .rankleader
        .get(usize::try_from(r).ok()?)
        .copied()
        .flatten()
}

fn expect_leader(gv: &Gv, g: GraphId, r: i32) -> GvResult<NodeId> {
    rankleader(gv, g, r).ok_or_else(|| {
        GvError::Failed(format!(
            "cluster {} has no leader on rank {r}",
            gv.agnameof_graph(g).as_str()
        ))
    })
}

fn broken_chain(gv: &Gv, orig: EdgeId) -> GvError {
    let (tail, head) = (gv.agtail(orig), gv.aghead(orig));
    GvError::Failed(format!(
        "lost the path of edge {} to {}",
        gv.agnameof(tail).as_str(),
        gv.agnameof(head).as_str()
    ))
}

fn map_interclust_node(gv: &Gv, n: NodeId) -> GvResult<NodeId> {
    match gv[n].clust.filter(|&clust| !gv[clust].expanded) {
        Some(clust) => expect_leader(gv, clust, gv[n].rank),
        None => Ok(n),
    }
}

/// make d slots starting at position pos (where 1 already exists)
fn make_slots(gv: &mut Gv, root: GraphId, r: i32, pos: i32, d: i32) {
    let n = gv[root].rank[r].n;
    let mut shift = |i: i32| {
        let v = gv.rank_v(root, r, i);
        if let Some(v) = v {
            gv[v].order = i + d - 1;
        }
        gv.set_rank_v(root, r, i + d - 1, v);
    };
    if d <= 0 {
        (pos - d + 1..n).for_each(&mut shift);
        for i in n + d - 1..n {
            gv.set_rank_v(root, r, i, None);
        }
    } else {
        (pos + 1..n).rev().for_each(&mut shift);
        for i in pos + 1..pos + d {
            gv.set_rank_v(root, r, i, None);
        }
    }
    gv[root].rank[r].n += d - 1;
}

fn clone_vn(gv: &mut Gv, g: GraphId, vn: NodeId) -> GvResult<NodeId> {
    let (r, order) = (gv[vn].rank, gv[vn].order);
    make_slots(gv, g, r, order, 2);
    let rv = virtual_node(gv, g)?;
    gv[rv].lw = gv[vn].lw;
    gv[rv].rw = gv[vn].rw;
    gv[rv].rank = r;
    gv[rv].order = order + 1;
    gv.set_rank_v(g, r, order + 1, Some(rv));
    Ok(rv)
}

fn is_between_real_nodes(gv: &Gv, from: NodeId, to: NodeId) -> bool {
    gv[from].node_type == NORMAL && gv[to].node_type == NORMAL
}

/// Gives `orig` a path of its own next to one that several edges share.
fn split_path(
    gv: &mut Gv,
    ends: (NodeId, NodeId),
    orig: EdgeId,
    mut ve: EdgeId,
    edge_type: i8,
) -> GvResult<()> {
    let (from, to) = ends;
    let (first, last) = (gv[from].rank, gv[to].rank);
    gv[orig].to_virt = None;
    if last - first == 1
        && let Some(e) = find_fast_edge(gv, from, to).filter(|&e| ports_eq(gv, orig, e))
    {
        merge_oneway(gv, orig, e);
        if is_between_real_nodes(gv, from, to) {
            other_edge(gv, orig);
        }
        return Ok(());
    }
    let root = gv.dot_root_of_node(from);
    let mut u = from;
    for r in first..last {
        let v = if r < last - 1 {
            clone_vn(gv, root, gv.aghead(ve))?
        } else {
            to
        };
        let e = virtual_edge(gv, u, v, Some(orig))?;
        gv[e].edge_type = edge_type;
        u = v;
        gv[ve].count = gv[ve].count.wrapping_sub(1);
        match gv[gv.aghead(ve)].out.first() {
            Some(&next) => ve = next,
            None if r < last - 1 => return Err(broken_chain(gv, orig)),
            None => {}
        }
    }
    Ok(())
}

fn map_path(
    gv: &mut Gv,
    ends: (NodeId, NodeId),
    orig: EdgeId,
    ve: EdgeId,
    edge_type: i8,
) -> GvResult<()> {
    let (from, to) = ends;
    let span = gv[to].rank - gv[from].rank;
    if span <= 0 {
        return Err(broken_chain(gv, orig));
    }
    if gv.agtail(ve) == from && gv.aghead(ve) == to {
        return Ok(());
    }
    if gv[ve].count > 1 {
        return split_path(gv, ends, orig, ve, edge_type);
    }
    if span == 1 {
        if let Some(ve) = find_fast_edge(gv, from, to).filter(|&ve| ports_eq(gv, orig, ve)) {
            gv[orig].to_virt = Some(ve);
            gv[ve].edge_type = edge_type;
            gv[ve].count = gv[ve].count.wrapping_add(1);
            if is_between_real_nodes(gv, from, to) {
                other_edge(gv, orig);
            }
        } else {
            gv[orig].to_virt = None;
            let ve = virtual_edge(gv, from, to, Some(orig))?;
            gv[ve].edge_type = edge_type;
        }
        return Ok(());
    }
    let mut e = ve;
    if gv.agtail(ve) != from {
        gv[orig].to_virt = None;
        e = virtual_edge(gv, from, gv.aghead(ve), Some(orig))?;
        gv[orig].to_virt = Some(e);
        delete_fast_edge(gv, ve);
    }
    while gv[gv.aghead(e)].rank != gv[to].rank {
        e = *gv[gv.aghead(e)]
            .out
            .first()
            .ok_or_else(|| broken_chain(gv, orig))?;
    }
    if gv.aghead(e) != to {
        let ve = e;
        let e = virtual_edge(gv, gv.agtail(ve), to, Some(orig))?;
        gv[e].edge_type = edge_type;
        delete_fast_edge(gv, ve);
    }
    Ok(())
}

fn make_interclust_chain(gv: &mut Gv, from: NodeId, to: NodeId, orig: EdgeId) -> GvResult<()> {
    let u = map_interclust_node(gv, from)?;
    let v = map_interclust_node(gv, to)?;
    let newtype = if u == from && v == to {
        VIRTUAL
    } else {
        CLUSTER_EDGE
    };
    let ve = gv[orig].to_virt.ok_or_else(|| broken_chain(gv, orig))?;
    map_path(gv, (u, v), orig, ve, newtype)
}

/// Installs one edge that leaves the cluster. Gives the edge that following ones are compared with.
fn install_interclust(
    gv: &mut Gv,
    subg: GraphId,
    prev: Option<EdgeId>,
    e: EdgeId,
) -> GvResult<Option<EdgeId>> {
    let g = gv.dot_root(subg);
    let (tail, head) = (gv.agtail(e), gv.aghead(e));
    let (tail_rank, head_rank) = (gv[tail].rank, gv[head].rank);
    // short/flat multi edges
    if let Some(twin) = prev.filter(|_| mergeable(gv, prev, e)) {
        gv[e].to_virt = if tail_rank == head_rank { prev } else { None };
        // else internal edge
        if let Some(chain) = gv[twin].to_virt {
            gv[e].to_virt = None;
            merge_chain(gv, subg, e, chain, UpdateCount::No);
            safe_other_edge(gv, e);
        }
        return Ok(prev);
    }

    // flat edges
    if tail_rank == head_rank {
        let Some(fe) = find_flat_edge(gv, tail, head) else {
            if gv[e].to_virt.is_none() {
                flat_edge(gv, g, e);
            }
            return Ok(Some(e));
        };
        if e != fe {
            safe_other_edge(gv, e);
            if gv[e].to_virt.is_none() {
                merge_oneway(gv, e, fe);
            }
        }
        return Ok(prev);
    }

    // forward edges
    if head_rank > tail_rank {
        make_interclust_chain(gv, tail, head, e)?;
    } else {
        // backward edges
        make_interclust_chain(gv, head, tail, e)?;
    }
    Ok(Some(e))
}

/// attach and install edges between clusters. essentially, class2() for interclust edges.
fn interclexp(gv: &mut Gv, subg: GraphId) -> GvResult<()> {
    let g = gv.dot_root(subg);
    for n in gv.agnodes(subg) {
        gv.poll()?;
        // N.B. n may be in a sub-cluster of subg
        let mut prev = None;
        let mut next = gv.agfstedge(g, n);
        while let Some(e) = next {
            next = gv.agnxtedge(g, e, n);
            if !gv.agcontains(subg, e) {
                // canonicalize edge
                prev = install_interclust(gv, subg, prev, e.out_half())?;
            }
        }
    }
    Ok(())
}

fn merge_ranks(gv: &mut Gv, subg: GraphId) -> GvResult<()> {
    let root = gv.dot_root(subg);
    let (minrank, maxrank) = (gv[subg].minrank, gv[subg].maxrank);
    if minrank > maxrank {
        return Err(GvError::Failed("corrupted rank bounds".into()));
    }
    if minrank > 0 {
        gv[root].rank[minrank - 1].valid = false;
    }
    for r in minrank..=maxrank {
        let d = gv[subg].rank[r].n;
        let ipos = gv[expect_leader(gv, subg, r)?].order;
        make_slots(gv, root, r, ipos, d);
        for i in 0..d {
            let v = gv.rank_v(subg, r, i);
            gv.set_rank_v(root, r, ipos + i, v);
            let Some(v) = v else { continue };
            gv[v].order = ipos + i;
            delete_fast_node(gv, subg, v);
            fast_node(gv, root, v);
        }
        let mut list = gv[root].rank[r].v;
        list.offset += ipos;
        gv[subg].rank[r].v = list;
        gv[root].rank[r].valid = false;
    }
    if maxrank + 1 < gv[root].maxrank {
        gv[root].rank[maxrank + 1].valid = false;
    }
    gv[subg].expanded = true;
    Ok(())
}

fn remove_rankleaders(gv: &mut Gv, g: GraphId) -> GvResult<()> {
    let root = gv.dot_root(g);
    for r in gv[g].minrank..=gv[g].maxrank {
        let v = expect_leader(gv, g, r)?;
        // remove the entire chain
        while let Some(&e) = gv[v].out.first() {
            delete_fast_edge(gv, e);
        }
        while let Some(&e) = gv[v].in_.first() {
            delete_fast_edge(gv, e);
        }
        delete_fast_node(gv, root, v);
        gv[g].rankleader[r as usize] = None;
    }
    Ok(())
}

/// delete virtual nodes of a cluster, and install real nodes or sub-clusters
pub fn expand_cluster(gv: &mut Gv, subg: GraphId) -> GvResult<()> {
    // build internal structure of the cluster
    class2(gv, subg)?;
    gv[subg].comp = vec![gv[subg].nlist];
    allocate_ranks(gv, subg)?;
    build_ranks(gv, subg, 0)?;
    merge_ranks(gv, subg)?;

    // build external structure of the cluster
    interclexp(gv, subg)?;
    remove_rankleaders(gv, subg)
}

/// The virtual nodes on the path of `orig`, as far as the first real node.
fn path_vnodes(gv: &Gv, orig: EdgeId) -> Vec<NodeId> {
    let mut nodes = vec![];
    let mut next = gv[orig].to_virt;
    while let Some(vn) = next
        .map(|e| gv.aghead(e))
        .filter(|&vn| gv[vn].node_type == VIRTUAL)
    {
        nodes.push(vn);
        // trouble if concentrators and clusters are mixed
        next = gv[vn].out.first().copied();
    }
    nodes
}

/// this function marks every node in <g> with its top-level cluster under <g>
pub fn mark_clusters(gv: &mut Gv, g: GraphId) {
    // remove sub-clusters below this level
    for n in gv.agnodes(g) {
        if gv[n].ranktype == CLUSTER {
            gv.uf_singleton(n);
        }
        gv[n].clust = None;
    }

    for clust in gv[g].clust.clone() {
        for n in gv.agnodes(clust) {
            if gv[n].ranktype != NORMAL {
                let (node, graph) = (gv.agnameof(n).as_str(), gv.agnameof_graph(g).as_str());
                let message =
                    format!("{node} was already in a rankset, deleted from cluster {graph}");
                gv.warn(message);
                gv.agdelnode(clust, n);
                continue;
            }
            if let Some(leader) = gv[clust].leader {
                gv.uf_setname(n, leader);
            }
            gv[n].clust = Some(clust);
            gv[n].ranktype = CLUSTER;

            // here we mark the vnodes of edges in the cluster
            for orig in gv.agoutedges(clust, n) {
                for vn in path_vnodes(gv, orig) {
                    gv[vn].clust = Some(clust);
                }
            }
        }
    }
}

pub fn build_skeleton(gv: &mut Gv, g: GraphId, subg: GraphId) -> GvResult<()> {
    let (minrank, maxrank) = (gv[subg].minrank, gv[subg].maxrank);
    if minrank < 0 {
        let name = gv.agnameof_graph(subg).as_str();
        return Err(GvError::Failed(format!(
            "the ranks of {name} start at {minrank}"
        )));
    }
    gv[subg].rankleader = vec![None; usize::try_from(maxrank + 2).unwrap_or(0)];
    let mut prev = None;
    for r in minrank..=maxrank {
        let v = virtual_node(gv, g)?;
        gv[subg].rankleader[r as usize] = Some(v);
        gv[v].rank = r;
        gv[v].ranktype = CLUSTER;
        gv[v].clust = Some(subg);
        if let Some(prev) = prev {
            let e = virtual_edge(gv, prev, v, None)?;
            gv[e].xpenalty = gv[e].xpenalty.wrapping_mul(CL_CROSS as i16);
        }
        prev = Some(v);
    }

    // set the counts on virtual edges of the cluster skeleton
    for v in gv.agnodes(subg) {
        let rl = expect_leader(gv, subg, gv[v].rank)?;
        gv[rl].uf_size += 1;
        for e in gv.agoutedges(subg, v) {
            // C adds 1 for every rank the edge crosses, but always to the edge below the tail.
            let span = gv[gv.aghead(e)].rank - gv[gv.agtail(e)].rank;
            if let Some(&down) = gv[rl].out.first().filter(|_| span > 0) {
                gv[down].count = gv[down].count.wrapping_add(span as i16);
            }
        }
    }
    for r in minrank..=maxrank {
        let rl = expect_leader(gv, subg, r)?;
        if gv[rl].uf_size > 1 {
            gv[rl].uf_size -= 1;
        }
    }
    Ok(())
}

pub fn install_cluster(
    gv: &mut Gv,
    g: GraphId,
    n: NodeId,
    pass: i32,
    q: &mut VecDeque<NodeId>,
) -> GvResult<()> {
    let Some(clust) = gv[n].clust else {
        return Ok(());
    };
    if i32::from(gv[clust].installed) == pass + 1 {
        return Ok(());
    }
    let ranks = gv[clust].minrank..=gv[clust].maxrank;
    for r in ranks.clone() {
        let leader = expect_leader(gv, clust, r)?;
        install_in_rank(gv, g, leader)?;
    }
    for r in ranks {
        let leader = expect_leader(gv, clust, r)?;
        enqueue_neighbors(gv, q, leader, pass);
    }
    gv[clust].installed = (pass + 1) as i8;
    Ok(())
}

pub fn mark_lowclusters(gv: &mut Gv, root: GraphId) -> GvResult<()> {
    // first, zap any previous cluster labelings
    for n in gv.agnodes(root) {
        gv[n].clust = None;
        for orig in gv.agoutedges(root, n) {
            for vn in path_vnodes(gv, orig) {
                gv[vn].clust = None;
            }
        }
    }

    // do the recursion
    mark_lowcluster_basic(gv, root)
}

fn mark_lowcluster_basic(gv: &mut Gv, g: GraphId) -> GvResult<()> {
    for clust in gv[g].clust.clone() {
        mark_lowcluster_basic(gv, clust)?;
    }
    // see what belongs to this graph that wasn't already marked
    for n in gv.agnodes(g) {
        gv.poll()?;
        if gv[n].clust.is_none() {
            gv[n].clust = Some(g);
        }
        for orig in gv.agoutedges(g, n) {
            for vn in path_vnodes(gv, orig) {
                if gv[vn].clust.is_none() {
                    gv[vn].clust = Some(g);
                }
            }
        }
    }
    Ok(())
}
