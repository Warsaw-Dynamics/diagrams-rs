/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, dotgen/rank.c.
//!
//! Rank the nodes of a directed graph, subject to user-defined sets of nodes to be kept on the same, min, or max rank. The
//! temporary acyclic fast graph is constructed and ranked by a network-simplex technique. Then ranks are propagated to
//! non-leader nodes and temporary edges are deleted. Leaf nodes and top-level clusters are left collapsed, though. Assigns
//! global minrank and maxrank of graph and all clusters.

use std::ops::RangeInclusive;

use super::acyclic::{acyclic, reverse_edge};
use super::class1::{class1, nonconstraint_edge};
use super::decomp::decompose;
use super::fastgr::virtual_edge;
use crate::graph::{Agdesc, Gv, GvError, GvResult, atof, atoi, scale_clamp};
use crate::model::{
    CLUSTER, EDGE_LABEL, EdgeId, GraphId, LEAFSET, LOCAL, MAXRANK, MINRANK, NEW_RANK, NORMAL,
    NodeId, Point, SAMERANK, SINKRANK, SLACKNODE, SOURCERANK,
};
use crate::ns::{self, Balance, fast_nodes};
use crate::shapes::do_graph_label;

fn cleanup1(gv: &mut Gv, g: GraphId) {
    for c in 0..gv[g].comp.len() {
        gv[g].nlist = gv[g].comp[c];
        let mut prev: Option<NodeId> = None;
        for n in fast_nodes(gv, g).collect::<Vec<_>>() {
            let next = gv[n].next;
            gv[n].in_.clear();
            gv[n].out.clear();
            gv[n].mark = 0;
            // slack nodes exist only in the component lists that we are about to drop
            if gv[n].node_type != SLACKNODE {
                prev = Some(n);
                continue;
            }
            match prev {
                Some(prev) => gv[prev].next = next,
                None => gv[g].nlist = next,
            }
            if let Some(next) = next {
                gv[next].prev = prev;
            }
        }
    }
    for n in gv.agnodes(g) {
        for e in gv.agoutedges(g, n) {
            gv[e].to_virt = None;
        }
    }
    gv[g].comp.clear();
}

/// When there are edge labels, extra ranks are reserved here for the virtual nodes of the labels. This is done by doubling
/// the input edge lengths. The input rank separation is adjusted to compensate.
fn edgelabel_ranks(gv: &mut Gv, g: GraphId) {
    if gv[g].has_labels & EDGE_LABEL == 0 {
        return;
    }
    for n in gv.agnodes(g) {
        for e in gv.agoutedges(g, n) {
            gv[e].minlen = gv[e].minlen.wrapping_mul(2);
        }
    }
    gv[g].ranksep = gv[g].ranksep.wrapping_add(1) / 2;
}

/// Merge the nodes of a min, max, or same rank set.
fn collapse_rankset(gv: &mut Gv, g: GraphId, subg: GraphId, kind: i8) {
    let nodes = gv.agnodes(subg);
    let Some((&u, rest)) = nodes.split_first() else {
        return;
    };
    gv[u].ranktype = kind;
    for &v in rest {
        gv.uf_union(u, v);
        gv[v].ranktype = gv[u].ranktype;
    }
    match kind {
        MINRANK | SOURCERANK => {
            let set = gv[g].minset.map_or(u, |set| gv.uf_union(set, u));
            gv[g].minset = Some(set);
            if kind == SOURCERANK {
                gv[set].ranktype = kind;
            }
        }
        MAXRANK | SINKRANK => {
            let set = gv[g].maxset.map_or(u, |set| gv.uf_union(set, u));
            gv[g].maxset = Some(set);
            if kind == SINKRANK {
                gv[set].ranktype = kind;
            }
        }
        _ => {}
    }
}

/// The value of `rank`; 0 when there is none that dot knows.
fn rankset_kind(gv: &Gv, g: GraphId) -> i8 {
    match gv.agget(g, "rank").map(|rank| rank.as_str()) {
        Some("same") => SAMERANK,
        Some("min") => MINRANK,
        Some("source") => SOURCERANK,
        Some("max") => MAXRANK,
        Some("sink") => SINKRANK,
        _ => 0,
    }
}

