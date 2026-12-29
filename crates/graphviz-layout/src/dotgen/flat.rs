/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, dotgen/flat.c: flat edges and their labels.

use super::fastgr::{virtual_edge, virtual_node};
use super::mincross::{check_label_order, rec_reset_vlists, rec_save_vlists};
use crate::graph::{Gv, GvError, GvResult};
use crate::model::{EdgeId, FLATORDER, GraphId, NORMAL, NodeId, Rank, VIRTUAL, c_max};

fn make_vn_slot(gv: &mut Gv, g: GraphId, r: i32, pos: i32) -> GvResult<NodeId> {
    for i in (pos + 1..=gv[g].rank[r].n).rev() {
        let v = gv.rank_v(g, r, i - 1);
        gv.set_rank_v(g, r, i, v);
        if let Some(v) = v {
            gv[v].order += 1;
        }
    }
    let n = virtual_node(gv, g)?;
    gv.set_rank_v(g, r, pos, Some(n));
    gv[n].order = pos;
    gv[n].rank = r;
    gv[g].rank[r].n += 1;
    let end = gv[g].rank[r].n;
    gv.set_rank_v(g, r, end, None);
    Ok(n)
}

/// `bounds`: hard and soft, left and right.
struct Bounds {
    hlb: i32,
    hrb: i32,
    slb: i32,
    srb: i32,
}

fn findlr(gv: &Gv, u: NodeId, v: NodeId) -> (i32, i32) {
    let (l, r) = (gv[u].order, gv[v].order);
    (l.min(r), l.max(r))
}

fn setbounds(gv: &Gv, v: NodeId, bounds: &mut Bounds, lpos: i32, rpos: i32) {
    if gv[v].node_type != VIRTUAL {
        return;
    }
    let ord = gv[v].order;
    if !gv[v].in_.is_empty() {
        // forward
        let mut onleft = false;
        let mut onright = false;
        for &f in &gv[v].out {
            let order = gv[gv.aghead(f)].order;
            if order <= lpos {
                onleft = true;
            } else if order >= rpos {
                onright = true;
            }
        }
        if onleft && !onright {
            bounds.hlb = ord + 1;
        }
        if onright && !onleft {
            bounds.hrb = ord - 1;
        }
        return;
    }
    // flat
    let [e0, e1, ..] = gv[v].out[..] else { return };
    let (l, r) = findlr(gv, gv.aghead(e0), gv.aghead(e1));
    // the other flat edge could be to the left or right
    if r <= lpos {
        bounds.slb = ord;
        bounds.hlb = ord;
    } else if l >= rpos {
        bounds.srb = ord;
        bounds.hrb = ord;
    } else if l < lpos && r > rpos {
        // could be spanning this one: ignore
    } else {
        // must have intersecting ranges
        if l < lpos || (l == lpos && r < rpos) {
            bounds.slb = ord;
        }
        if r > rpos || (r == rpos && l > lpos) {
            bounds.srb = ord;
        }
    }
}

fn flat_limits(gv: &Gv, g: GraphId, e: EdgeId) -> i32 {
    let r = gv[gv.agtail(e)].rank - 1;
    let mut lnode = 0;
    let mut rnode = gv[g].rank[r].n - 1;
    let mut bounds = Bounds {
        hlb: lnode - 1,
        slb: lnode - 1,
        hrb: rnode + 1,
        srb: rnode + 1,
    };
    let (lpos, rpos) = findlr(gv, gv.agtail(e), gv.aghead(e));
    while lnode <= rnode {
        if let Some(v) = gv.rank_v(g, r, lnode) {
            setbounds(gv, v, &mut bounds, lpos, rpos);
        }
        if let Some(v) = gv.rank_v(g, r, rnode).filter(|_| lnode != rnode) {
            setbounds(gv, v, &mut bounds, lpos, rpos);
        }
        lnode += 1;
        rnode -= 1;
        if bounds.hrb - bounds.hlb <= 1 {
            break;
        }
    }
    if bounds.hlb <= bounds.hrb {
        return (bounds.hlb + bounds.hrb + 1) / 2;
    }
    (bounds.slb + bounds.srb + 1) / 2
}

