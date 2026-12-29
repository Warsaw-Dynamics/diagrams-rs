/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, dotgen/fastgr.c: operations on the fast internal graph.

use crate::graph::list::{safe_list_append, zapinlist};
use crate::graph::{Gv, GvResult};
use crate::model::{EdgeId, GraphId, NodeId, VIRTUAL};

fn ffe(gv: &Gv, u: NodeId, u_list: &[EdgeId], v: NodeId, v_list: &[EdgeId]) -> Option<EdgeId> {
    if u_list.is_empty() || v_list.is_empty() {
        return None;
    }
    if u_list.len() < v_list.len() {
        return u_list.iter().copied().find(|&e| gv.aghead(e) == v);
    }
    v_list.iter().copied().find(|&e| gv.agtail(e) == u)
}

pub fn find_fast_edge(gv: &Gv, u: NodeId, v: NodeId) -> Option<EdgeId> {
    ffe(gv, u, &gv[u].out, v, &gv[v].in_)
}

pub fn find_flat_edge(gv: &Gv, u: NodeId, v: NodeId) -> Option<EdgeId> {
    ffe(gv, u, &gv[u].flat_out, v, &gv[v].flat_in)
}

pub fn fast_edge(gv: &mut Gv, e: EdgeId) {
    let (tail, head) = (gv.agtail(e), gv.aghead(e));
    gv[tail].out.push(e);
    gv[head].in_.push(e);
}

/// disconnects e from graph
pub fn delete_fast_edge(gv: &mut Gv, e: EdgeId) {
    let (tail, head) = (gv.agtail(e), gv.aghead(e));
    zapinlist(&mut gv[tail].out, e);
    zapinlist(&mut gv[head].in_, e);
}

pub fn other_edge(gv: &mut Gv, e: EdgeId) {
    let tail = gv.agtail(e);
    gv[tail].other.push(e);
}

pub fn safe_other_edge(gv: &mut Gv, e: EdgeId) {
    let tail = gv.agtail(e);
    safe_list_append(&mut gv[tail].other, e);
}

/// Create and return a new virtual edge e attached to orig. ED_to_orig(e) = orig, ED_to_virt(orig) = e if e is the first
/// virtual edge attached. orig might be an input edge, reverse of an input edge, or virtual edge
pub fn new_virtual_edge(
    gv: &mut Gv,
    u: NodeId,
    v: NodeId,
    orig: Option<EdgeId>,
) -> GvResult<EdgeId> {
    let seq = orig.map_or(0, |orig| gv.edge_seq(orig));
    let e = gv.new_loose_edge(u, v, seq)?;
    gv[e].edge_type = VIRTUAL;
    let Some(orig) = orig else {
        let info = &mut gv[e];
        info.weight = 1;
        info.xpenalty = 1;
        info.count = 1;
        info.minlen = 1;
        return Ok(e);
    };
    let (tail, head) = (gv.agtail(orig), gv.aghead(orig));
    let from = &gv[orig];
    let (count, xpenalty, weight, minlen) = (from.count, from.xpenalty, from.weight, from.minlen);
    let tail_port = if u == tail {
        Some(from.tail_port.clone())
    } else {
        (u == head).then(|| from.head_port.clone())
    };
    let head_port = if v == head {
        Some(from.head_port.clone())
    } else {
        (v == tail).then(|| from.tail_port.clone())
    };
    let info = &mut gv[e];
    info.count = count;
    info.xpenalty = xpenalty;
    info.weight = weight;
    info.minlen = minlen;
    info.tail_port = tail_port.unwrap_or_default();
    info.head_port = head_port.unwrap_or_default();
    info.to_orig = Some(orig);
    if gv[orig].to_virt.is_none() {
        gv[orig].to_virt = Some(e);
    }
    Ok(e)
}

pub fn virtual_edge(gv: &mut Gv, u: NodeId, v: NodeId, orig: Option<EdgeId>) -> GvResult<EdgeId> {
    let e = new_virtual_edge(gv, u, v, orig)?;
    fast_edge(gv, e);
    Ok(e)
}

pub fn fast_node(gv: &mut Gv, g: GraphId, n: NodeId) {
    let first = gv[g].nlist;
    gv[n].next = first;
    if let Some(next) = first {
        gv[next].prev = Some(n);
    }
    gv[g].nlist = Some(n);
    gv[n].prev = None;
}

pub fn delete_fast_node(gv: &mut Gv, g: GraphId, n: NodeId) {
    let (next, prev) = (gv[n].next, gv[n].prev);
    if let Some(next) = next {
        gv[next].prev = prev;
    }
    match prev {
        Some(prev) => gv[prev].next = next,
        None => gv[g].nlist = next,
    }
}

pub fn virtual_node(gv: &mut Gv, g: GraphId) -> GvResult<NodeId> {
    let n = gv.new_loose_node(g)?;
    let info = &mut gv[n];
    info.lw = 1.0;
    info.rw = 1.0;
    info.ht = 1.0;
    info.uf_size = 1;
    fast_node(gv, g, n);
    Ok(n)
}

pub fn flat_edge(gv: &mut Gv, g: GraphId, e: EdgeId) {
    let (tail, head) = (gv.agtail(e), gv.aghead(e));
    gv[tail].flat_out.push(e);
    gv[head].flat_in.push(e);
    let root = gv.dot_root(g);
    gv[root].has_flat_edges = true;
    gv[g].has_flat_edges = true;
}

pub fn delete_flat_edge(gv: &mut Gv, e: EdgeId) {
    if let Some(orig) = gv[e].to_orig.filter(|&orig| gv[orig].to_virt == Some(e)) {
        gv[orig].to_virt = None;
    }
    let (tail, head) = (gv.agtail(e), gv.aghead(e));
    zapinlist(&mut gv[tail].flat_out, e);
    zapinlist(&mut gv[head].flat_in, e);
}

/// Adds the counts of `e` to `rep`. They are `short` in C and wrap around.
pub fn add_counts(gv: &mut Gv, e: EdgeId, rep: EdgeId) {
    let (count, xpenalty, weight) = (gv[e].count, gv[e].xpenalty, gv[e].weight);
    let info = &mut gv[rep];
    info.count = info.count.wrapping_add(count);
    info.xpenalty = info.xpenalty.wrapping_add(xpenalty);
    info.weight = info.weight.wrapping_add(weight);
}

fn basic_merge(gv: &mut Gv, e: EdgeId, rep: EdgeId) {
    gv[rep].minlen = gv[rep].minlen.max(gv[e].minlen);
    let mut next = Some(rep);
    while let Some(rep) = next {
        add_counts(gv, e, rep);
        next = gv[rep].to_virt;
    }
}

pub fn merge_oneway(gv: &mut Gv, e: EdgeId, rep: EdgeId) {
    if gv[e].to_virt == Some(rep) || gv[rep].to_virt == Some(e) {
        gv.warn("merge_oneway glitch");
        return;
    }
    gv[e].to_virt = Some(rep);
    basic_merge(gv, e, rep);
}