fn rank_set_class(gv: &mut Gv, g: GraphId) -> i8 {
    if gv.is_a_cluster(g) {
        return CLUSTER;
    }
    let val = rankset_kind(gv, g);
    gv[g].set_type = val;
    val
}

fn make_new_cluster(gv: &mut Gv, g: GraphId, subg: GraphId) -> GvResult<()> {
    gv[g].clust.push(subg);
    do_graph_label(gv, subg)
}

fn node_induce(gv: &mut Gv, par: GraphId, g: GraphId) {
    // enforce that a node is in at most one cluster at this level. The original does not look at the last cluster.
    let siblings = gv[par]
        .clust
        .split_last()
        .map(|(_, rest)| rest.to_vec())
        .unwrap_or_default();
    for n in gv.agnodes(g) {
        if gv[n].ranktype != 0 {
            gv.agdelnode(g, n);
            continue;
        }
        if siblings.iter().any(|&sibling| gv.agcontains(sibling, n)) {
            gv.agdelnode(g, n);
        }
        gv[n].clust = None;
    }

    let root = gv.dot_root(g);
    for n in gv.agnodes(g) {
        for e in gv.agoutedges(root, n) {
            if gv.agcontains(g, gv.aghead(e)) {
                gv.agsubedge(g, e);
            }
        }
    }
}

pub fn dot_scan_ranks(gv: &mut Gv, g: GraphId) {
    gv[g].minrank = i32::MAX;
    gv[g].maxrank = -1;
    let mut leader: Option<NodeId> = None;
    for n in gv.agnodes(g) {
        let rank = gv[n].rank;
        gv[g].maxrank = gv[g].maxrank.max(rank);
        gv[g].minrank = gv[g].minrank.min(rank);
        if leader.is_none_or(|leader| rank < gv[leader].rank) {
            leader = Some(n);
        }
    }
    gv[g].leader = leader;
}

fn cluster_leader(gv: &mut Gv, clust: GraphId) -> GvResult<()> {
    // find number of ranks and select a leader
    let leader = fast_nodes(gv, clust)
        .filter(|&n| gv[n].rank == 0 && gv[n].node_type == NORMAL)
        .last();
    let Some(leader) = leader else {
        let name = gv.agnameof_graph(clust).as_str();
        return Err(GvError::Failed(format!(
            "cluster {name} has no node on its first rank"
        )));
    };
    gv[clust].leader = Some(leader);

    for n in gv.agnodes(clust) {
        gv.uf_union(n, leader);
        gv[n].ranktype = CLUSTER;
    }
    Ok(())
}

/// A cluster is collapsed in three steps.
/// 1) The nodes of the cluster are ranked locally.
/// 2) The cluster is collapsed into one node on the least rank.
/// 3) In class1(), any inter-cluster edges are converted using the "virtual node + 2 edges" trick.
fn collapse_cluster(gv: &mut Gv, g: GraphId, subg: GraphId) -> GvResult<()> {
    if gv[subg].parent.is_some() {
        return Ok(());
    }
    gv.poll()?;
    gv[subg].parent = Some(g);
    node_induce(gv, g, subg);
    if gv.agfstnode(subg).is_none() {
        return Ok(());
    }
    make_new_cluster(gv, g, subg)?;
    if gv.cl_type == LOCAL {
        dot1_rank(gv, subg)?;
        return cluster_leader(gv, subg);
    }
    dot_scan_ranks(gv, subg);
    Ok(())
}

/// Execute union commands for "same rank" subgraphs and clusters.
fn collapse_sets(gv: &mut Gv, rg: GraphId, g: GraphId) -> GvResult<()> {
    for subg in gv.agsubgs(g).to_vec() {
        match rank_set_class(gv, subg) {
            0 => collapse_sets(gv, rg, subg)?,
            CLUSTER if gv.cl_type == LOCAL => collapse_cluster(gv, rg, subg)?,
            c => collapse_rankset(gv, rg, subg, c),
        }
    }
    Ok(())
}

