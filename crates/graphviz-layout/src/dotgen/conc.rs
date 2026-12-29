/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, dotgen/conc.c: build edge_t concentrators for parallel edges with a common endpoint.
//! `portcmp` is from dotgen/dotsplines.c.

use super::fastgr::{delete_fast_edge, delete_fast_node, merge_oneway, virtual_edge};
use super::rank::dot_scan_ranks;
use crate::graph::{Gv, GvError, GvResult};
use crate::model::{EdgeId, GraphId, NORMAL, NodeId, Port, VIRTUAL};

/// Which way the edges run that are merged.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Dir {
    Up,
    Down,
}

pub fn portcmp(p0: &Port, p1: &Port) -> i32 {
    if !p1.defined {
        return i32::from(p0.defined);
    }
    if !p0.defined {
        return -1;
    }
    if p0.p.x < p1.p.x {
        return -1;
    }
    if p0.p.x > p1.p.x {
        return 1;
    }
    if p0.p.y < p1.p.y {
        return -1;
    }
    i32::from(p0.p.y > p1.p.y)
}

/// The input edge that `e` stands for.
fn normal_edge(gv: &Gv, mut e: EdgeId) -> Option<EdgeId> {
    while gv[e].edge_type != NORMAL {
        e = gv[e].to_orig?;
    }
    Some(e)
}

fn samedir(gv: &Gv, e: EdgeId, f: EdgeId) -> bool {
    let (Some(e0), Some(f0)) = (normal_edge(gv, e), normal_edge(gv, f)) else {
        return false;
    };
    if gv[e0].conc_opp_flag || gv[f0].conc_opp_flag {
        return false;
    }
    let span = |e| gv[gv.agtail(e)].rank - gv[gv.aghead(e)].rank;
    span(f0).signum() * span(e0).signum() > 0
}

/// `downcandidate` and `upcandidate`
fn is_candidate(gv: &Gv, v: NodeId) -> bool {
    let info = &gv[v];
    info.node_type == VIRTUAL && info.in_.len() == 1 && info.out.len() == 1 && info.label.is_none()
}

/// `bothdowncandidates` and `bothupcandidates`; `u` is a candidate.
fn are_both_candidates(gv: &Gv, u: NodeId, v: NodeId, dir: Dir) -> bool {
    if !is_candidate(gv, v) {
        return false;
    }
    if dir == Dir::Down {
        let (e, f) = (gv[u].in_[0], gv[v].in_[0]);
        return gv.agtail(e) == gv.agtail(f)
            && samedir(gv, e, f)
            && portcmp(&gv[e].tail_port, &gv[f].tail_port) == 0;
    }
    let (e, f) = (gv[u].out[0], gv[v].out[0]);
    gv.aghead(e) == gv.aghead(f)
        && samedir(gv, e, f)
        && portcmp(&gv[e].head_port, &gv[f].head_port) == 0
}

/// Moves the edges of `right` to `left`.
fn merge_into(gv: &mut Gv, left: NodeId, right: NodeId, dir: Dir) -> GvResult<()> {
    if dir == Dir::Down {
        while let Some(&e) = gv[right].out.first() {
            let head = gv.aghead(e);
            let found = gv[left].out.iter().copied().find(|&f| gv.aghead(f) == head);
            let f = match found {
                Some(f) => f,
                None => virtual_edge(gv, left, head, Some(e))?,
            };
            while let Some(&e0) = gv[right].in_.first() {
                merge_oneway(gv, e0, f);
                delete_fast_edge(gv, e0);
            }
            delete_fast_edge(gv, e);
        }
        return Ok(());
    }
    while let Some(&e) = gv[right].in_.first() {
        let tail = gv.agtail(e);
        let found = gv[left].in_.iter().copied().find(|&f| gv.agtail(f) == tail);
        let f = match found {
            Some(f) => f,
            None => virtual_edge(gv, tail, left, Some(e))?,
        };
        while let Some(&e0) = gv[right].out.first() {
            merge_oneway(gv, e0, f);
            delete_fast_edge(gv, e0);
        }
        delete_fast_edge(gv, e);
    }
    Ok(())
}

/// merge all right nodes into the leftmost one
fn mergevirtual(gv: &mut Gv, g: GraphId, r: i32, positions: (i32, i32), dir: Dir) -> GvResult<()> {
    let (lpos, rpos) = positions;
    let Some(left) = gv.rank_v(g, r, lpos) else {
        return Ok(());
    };
    for i in lpos + 1..=rpos {
        if let Some(right) = gv.rank_v(g, r, i) {
            merge_into(gv, left, right, dir)?;
            delete_fast_node(gv, g, right);
        }
    }
    let mut k = lpos + 1;
    for i in rpos + 1..gv[g].rank[r].n {
        let n = gv.rank_v(g, r, i);
        gv.set_rank_v(g, r, k, n);
        if let Some(n) = n {
            gv[n].order = k;
        }
        k += 1;
    }
    gv[g].rank[r].n = k;
    gv.set_rank_v(g, r, k, None);
    Ok(())
}

