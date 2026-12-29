/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, dotgen/class2.c: classify edges for mincross/nodepos/splines, using given ranks.

use super::cluster::{build_skeleton, mark_clusters};
use super::fastgr::{
    add_counts, fast_node, find_fast_edge, flat_edge, merge_oneway, other_edge, virtual_edge,
    virtual_node,
};
use super::mincross::virtual_weight;
use super::position::ports_eq;
use crate::graph::{Gv, GvResult};
use crate::model::{CLUSTER, CLUSTER_EDGE, EdgeId, GraphId, IGNORED, NodeId};

fn label_vnode(gv: &mut Gv, g: GraphId, orig: EdgeId) -> GvResult<NodeId> {
    let root = gv.agroot(g);
    let label = gv[orig].label;
    let v = virtual_node(gv, g)?;
    gv[v].label = label;
    gv[v].lw = f64::from(gv[root].nodesep);
    if let Some(label) = label.filter(|_| !gv[orig].label_ontop) {
        let dimen = gv[label].dimen;
        let dimen = if gv[root].flip() {
            dimen.exch_xy()
        } else {
            dimen
        };
        gv[v].ht = dimen.y;
        gv[v].rw = dimen.x;
    }
    Ok(v)
}

fn incr_width(gv: &mut Gv, g: GraphId, v: NodeId) {
    let width = f64::from(gv[g].nodesep / 2);
    gv[v].lw += width;
    gv[v].rw += width;
}

fn plain_vnode(gv: &mut Gv, g: GraphId) -> GvResult<NodeId> {
    let v = virtual_node(gv, g)?;
    incr_width(gv, g, v);
    Ok(v)
}

fn leader_of(gv: &mut Gv, v: NodeId) -> NodeId {
    if gv[v].ranktype != CLUSTER {
        return gv.uf_find(v);
    }
    let rank = gv[v].rank as usize;
    let leader = gv[v]
        .clust
        .and_then(|clust| gv[clust].rankleader.get(rank).copied().flatten());
    leader.unwrap_or(v)
}

/// create chain of dummy nodes for edge orig
fn make_chain(gv: &mut Gv, g: GraphId, from: NodeId, to: NodeId, orig: EdgeId) -> GvResult<()> {
    let (first, last) = (gv[from].rank, gv[to].rank);
    let label_rank = if gv[orig].label.is_some() {
        (first + last) / 2
    } else {
        -1
    };
    let mut u = from;
    for r in first + 1..=last {
        let v = if r == last {
            to
        } else {
            let v = if r == label_rank {
                label_vnode(gv, g, orig)?
            } else {
                plain_vnode(gv, g)?
            };
            gv[v].rank = r;
            v
        };
        let e = virtual_edge(gv, u, v, Some(orig))?;
        virtual_weight(gv, e)?;
        u = v;
    }
    Ok(())
}

fn interclrep(gv: &mut Gv, g: GraphId, e: EdgeId) -> GvResult<()> {
    let mut t = leader_of(gv, gv.agtail(e));
    let mut h = leader_of(gv, gv.aghead(e));
    if gv[t].rank > gv[h].rank {
        std::mem::swap(&mut t, &mut h);
    }
    // ignore intra-cluster edges at this point
    if gv[t].clust == gv[h].clust {
        return Ok(());
    }
    if let Some(ve) = find_fast_edge(gv, t, h) {
        merge_chain(gv, g, e, ve, UpdateCount::Yes);
        return Ok(());
    }
    if gv[t].rank == gv[h].rank {
        return Ok(());
    }
    make_chain(gv, g, t, h, e)?;

    // mark as cluster edge
    let mut next = gv[e].to_virt;
    while let Some(ve) = next.filter(|&ve| gv[gv.aghead(ve)].rank <= gv[h].rank) {
        gv[ve].edge_type = CLUSTER_EDGE;
        next = gv[gv.aghead(ve)].out.first().copied();
    }
    Ok(())
}

fn is_cluster_edge(gv: &Gv, e: EdgeId) -> bool {
    gv[gv.agtail(e)].ranktype == CLUSTER || gv[gv.aghead(e)].ranktype == CLUSTER
}

/// Whether `merge_chain` adds to `ED_count`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum UpdateCount {
    No,
    Yes,
}

pub fn merge_chain(gv: &mut Gv, g: GraphId, e: EdgeId, f: EdgeId, update_count: UpdateCount) {
    let lastrank = gv[gv.agtail(e)].rank.max(gv[gv.aghead(e)].rank);
    gv[e].to_virt = Some(f);
    let mut next = Some(f);
    while let Some(rep) = next {
        // interclust multi-edges are not counted now
        let count = gv[rep].count;
        add_counts(gv, e, rep);
        if update_count == UpdateCount::No {
            gv[rep].count = count;
        }
        let head = gv.aghead(rep);
        if gv[head].rank == lastrank {
            break;
        }
        incr_width(gv, g, head);
        next = gv[head].out.first().copied();
    }
}