fn find_clusters(gv: &mut Gv, g: GraphId) -> GvResult<()> {
    for subg in gv.agsubgs(gv.dot_root(g)).to_vec() {
        // The original never stores CLUSTER in GD_set_type, so clusterrank=global finds none here.
        if gv[subg].set_type == CLUSTER {
            collapse_cluster(gv, g, subg)?;
        }
    }
    Ok(())
}

fn set_minmax(gv: &mut Gv, g: GraphId) {
    let offset = gv[g].leader.map_or(0, |leader| gv[leader].rank);
    gv[g].minrank += offset;
    gv[g].maxrank += offset;
    for clust in gv[g].clust.clone() {
        set_minmax(gv, clust);
    }
}

/// To ensure that min and max rank nodes always have the intended rank assignment, reverse any incompatible edges.
fn minmax_edges(gv: &mut Gv, g: GraphId) -> GvResult<Point> {
    let mut slen = Point::default();
    gv[g].minset = gv[g].minset.map(|set| gv.uf_find(set));
    gv[g].maxset = gv[g].maxset.map(|set| gv.uf_find(set));

    if let Some(n) = gv[g].maxset {
        slen.y = i32::from(gv[n].ranktype == SINKRANK);
        while let Some(&e) = gv[n].out.first() {
            reverse_edge(gv, e)?;
        }
    }
    if let Some(n) = gv[g].minset {
        slen.x = i32::from(gv[n].ranktype == SOURCERANK);
        while let Some(&e) = gv[n].in_.first() {
            reverse_edge(gv, e)?;
        }
    }
    Ok(slen)
}

/// Whether it added edges.
fn minmax_edges2(gv: &mut Gv, g: GraphId, slen: Point) -> GvResult<bool> {
    let (minset, maxset) = (gv[g].minset, gv[g].maxset);
    let mut has_added = false;
    if minset.is_none() && maxset.is_none() {
        return Ok(false);
    }
    for n in gv.agnodes(g) {
        if n != gv.uf_find(n) {
            continue;
        }
        if let Some(maxset) = maxset.filter(|&set| gv[n].out.is_empty() && n != set) {
            let e = virtual_edge(gv, n, maxset, None)?;
            gv[e].minlen = slen.y;
            gv[e].weight = 0;
            has_added = true;
        }
        if let Some(minset) = minset.filter(|&set| gv[n].in_.is_empty() && n != set) {
            let e = virtual_edge(gv, minset, n, None)?;
            gv[e].minlen = slen.x;
            gv[e].weight = 0;
            has_added = true;
        }
    }
    Ok(has_added)
}

/// The iterations that the attribute `name` allows the network simplex.
pub fn iteration_limit(gv: &Gv, g: GraphId, name: &str) -> i32 {
    gv.agget(g, name)
        .map_or(i32::MAX, |s| scale_clamp(gv.agnnodes(g) as i32, atof(s)))
}

/// Run the network simplex algorithm on each component.
fn rank1(gv: &mut Gv, g: GraphId) -> GvResult<()> {
    let maxiter = iteration_limit(gv, g, "nslimit1");
    let balance = if gv[g].n_cluster() == 0 {
        Balance::TopBottom
    } else {
        Balance::None
    };
    for c in 0..gv[g].comp.len() {
        gv[g].nlist = gv[g].comp[c];
        ns::rank(gv, g, balance, maxiter)?;
    }
    Ok(())
}