fn infuse(gv: &mut Gv, g: GraphId, n: NodeId) {
    let r = gv[n].rank as usize;
    let Some(&lead) = gv[g].rankleader.get(r) else {
        return;
    };
    if lead.is_none_or(|lead| gv[lead].order > gv[n].order) {
        gv[g].rankleader[r] = Some(n);
    }
}

/// Whether `n`, a node on a rank of the cluster, belongs to it. `None` ends the search.
fn is_member(gv: &Gv, g: GraphId, n: NodeId) -> Option<bool> {
    if gv[n].node_type == NORMAL {
        return gv.agcontains(g, n).then_some(true);
    }
    let mut e = gv[n].in_.first().copied();
    while let Some(orig) = e.and_then(|e| gv[e].to_orig) {
        e = Some(orig);
    }
    Some(e.is_some_and(|e| gv.agcontains(g, gv.agtail(e)) && gv.agcontains(g, gv.aghead(e))))
}

fn rebuild_vlists(gv: &mut Gv, g: GraphId) -> GvResult<()> {
    gv[g].rankleader.fill(None);
    dot_scan_ranks(gv, g);
    for n in gv.agnodes(g) {
        infuse(gv, g, n);
        for e in gv.agoutedges(g, n) {
            let mut last = e;
            while let Some(virt) = gv[last].to_virt {
                last = virt;
            }
            let mut rep = Some(last);
            while let Some(head) = rep
                .map(|e| gv.aghead(e))
                .filter(|&n| gv[n].rank < gv[gv.aghead(e)].rank)
            {
                infuse(gv, g, head);
                rep = gv[head].out.first().copied();
            }
        }
    }

    let root = gv.dot_root(g);
    for r in gv[g].minrank..=gv[g].maxrank {
        let fail = |why: &str| GvError::Failed(format!("rebuild_vlists: {why} for rank {r}"));
        let lead = super::cluster::rankleader(gv, g, r).ok_or_else(|| fail("lead is null"))?;
        let order = gv[lead].order;
        if gv.rank_v(root, r, order) != Some(lead) {
            return Err(fail("rank lead is not in order"));
        }
        let mut list = gv[root].rank[r].v;
        list.offset += order;
        gv[g].rank[r].v = list;
        let mut maxi = -1;
        for i in 0..gv[g].rank[r].n {
            match gv.rank_v(g, r, i).and_then(|n| is_member(gv, g, n)) {
                Some(true) => maxi = i,
                Some(false) => {}
                None => break,
            }
        }
        if maxi == -1 {
            let message = format!(
                "degenerate concentrated rank {},{r}",
                gv.agnameof_graph(g).as_str()
            );
            gv.warn(message);
        }
        gv[g].rank[r].n = maxi + 1;
    }

    for clust in gv[g].clust.clone() {
        rebuild_vlists(gv, clust)?;
    }
    Ok(())
}

fn merge_rank(gv: &mut Gv, g: GraphId, r: i32, dir: Dir) -> GvResult<()> {
    gv.poll()?;
    let mut leftpos = 0;
    while leftpos < gv[g].rank[r].n {
        if let Some(left) = gv
            .rank_v(g, r, leftpos)
            .filter(|&left| is_candidate(gv, left))
        {
            let mut rightpos = leftpos + 1;
            while rightpos < gv[g].rank[r].n
                && gv
                    .rank_v(g, r, rightpos)
                    .is_some_and(|right| are_both_candidates(gv, left, right, dir))
            {
                rightpos += 1;
            }
            if rightpos - leftpos > 1 {
                mergevirtual(gv, g, r, (leftpos, rightpos - 1), dir)?;
            }
        }
        leftpos += 1;
    }
    Ok(())
}

pub fn dot_concentrate(gv: &mut Gv, g: GraphId) -> GvResult<()> {
    if gv[g].maxrank - gv[g].minrank <= 1 {
        return Ok(());
    }
    // this is the downward looking pass. r is a candidate rank.
    let mut r = 1;
    while gv[g].rank.get(r + 1).is_some_and(|rank| rank.n != 0) {
        merge_rank(gv, g, r, Dir::Down)?;
        r += 1;
    }
    // this is the corresponding upward pass
    while r > 0 {
        merge_rank(gv, g, r, Dir::Up)?;
        r -= 1;
    }
    for clust in gv[g].clust.clone() {
        if let Err(error) = rebuild_vlists(gv, clust) {
            gv.warn("concentrate=true may not work correctly.");
            return Err(error);
        }
    }
    Ok(())
}
