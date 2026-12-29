/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, dotgen/sameport.c: merge edges with specified samehead/sametail onto the same port.

use std::ops::Sub;

use crate::graph::{AttrKind, Gv, GvResult};
use crate::model::{AgStr, EdgeId, GraphId, MC_SCALE, NodeId, Pointf, Port, VIRTUAL, c_int, fmax};
use crate::shapes::shape_clip;

/// Edges by their `samehead` or `sametail` (`same_list_t`).
type SameList = Vec<(AgStr, Vec<EdgeId>)>;

/// merge edge ports in G
pub fn dot_sameports(gv: &mut Gv, g: GraphId) -> GvResult<()> {
    gv.syms.e_samehead = gv.agfindattr(g, AttrKind::Edge, "samehead");
    gv.syms.e_sametail = gv.agfindattr(g, AttrKind::Edge, "sametail");
    if gv.syms.e_samehead.is_none() && gv.syms.e_sametail.is_none() {
        return Ok(());
    }
    for n in gv.agnodes(g) {
        let mut samehead = SameList::new();
        let mut sametail = SameList::new();
        let mut next = gv.agfstedge(g, n);
        while let Some(e) = next {
            next = gv.agnxtedge(g, e, n);
            let (tail, head) = (gv.agtail(e), gv.aghead(e));
            // Don't support same* for loops
            if tail == head {
                continue;
            }
            let head_id = gv
                .late_nnstring(e, gv.syms.e_samehead)
                .filter(|_| head == n);
            let tail_id = gv
                .late_nnstring(e, gv.syms.e_sametail)
                .filter(|_| tail == n);
            if let Some(id) = head_id {
                sameedge(&mut samehead, e, id);
            } else if let Some(id) = tail_id {
                sameedge(&mut sametail, e, id);
            }
        }
        for (_, edges) in samehead.into_iter().chain(sametail) {
            if edges.len() > 1 {
                sameport(gv, n, &edges)?;
            }
        }
    }
    Ok(())
}

/// register e in the same structure of the originating node under id
fn sameedge(same: &mut SameList, e: EdgeId, id: &AgStr) {
    match same
        .iter_mut()
        .find(|(known, _)| known.as_str() == id.as_str())
    {
        Some((_, edges)) => edges.push(e),
        None => same.push((id.clone(), vec![e])),
    }
}

/// Compute the direction vector (x,y) of the average direction. We compute with direction vectors instead of angles because
/// else we have to first bring the angles within PI of each other. av(a,b)!=av(a,b+2*PI)
fn average_direction(gv: &Gv, u: NodeId, edges: &[EdgeId]) -> Pointf {
    let mut x = 0.0;
    let mut y = 0.0;
    for &e in edges {
        let v = if gv.aghead(e) == u {
            gv.agtail(e)
        } else {
            gv.aghead(e)
        };
        let d = gv[v].coord.sub(gv[u].coord);
        let r = d.x.hypot(d.y);
        x += d.x / r;
        y += d.y / r;
    }
    let r = f64::hypot(x, y);
    Pointf::new(x / r, y / r)
}

/// make all edges in L share the same port on U. The port is placed on the node boundary and the average angle between the
/// edges. FIXME: this assumes naively that the edges are straight lines, which is wrong if they are long. In that case
/// something like concentration could be done.
fn sameport(gv: &mut Gv, u: NodeId, edges: &[EdgeId]) -> GvResult<()> {
    let direction = average_direction(gv, u, edges);
    // (x1,y1),(x2,y2) is a segment that must cross the node boundary
    let center = gv[u].coord;
    let ranksep = f64::from(gv[gv.node_root(u)].ranksep);
    let r = fmax(gv[u].lw + gv[u].rw, gv[u].ht + ranksep); // far away
    let (x1, y1) = (center.x, center.y);
    let (x2, y2) = (direction.x * r + center.x, direction.y * r + center.y);
    // now move (x1,y1) to the node boundary. Bézier control points for a straight line
    let mut curve = [
        center,
        Pointf::new((2.0 * x1 + x2) / 3.0, (2.0 * y1 + y2) / 3.0),
        Pointf::new((2.0 * x2 + x1) / 3.0, (2.0 * y2 + y1) / 3.0),
        Pointf::new(x2, y2),
    ];
    shape_clip(gv, u, &mut curve);

    // compute PORT on the boundary
    let p = Pointf::new(
        (curve[0].x - center.x).round(),
        (curve[0].y - center.y).round(),
    );
    let order = (f64::from(MC_SCALE) * (gv[u].lw + p.x)) / (gv[u].lw + gv[u].rw);
    // C converts through int, so 256 becomes 0
    let prt = Port {
        p,
        order: c_int(order) as u8,
        defined: true,
        ..Port::default()
    };

    // assign one of the ports to every edge
    for &e in edges {
        let mut next = Some(e);
        // assign to all virt edges of e
        while let Some(e) = next {
            assign_port(gv, u, e, &prt);
            next = gv[e].to_virt;
        }
    }

    gv[u].has_port = true; // kinda pointless, because mincross is already done
    Ok(())
}

/// Sets the port on `e` and on the virtual edges before and after it.
fn assign_port(gv: &mut Gv, u: NodeId, e: EdgeId, prt: &Port) {
    let set_port = |gv: &mut Gv, f: EdgeId| {
        if gv.aghead(f) == u {
            gv[f].head_port = prt.clone();
        }
        if gv.agtail(f) == u {
            gv[f].tail_port = prt.clone();
        }
    };
    let only_edge = |gv: &Gv, f: EdgeId, n: NodeId, list: &[EdgeId]| match *list {
        [only] if gv[f].edge_type == VIRTUAL && gv[n].node_type == VIRTUAL => Some(only),
        _ => None,
    };
    let mut next = Some(e);
    while let Some(f) = next {
        set_port(gv, f);
        let head = gv.aghead(f);
        next = only_edge(gv, f, head, &gv[head].out);
    }
    next = Some(e);
    while let Some(f) = next {
        set_port(gv, f);
        let tail = gv.agtail(f);
        next = only_edge(gv, f, tail, &gv[tail].in_);
    }
}