/// Assigns ranks of non-leader nodes. Expands same, min, max rank sets. Leaf sets and clusters remain merged. Sets minrank
/// and maxrank appropriately.
fn expand_ranksets(gv: &mut Gv, g: GraphId) -> GvResult<()> {
    let nodes = gv.agnodes(g);
    if nodes.is_empty() {
        gv[g].minrank = 0;
        gv[g].maxrank = 0;
        return Ok(());
    }
    gv[g].minrank = i32::MAX;
    gv[g].maxrank = -1;
    for n in nodes {
        let leader = gv.uf_find(n);
        // The following works because ND_rank(n) == 0 if n is not in a cluster, and ND_rank(n) = the local rank offset if n
        // is in a cluster.
        if leader != n {
            gv[n].rank = gv[n].rank.wrapping_add(gv[leader].rank);
        }
        gv[g].maxrank = gv[g].maxrank.max(gv[n].rank);
        gv[g].minrank = gv[g].minrank.min(gv[n].rank);
        if gv[n].ranktype != 0 && gv[n].ranktype != LEAFSET {
            gv.uf_singleton(n);
        }
    }
    if g != gv.dot_root(g) {
        return Ok(());
    }
    if gv.cl_type != LOCAL {
        return find_clusters(gv, g);
    }
    for clust in gv[g].clust.clone() {
        set_minmax(gv, clust);
    }
    Ok(())
}

fn dot1_rank(gv: &mut Gv, g: GraphId) -> GvResult<()> {
    edgelabel_ranks(gv, g);

    collapse_sets(gv, g, g)?;
    class1(gv, g)?;
    let p = minmax_edges(gv, g)?;
    decompose(gv, g, 0);
    acyclic(gv, g)?;
    if minmax_edges2(gv, g, p)? {
        decompose(gv, g, 0);
    }

    rank1(gv, g)?;

    expand_ranksets(gv, g)?;
    cleanup1(gv, g);
    Ok(())
}

pub fn dot_rank(gv: &mut Gv, g: GraphId) -> GvResult<()> {
    if gv.bool_attr(g, "newrank") {
        gv[g].flags |= NEW_RANK;
        dot2_rank(gv, g)?;
    } else {
        dot1_rank(gv, g)?;
    }
    check_ranks(gv, g)
}

/// The phases after this one have arrays with an entry for every rank.
fn check_ranks(gv: &Gv, g: GraphId) -> GvResult<()> {
    let too_far = |rank: i32| !(-ns::MAX_RANKS..ns::MAX_RANKS).contains(&rank);
    match gv.agnodes(g).into_iter().find(|&n| too_far(gv[n].rank)) {
        Some(n) => Err(GvError::Limit(format!(
            "node {} has rank {}",
            gv.agnameof(n).as_str(),
            gv[n].rank
        ))),
        None => Ok(()),
    }
}

/* new ranking code: Allows more constraints. Copy of level.c in dotgen2 */

const BACKWARD_PENALTY: i32 = 1000;
const STRONG_CLUSTER_WEIGHT: i32 = 1000;
const ROOT: &str = "\u{7f}root";
const TOPNODE: &str = "\u{7f}top";
const BOTNODE: &str = "\u{7f}bot";

/// The graph of constraints `Xg` and the last node put into its list (`Last_node`).
struct Constraints {
    xg: GraphId,
    last_node: Option<NodeId>,
}

fn set_parent(gv: &mut Gv, g: GraphId, p: GraphId) -> GvResult<()> {
    gv[g].parent = Some(p);
    make_new_cluster(gv, p, g)?;
    node_induce(gv, p, g);
    Ok(())
}

fn is_a_strong_cluster(gv: &Gv, g: Option<GraphId>) -> bool {
    g.is_some_and(|g| gv.bool_attr(g, "compact"))
}

fn find(gv: &mut Gv, n: NodeId) -> NodeId {
    let mut set = n;
    while let Some(next) = gv[set].set.filter(|&next| next != set) {
        set = next;
    }
    gv[set].set = Some(set);
    let mut member = n;
    while member != set {
        let next = gv[member].set.unwrap_or(set);
        gv[member].set = Some(set);
        member = next;
    }
    set
}

fn union_one(gv: &mut Gv, leader: NodeId, n: Option<NodeId>) -> NodeId {
    let Some(n) = n else { return leader };
    let set = find(gv, n);
    let joined = find(gv, leader);
    gv[set].set = Some(joined);
    joined
}

fn union_all(gv: &mut Gv, g: GraphId) -> Option<NodeId> {
    let nodes = gv.agnodes(g);
    let (&first, rest) = nodes.split_first()?;
    let leader = find(gv, first);
    for &n in rest {
        union_one(gv, leader, Some(n));
    }
    Some(leader)
}