pub fn mergeable(gv: &Gv, e: Option<EdgeId>, f: EdgeId) -> bool {
    e.is_some_and(|e| {
        gv.agtail(e) == gv.agtail(f)
            && gv.aghead(e) == gv.aghead(f)
            && gv[e].label == gv[f].label
            && ports_eq(gv, e, f)
    })
}

fn is_unlabeled_twin(gv: &Gv, e: EdgeId, f: EdgeId) -> bool {
    gv[e].label.is_none() && gv[f].label.is_none() && ports_eq(gv, e, f)
}

/// Merges the backward edge `e` with a forward edge between the same nodes. False when there is none that fits.
fn merge_with_opposite(gv: &mut Gv, g: GraphId, e: EdgeId) -> GvResult<bool> {
    let (tail, head) = (gv.agtail(e), gv.aghead(e));
    // avoid when opp==e in undirected graph
    for opp in gv.agoutedges(g, head) {
        if gv.aghead(opp) != tail || gv.aghead(opp) == head || gv[opp].edge_type == IGNORED {
            continue;
        }
        // shadows a forward edge
        if gv[opp].to_virt.is_none() {
            make_chain(gv, g, gv.agtail(opp), gv.aghead(opp), opp)?;
        }
        if !is_unlabeled_twin(gv, e, opp) {
            continue;
        }
        if gv.concentrate {
            gv[e].edge_type = IGNORED;
            gv[opp].conc_opp_flag = true;
        } else {
            other_edge(gv, e);
            if let Some(chain) = gv[opp].to_virt {
                merge_chain(gv, g, e, chain, UpdateCount::Yes);
            }
        }
        return Ok(true);
    }
    Ok(false)
}

/// Classifies one edge that has no virtual edge yet. Gives the edge that following ones are compared with.
fn classify(gv: &mut Gv, g: GraphId, prev: Option<EdgeId>, e: EdgeId) -> GvResult<Option<EdgeId>> {
    let (tail, head) = (gv.agtail(e), gv.aghead(e));
    let (tail_rank, head_rank) = (gv[tail].rank, gv[head].rank);

    // edges involving sub-clusters of g
    if is_cluster_edge(gv, e) {
        // following is new cluster multi-edge code
        if let Some(twin) = prev.filter(|_| mergeable(gv, prev, e)) {
            if let Some(chain) = gv[twin].to_virt {
                merge_chain(gv, g, e, chain, UpdateCount::No);
                other_edge(gv, e);
            } else if tail_rank == head_rank {
                merge_oneway(gv, e, twin);
                other_edge(gv, e);
            }
            // else is an intra-cluster edge
            return Ok(prev);
        }
        interclrep(gv, g, e)?;
        return Ok(Some(e));
    }
    // merge multi-edges
    if let Some(twin) = prev.filter(|&prev| tail == gv.agtail(prev) && head == gv.aghead(prev)) {
        if tail_rank == head_rank {
            merge_oneway(gv, e, twin);
            other_edge(gv, e);
            return Ok(prev);
        }
        if is_unlabeled_twin(gv, e, twin) {
            if gv.concentrate {
                gv[e].edge_type = IGNORED;
            } else {
                if let Some(chain) = gv[twin].to_virt {
                    merge_chain(gv, g, e, chain, UpdateCount::Yes);
                }
                other_edge(gv, e);
            }
            return Ok(prev);
        }
        // parallel edges with different labels fall through here
    }
    // self edges
    if tail == head {
        other_edge(gv, e);
        return Ok(Some(e));
    }
    // non-leader leaf nodes
    if tail != gv.uf_find(tail) || head != gv.uf_find(head) {
        // FIX need to merge stuff
        return Ok(prev);
    }
    // flat edges
    if tail_rank == head_rank {
        flat_edge(gv, g, e);
        return Ok(Some(e));
    }
    // forward edges
    if head_rank > tail_rank {
        make_chain(gv, g, tail, head, e)?;
        return Ok(Some(e));
    }
    // backward edges
    if merge_with_opposite(gv, g, e)? {
        return Ok(prev);
    }
    make_chain(gv, g, head, tail, e)?;
    Ok(Some(e))
}

pub fn class2(gv: &mut Gv, g: GraphId) -> GvResult<()> {
    gv[g].nlist = None;

    mark_clusters(gv, g);
    for c in 0..gv[g].n_cluster() {
        build_skeleton(gv, g, gv[g].clust[c])?;
    }
    let nodes = gv.agnodes(g);
    for &n in &nodes {
        for e in gv.agoutedges(g, n) {
            for end in [gv.aghead(e), gv.agtail(e)] {
                if gv[end].weight_class <= 2 {
                    gv[end].weight_class += 1;
                }
            }
        }
    }

    for &n in &nodes {
        gv.poll()?;
        if gv[n].clust.is_none() && n == gv.uf_find(n) {
            fast_node(gv, g, n);
        }
        let mut prev = None;
        for e in gv.agoutedges(g, n) {
            prev = if gv[e].to_virt.is_some() {
                Some(e)
            } else {
                classify(gv, g, prev, e)?
            };
        }
    }
    // since decompose() is not called on subgraphs
    if g != gv.dot_root(g) {
        gv[g].comp = vec![gv[g].nlist];
    }
    Ok(())
}