/// Create virtual node representing edge label between actual ends of edge e. This node is characterized by being virtual
/// and having a non-NULL ND_alg pointing to e.
fn flat_node(gv: &mut Gv, e: EdgeId) -> GvResult<()> {
    let Some(label) = gv[e].label else {
        return Ok(());
    };
    let (tail, head) = (gv.agtail(e), gv.aghead(e));
    let g = gv.dot_root_of_node(tail);
    let r = gv[tail].rank;
    if gv[g].rank.get(r - 1).is_none() {
        return Err(GvError::Failed(format!(
            "no rank above rank {r} for the label of a flat edge"
        )));
    }

    let place = flat_limits(gv, g, e);
    // grab ypos = LL.y of label box before make_vn_slot()
    let ypos = if let Some(n) = gv.rank_v(g, r - 1, 0) {
        gv[n].coord.y - gv[g].rank[r - 1].ht1
    } else {
        let y = gv.rank_v(g, r, 0).map_or(0.0, |n| gv[n].coord.y);
        y + gv[g].rank[r].ht2 + f64::from(gv[g].ranksep)
    };
    let vn = make_vn_slot(gv, g, r - 1, place)?;
    let dimen = if gv[g].flip() {
        gv[label].dimen.exch_xy()
    } else {
        gv[label].dimen
    };
    let h2 = dimen.y / 2.0;
    let info = &mut gv[vn];
    info.ht = dimen.y;
    info.lw = dimen.x / 2.0;
    info.rw = dimen.x / 2.0;
    info.label = Some(label);
    info.coord.y = ypos + h2;
    let ve = virtual_edge(gv, vn, tail, Some(e))?;
    gv[ve].tail_port.p.x = -gv[vn].lw;
    gv[ve].head_port.p.x = gv[tail].rw;
    gv[ve].edge_type = FLATORDER;
    let ve = virtual_edge(gv, vn, head, Some(e))?;
    gv[ve].tail_port.p.x = gv[vn].rw;
    gv[ve].head_port.p.x = gv[head].lw;
    gv[ve].edge_type = FLATORDER;
    // another assumed symmetry of ht1/ht2 of a label node
    let rank = &mut gv[g].rank[r - 1];
    if rank.ht1 < h2 {
        rank.ht1 = h2;
    }
    if rank.ht2 < h2 {
        rank.ht2 = h2;
    }
    gv[vn].alg = Some(e);
    Ok(())
}

/// Adds rank -1.
fn abomination(gv: &mut Gv, g: GraphId) {
    let v = gv.new_node_array(2);
    let ranks = &mut gv[g].rank;
    // The new rank starts as a copy of the first one. What is not set here stays.
    let first = ranks.items.first().cloned().unwrap_or_default();
    ranks.items.insert(
        0,
        Rank {
            n: 0,
            an: 0,
            v,
            av: v,
            flat: None,
            ht1: 1.0,
            ht2: 1.0,
            pht1: 1.0,
            pht2: 1.0,
            ..first
        },
    );
    ranks.base -= 1;
    gv[g].minrank -= 1;
}

/// Check if tn and hn are adjacent. If so, set adjacent bit on all related edges. Assume e is flat.
fn check_flat_adjacent(gv: &mut Gv, e: EdgeId) {
    let tn = gv.agtail(e);
    let (lo, hi) = findlr(gv, tn, gv.aghead(e));
    let root = gv.dot_root_of_node(tn);
    let r = gv[tn].rank;
    let is_obstacle = |n: NodeId| {
        gv[n].node_type == NORMAL || (gv[n].node_type == VIRTUAL && gv[n].label.is_some())
    };
    if (lo + 1..hi).any(|i| gv.rank_v(root, r, i).is_some_and(is_obstacle)) {
        return;
    }
    // For a loop, where hi is lo, C ends its scan at lo + 1 and finds the ends not adjacent.
    if lo == hi {
        return;
    }
    let mut next = Some(e);
    while let Some(e) = next {
        gv[e].adjacent = true;
        next = gv[e].to_virt;
    }
}