fn compile_samerank(gv: &mut Gv, ug: GraphId, parent_clust: Option<GraphId>) -> GvResult<()> {
    if gv.agfstnode(ug).is_none() {
        return Ok(());
    }
    gv.poll()?;
    let is_cluster = gv.is_a_cluster(ug);
    if is_cluster {
        gv[ug].level = parent_clust.map_or(0, |parent| gv[parent].level + 1);
        if let Some(parent) = parent_clust {
            set_parent(gv, ug, parent)?;
        }
    }
    // cluster that contains the rankset
    let clust = if is_cluster { Some(ug) } else { parent_clust };

    // process subgraphs of this subgraph
    for s in gv.agsubgs(ug).to_vec() {
        compile_samerank(gv, s, clust)?;
    }

    // process this subgraph as a cluster
    if is_cluster {
        for n in gv.agnodes(ug) {
            if gv[n].clust.is_none() {
                gv[n].clust = Some(ug);
            }
        }
    }

    // process this subgraph as a rankset
    let kind = rankset_kind(gv, ug);
    if let Some(leader) = if kind == 0 { None } else { union_all(gv, ug) } {
        match (kind, clust) {
            (SOURCERANK | MINRANK, Some(clust)) => {
                gv[clust].minrep = Some(union_one(gv, leader, gv[clust].minrep));
            }
            (SINKRANK | MAXRANK, Some(clust)) => {
                gv[clust].maxrep = Some(union_one(gv, leader, gv[clust].maxrep));
            }
            _ => {}
        }
    }

    // a cluster may become degenerate
    if is_cluster && gv[ug].minrep.is_some() && gv[ug].minrep == gv[ug].maxrep {
        let up = union_all(gv, ug);
        gv[ug].minrep = up;
        gv[ug].maxrep = up;
    }
    Ok(())
}

fn dot_lca(gv: &Gv, c0: Option<GraphId>, c1: Option<GraphId>) -> Option<GraphId> {
    let (mut c0, mut c1) = (c0?, c1?);
    while c0 != c1 {
        if gv[c0].level >= gv[c1].level {
            c0 = gv[c0].parent?;
        } else {
            c1 = gv[c1].parent?;
        }
    }
    Some(c0)
}

fn is_internal_to_cluster(gv: &Gv, e: EdgeId) -> bool {
    let ct = gv[gv.agtail(e)].clust;
    let ch = gv[gv.aghead(e)].clust;
    if ct == ch {
        return true;
    }
    let par = dot_lca(gv, ct, ch);
    par == ct || par == ch
}

fn make_x_node(gv: &mut Gv, x: &mut Constraints, name: &str) -> GvResult<NodeId> {
    let n = gv.agnode(x.xg, Some(name))?;
    gv[n].in_.clear();
    gv[n].out.clear();
    gv[n].prev = x.last_node;
    match x.last_node {
        Some(last) => gv[last].next = Some(n),
        None => gv[x.xg].nlist = Some(n),
    }
    x.last_node = Some(n);
    gv[n].next = None;
    Ok(n)
}

fn compile_nodes(gv: &mut Gv, g: GraphId, x: &mut Constraints) -> GvResult<()> {
    // build variables
    x.last_node = None;
    let nodes = gv.agnodes(g);
    for &n in &nodes {
        if find(gv, n) == n {
            let name = gv.agnameof(n).clone();
            gv[n].rep = Some(make_x_node(gv, x, &name)?);
        }
    }
    for n in nodes {
        if gv[n].rep.is_none() {
            let set = find(gv, n);
            gv[n].rep = gv[set].rep;
        }
    }
    Ok(())
}

fn merge(gv: &mut Gv, e: EdgeId, minlen: i32, weight: i32) {
    let info = &mut gv[e];
    info.minlen = info.minlen.max(minlen);
    info.weight = info.weight.wrapping_add(weight);
}

fn strong(gv: &mut Gv, g: GraphId, ends: (NodeId, NodeId), orig: EdgeId) -> GvResult<()> {
    let (t, h) = ends;
    let known = gv.agfindedge(g, t, h).or_else(|| gv.agfindedge(g, h, t));
    let e = match known {
        Some(e) => Some(e),
        None => gv.agedge(g, t, h, None)?,
    };
    match e {
        Some(e) => merge(gv, e, gv[orig].minlen, gv[orig].weight),
        None => {
            let (t, h) = (gv.agnameof(t).as_str(), gv.agnameof(h).as_str());
            gv.warn(format!(
                "ranking: failure to create strong constraint edge between nodes {t} and {h}"
            ));
        }
    }
    Ok(())
}

fn weak(gv: &mut Gv, x: &mut Constraints, ends: (NodeId, NodeId), orig: EdgeId) -> GvResult<()> {
    let (t, h) = ends;
    let g = x.xg;
    // merge with existing weak edge (e,f)
    let has_weak_edge = gv.aginedges(g, t).into_iter().any(|e| {
        gv.agfstout(g, gv.agtail(e))
            .is_some_and(|f| gv.aghead(f) == h)
    });
    if has_weak_edge {
        return Ok(());
    }
    let name = format!("_weak_{}", gv.weak_id);
    gv.weak_id += 1;
    let v = make_x_node(gv, x, &name)?;
    if let Some(e) = gv.agedge(g, v, t, None)? {
        merge(gv, e, 0, gv[orig].weight.wrapping_mul(BACKWARD_PENALTY));
    }
    if let Some(f) = gv.agedge(g, v, h, None)? {
        merge(gv, f, gv[orig].minlen, gv[orig].weight);
    }
    Ok(())
}

fn expect_rep(gv: &Gv, n: NodeId) -> GvResult<NodeId> {
    gv[n].rep.ok_or_else(|| {
        GvError::Failed(format!(
            "node {} has no representative",
            gv.agnameof(n).as_str()
        ))
    })
}

/// `ND_rep(find(n))`
fn rep_of_set(gv: &mut Gv, n: NodeId) -> GvResult<NodeId> {
    let set = find(gv, n);
    expect_rep(gv, set)
}

fn compile_edges(gv: &mut Gv, ug: GraphId, x: &mut Constraints) -> GvResult<()> {
    // build edge constraints
    for n in gv.agnodes(ug) {
        gv.poll()?;
        let mut xt = expect_rep(gv, n)?;
        for e in gv.agoutedges(ug, n) {
            if nonconstraint_edge(gv, e) {
                continue;
            }
            let (tail, head) = (gv.agtail(e), gv.aghead(e));
            let xh = rep_of_set(gv, head)?;
            if xt == xh {
                continue;
            }
            let (tc, hc) = (gv[tail].clust, gv[head].clust);
            if is_internal_to_cluster(gv, e) {
                // determine if graph requires reversed edge
                let (tail_set, head_set) = (find(gv, tail), find(gv, head));
                let is_reversed = tc.is_some_and(|tc| gv[tc].maxrep == Some(tail_set))
                    || hc.is_some_and(|hc| gv[hc].minrep == Some(head_set));
                if is_reversed {
                    strong(gv, x.xg, (xh, xt), e)?;
                    // C swaps the variable of the outer loop, so the next edges of n start at the other node.
                    xt = xh;
                } else {
                    strong(gv, x.xg, (xt, xh), e)?;
                }
            } else if is_a_strong_cluster(gv, tc) || is_a_strong_cluster(gv, hc) {
                weak(gv, x, (xt, xh), e)?;
            } else {
                strong(gv, x.xg, (xt, xh), e)?;
            }
        }
    }
    Ok(())
}