fn has_nonadjacent_label(gv: &Gv, n: NodeId) -> bool {
    gv[n]
        .flat_in
        .iter()
        .any(|&e| gv[e].label.is_some() && !gv[e].adjacent)
}

/// The space a label takes along the rank.
fn label_width(gv: &Gv, g: GraphId, e: EdgeId) -> f64 {
    gv[e].label.map_or(0.0, |label| {
        if gv[g].flip() {
            gv[label].dimen.y
        } else {
            gv[label].dimen.x
        }
    })
}

/// Makes room for the labels of the flat edges that start at `n`. True when it added a node.
fn place_labels(gv: &mut Gv, g: GraphId, n: NodeId) -> GvResult<bool> {
    let mut reset = false;
    for e in gv[n].flat_out.clone() {
        if gv[e].label.is_none() {
            continue;
        }
        if gv[e].adjacent {
            gv[e].dist = label_width(gv, g, e);
        } else {
            reset = true;
            flat_node(gv, e)?;
        }
    }
    // look for other flat edges with labels
    for e in gv[n].other.clone() {
        let (tail, head) = (gv.agtail(e), gv.aghead(e));
        // skip loops
        if gv[tail].rank != gv[head].rank || tail == head {
            continue;
        }
        let mut le = e;
        while let Some(virt) = gv[le].to_virt {
            le = virt;
        }
        gv[e].adjacent = gv[le].adjacent;
        if gv[e].label.is_none() {
            continue;
        }
        if gv[e].adjacent {
            gv[le].dist = c_max(label_width(gv, g, e), gv[le].dist);
        } else {
            reset = true;
            flat_node(gv, e)?;
        }
    }
    Ok(reset)
}

/// Process flat edges. First, mark flat edges as having adjacent endpoints or not.
///
/// Second, if there are edge labels, nodes are placed on ranks 0,2,4,... If we have a labeled flat edge on rank 0, add a rank
/// -1.
///
/// Finally, create label information. Add a virtual label node in the previous rank for each labeled, non-adjacent flat edge.
/// If this is done for any edge, return true, so that main code will reset y coords. For labeled adjacent flat edges, store
/// label width in representative edge. FIX: We should take into account any extra height needed for the latter labels.
///
/// We leave equivalent flat edges in ND_other. Their ED_virt field should still point to the class representative.
pub fn flat_edges(gv: &mut Gv, g: GraphId) -> GvResult<bool> {
    let nodes: Vec<NodeId> = crate::ns::fast_nodes(gv, g).collect();
    for &n in &nodes {
        for e in gv[n].flat_out.clone() {
            check_flat_adjacent(gv, e);
        }
        for e in gv[n].other.clone() {
            if gv[gv.aghead(e)].rank == gv[gv.agtail(e)].rank {
                check_flat_adjacent(gv, e);
            }
        }
    }

    if gv[g].rank.get(0).is_some_and(|rank| rank.flat.is_some()) || gv[g].n_cluster() > 0 {
        let first_rank = (0..).map_while(|i| gv.rank_v(g, 0, i));
        if first_rank.into_iter().any(|n| has_nonadjacent_label(gv, n)) {
            abomination(gv, g);
        }
    }

    rec_save_vlists(gv, g);
    let mut reset = false;
    for n in nodes {
        reset |= place_labels(gv, g, n)?;
    }
    if reset {
        check_label_order(gv, g)?;
        rec_reset_vlists(gv, g)?;
    }
    Ok(reset)
}