fn compile_clusters(
    gv: &mut Gv,
    g: GraphId,
    x: &mut Constraints,
    mut top: Option<NodeId>,
    mut bot: Option<NodeId>,
) -> GvResult<()> {
    if gv.is_a_cluster(g) && is_a_strong_cluster(gv, Some(g)) {
        for n in gv.agnodes(g) {
            if gv.agfstin(g, n).is_none() {
                let rep = rep_of_set(gv, n)?;
                let node = match top {
                    Some(top) => top,
                    None => make_x_node(gv, x, TOPNODE)?,
                };
                top = Some(node);
                gv.agedge(x.xg, node, rep, None)?;
            }
            if gv.agfstout(g, n).is_none() {
                let rep = rep_of_set(gv, n)?;
                let node = match bot {
                    Some(bot) => bot,
                    None => make_x_node(gv, x, BOTNODE)?,
                };
                bot = Some(node);
                gv.agedge(x.xg, rep, node, None)?;
            }
        }
        if let (Some(top), Some(bot)) = (top, bot)
            && let Some(e) = gv.agedge(x.xg, top, bot, None)?
        {
            merge(gv, e, 0, STRONG_CLUSTER_WEIGHT);
        }
    }
    for sub in gv.agsubgs(g).to_vec() {
        compile_clusters(gv, sub, x, top, bot)?;
    }
    Ok(())
}

fn reverse_edge2(gv: &mut Gv, g: GraphId, e: EdgeId) -> GvResult<()> {
    let (tail, head) = (gv.agtail(e), gv.aghead(e));
    let rev = match gv.agfindedge(g, head, tail) {
        Some(rev) => Some(rev),
        None => gv.agedge(g, head, tail, None)?,
    };
    if let Some(rev) = rev {
        merge(gv, rev, gv[e].minlen, gv[e].weight);
    }
    gv.agdeledge(g, e);
    Ok(())
}

fn dfs(gv: &mut Gv, g: GraphId, v: NodeId) -> GvResult<()> {
    if gv[v].mark != 0 {
        return Ok(());
    }
    gv[v].mark = 1;
    gv[v].onstack = true;
    // Each entry has the next edge to look at, chosen before the edge in front of it is followed.
    let mut stack = vec![(v, gv.agfstout(g, v))];
    while let Some((v, next)) = stack.last_mut() {
        let Some(e) = *next else {
            gv[*v].onstack = false;
            stack.pop();
            continue;
        };
        *next = gv.agnxtout(g, e);
        let w = gv.aghead(e);
        if gv[w].onstack {
            reverse_edge2(gv, g, e)?;
        } else if gv[w].mark == 0 {
            gv[w].mark = 1;
            gv[w].onstack = true;
            stack.push((w, gv.agfstout(g, w)));
        }
    }
    Ok(())
}

fn break_cycles(gv: &mut Gv, g: GraphId) -> GvResult<()> {
    let nodes = gv.agnodes(g);
    for &n in &nodes {
        gv[n].mark = 0;
        gv[n].onstack = false;
    }
    for n in nodes {
        dfs(gv, g, n)?;
    }
    Ok(())
}

/// What `setMinMax` does with the graph it starts from.
#[derive(Clone, Copy, PartialEq, Eq)]
enum RootBounds {
    Keep,
    Compute,
}

/// This will only be called with the root graph or a cluster which are guaranteed to contain nodes. Thus, leader will be
/// set.
fn set_min_max(gv: &mut Gv, g: GraphId, root: RootBounds) {
    // Do child clusters
    for clust in gv[g].clust.clone() {
        set_min_max(gv, clust, RootBounds::Keep);
    }
    // root graph
    if gv[g].parent.is_none() && root == RootBounds::Keep {
        return;
    }
    let mut leader = None;
    let (mut minrank, mut maxrank) = (i32::MAX, -1);
    for n in gv.agnodes(g) {
        let v = gv[n].rank;
        maxrank = maxrank.max(v);
        if minrank > v {
            minrank = v;
            leader = Some(n);
        }
    }
    let info = &mut gv[g];
    info.minrank = minrank;
    info.maxrank = maxrank;
    info.leader = leader;
}

fn rank_bounds(gv: &Gv, nodes: &[NodeId]) -> RangeInclusive<i32> {
    let ranks = nodes.iter().map(|&n| gv[n].rank);
    let maxrank = ranks.clone().fold(-1, i32::max);
    ranks.fold(i32::MAX, i32::min)..=maxrank
}

/// Store node rank information in original graph. Set rank bounds in graph and clusters. Free added data structures.
///
/// rank2 is called with balance=1, which ensures that minrank=0
fn readout_levels(gv: &mut Gv, g: GraphId, ncc: usize) -> GvResult<()> {
    let nodes = gv.agnodes(g);
    let mut minrk = vec![i32::MAX; ncc + 1];
    for &n in &nodes {
        let xn = rep_of_set(gv, n)?;
        gv[n].rank = gv[xn].rank;
        if ncc > 1 {
            gv[n].hops = gv[xn].hops;
            let low = &mut minrk[gv[n].hops as usize];
            *low = (*low).min(gv[n].rank);
        }
    }
    let bounds = rank_bounds(gv, &nodes);
    gv[g].minrank = *bounds.start();
    gv[g].maxrank = *bounds.end();
    let mut do_root = RootBounds::Keep;
    if ncc > 1 {
        for &n in &nodes {
            gv[n].rank -= minrk[gv[n].hops as usize];
        }
        // Non-uniform shifting, so recompute maxrank/minrank of root graph
        do_root = RootBounds::Compute;
    } else if gv[g].minrank > 0 {
        // should never happen
        let delta = gv[g].minrank;
        for &n in &nodes {
            gv[n].rank -= delta;
        }
        gv[g].minrank -= delta;
        gv[g].maxrank -= delta;
    }

    set_min_max(gv, g, do_root);
    for n in nodes {
        gv[n].alg = None;
    }
    Ok(())
}

/// Numbers the connected components from 1 in `ND_comp`, which is `ND_hops`, and connects them. Gives their count.
fn connect_components(gv: &mut Gv, x: &mut Constraints) -> GvResult<usize> {
    let g = x.xg;
    let nodes = gv.agnodes(g);
    for &n in &nodes {
        gv[n].hops = 0;
    }
    let mut cc = 0;
    for &n in &nodes {
        if gv[n].hops != 0 {
            continue;
        }
        cc += 1;
        gv[n].hops = cc;
        let mut todo = vec![n];
        while let Some(n) = todo.pop() {
            let heads = gv.agoutedges(g, n).into_iter().map(|e| gv.aghead(e));
            let tails = gv.aginedges(g, n).into_iter().map(|e| gv.agtail(e));
            for other in heads.chain(tails).collect::<Vec<_>>() {
                if gv[other].hops == 0 {
                    gv[other].hops = cc;
                    todo.push(other);
                }
            }
        }
    }
    if cc > 1 {
        let root = make_x_node(gv, x, ROOT)?;
        let mut ncc = 1;
        for n in nodes {
            if gv[n].hops == ncc {
                gv.agedge(g, root, n, None)?;
                ncc += 1;
            }
        }
    }
    Ok(cc as usize)
}

fn add_fast_edges(gv: &mut Gv, g: GraphId) {
    for n in gv.agnodes(g) {
        for e in gv.agoutedges(g, n) {
            super::fastgr::fast_edge(gv, e);
        }
    }
}

fn dot2_rank(gv: &mut Gv, g: GraphId) -> GvResult<()> {
    let xg = gv.agopen("level assignment constraints", Agdesc::STRICT_DIRECTED)?;
    let mut x = Constraints {
        xg,
        last_node: None,
    };

    edgelabel_ranks(gv, g);
    let maxiter = iteration_limit(gv, g, "nslimit1");

    compile_samerank(gv, g, None)?;
    compile_nodes(gv, g, &mut x)?;
    compile_edges(gv, g, &mut x)?;
    compile_clusters(gv, g, &mut x, None, None)?;
    break_cycles(gv, xg)?;
    let ncc = connect_components(gv, &mut x)?;
    add_fast_edges(gv, xg);

    let ssize = gv.agget(g, "searchsize").map_or(-1, atoi);
    ns::rank2(gv, xg, Balance::TopBottom, maxiter, ssize)?;
    readout_levels(gv, g, ncc)?;
    gv.agclose(xg);
    Ok(())
}
