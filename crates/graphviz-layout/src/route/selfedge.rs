/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, common/splines.c: edges from a node to itself.

use super::{SplineInfo, clip_and_install};
use crate::graph::{Gv, GvError, GvResult};
use crate::model::{BOTTOM, EdgeId, LEFT, Pointf, RIGHT, TOP, fmax, fmin};
use crate::shapes::geom::add_pointf;

fn convert_sides_to_points(tail_side: u8, head_side: u8) -> usize {
    // the cumulative side value of each node point
    const VERTICES: [u8; 8] = [12, 4, 6, 2, 3, 1, 9, 8];
    let find = |side| VERTICES.iter().position(|&v| v == side);
    match (find(tail_side), find(head_side)) {
        // pair_a[tail_i][head_i]
        (Some(tail), Some(head)) => (tail + 1) * 10 + head + 1,
        _ => 0,
    }
}

/// What the four directions have in common.
struct SelfNode {
    np: Pointf,
    tp: Pointf,
    hp: Pointf,
    ht: f64,
    lw: f64,
    rw: f64,
    point_pair: usize,
}

impl SelfNode {
    fn new(gv: &Gv, e: EdgeId) -> Self {
        let info = &gv[gv.agtail(e)];
        let np = info.coord;
        let (tail_port, head_port) = (&gv[e].tail_port, &gv[e].head_port);
        Self {
            np,
            tp: add_pointf(tail_port.p, np),
            hp: add_pointf(head_port.p, np),
            ht: info.ht,
            lw: info.lw,
            rw: info.rw,
            point_pair: convert_sides_to_points(tail_port.side, head_port.side),
        }
    }
}

/// Width and height of the label in the direction of the layout.
fn label_size(gv: &Gv, e: EdgeId) -> Option<Pointf> {
    let dimen = gv[gv[e].label?].dimen;
    Some(if gv[gv.edge_root(e)].flip() {
        dimen.exch_xy()
    } else {
        dimen
    })
}

fn place_label(gv: &mut Gv, e: EdgeId, pos: Pointf) {
    if let Some(label) = gv[e].label {
        gv[label].pos = pos;
        gv[label].set = true;
    }
}

fn self_bottom(
    gv: &mut Gv,
    edges: &[EdgeId],
    sizex: f64,
    stepy: f64,
    sinfo: &SplineInfo,
) -> GvResult<()> {
    let n = SelfNode::new(gv, edges[0]);
    let (np, tp, hp) = (n.np, n.tp, n.hp);
    let stepx = fmax(sizex / 2.0 / edges.len() as f64, 2.0);
    let mut sgn = if tp.x >= hp.x { 1.0 } else { -1.0 };
    let mut dy = n.ht / 2.0;
    let mut dx = 0.0;
    // certain adjustments are required for some point_pairs in order to improve the
    // display of the edge path between them
    if n.point_pair == 67 {
        sgn = -sgn;
    }
    let mut ty = fmin(dy, 3.0 * (tp.y + dy - np.y));
    let mut hy = fmin(dy, 3.0 * (hp.y + dy - np.y));
    for &e in edges {
        dy += stepy;
        ty += stepy;
        hy += stepy;
        dx += sgn * stepx;
        let mut points = [
            tp,
            Pointf::new(tp.x + dx, tp.y - ty / 3.0),
            Pointf::new(tp.x + dx, np.y - dy),
            Pointf::new((tp.x + hp.x) / 2.0, np.y - dy),
            Pointf::new(hp.x - dx, np.y - dy),
            Pointf::new(hp.x - dx, hp.y - hy / 3.0),
            hp,
        ];
        if let Some(Pointf { y: height, .. }) = label_size(gv, e) {
            place_label(gv, e, Pointf::new(np.x, np.y - dy - height / 2.0));
            if height > stepy {
                dy += height - stepy;
            }
        }
        clip_and_install(gv, e, gv.aghead(e), &mut points, sinfo)?;
    }
    Ok(())
}

fn self_top(
    gv: &mut Gv,
    edges: &[EdgeId],
    sizex: f64,
    stepy: f64,
    sinfo: &SplineInfo,
) -> GvResult<()> {
    let n = SelfNode::new(gv, edges[0]);
    let (np, tp, hp) = (n.np, n.tp, n.hp);
    let stepx = fmax(sizex / 2.0 / edges.len() as f64, 2.0);
    let sgn = if tp.x >= hp.x { 1.0 } else { -1.0 };
    let mut dy = n.ht / 2.0;
    // certain adjustments are required for some point_pairs in order to improve the
    // display of the edge path between them
    let mut dx = match n.point_pair {
        15 => sgn * (n.rw - (hp.x - np.x) + stepx),
        38 => sgn * (n.lw - (np.x - hp.x) + stepx),
        41 | 48 => sgn * (n.rw - (tp.x - np.x) + stepx),
        14 | 37 | 47 | 51 | 57 | 58 => {
            sgn * ((n.lw - (np.x - tp.x) + (n.rw - (hp.x - np.x))) / 3.0)
        }
        73 => sgn * (n.lw - (np.x - tp.x) + stepx),
        83 => sgn * (n.lw - (np.x - tp.x)),
        84 => sgn * ((n.lw - (np.x - tp.x) + (n.rw - (hp.x - np.x))) / 2.0 + stepx),
        74 | 75 | 85 => sgn * ((n.lw - (np.x - tp.x) + (n.rw - (hp.x - np.x))) / 2.0 + 2.0 * stepx),
        _ => 0.0,
    };
    let mut ty = fmin(dy, 3.0 * (np.y + dy - tp.y));
    let mut hy = fmin(dy, 3.0 * (np.y + dy - hp.y));
    for &e in edges {
        dy += stepy;
        ty += stepy;
        hy += stepy;
        dx += sgn * stepx;
        let mut points = [
            tp,
            Pointf::new(tp.x + dx, tp.y + ty / 3.0),
            Pointf::new(tp.x + dx, np.y + dy),
            Pointf::new((tp.x + hp.x) / 2.0, np.y + dy),
            Pointf::new(hp.x - dx, np.y + dy),
            Pointf::new(hp.x - dx, hp.y + hy / 3.0),
            hp,
        ];
        if let Some(Pointf { y: height, .. }) = label_size(gv, e) {
            place_label(gv, e, Pointf::new(np.x, np.y + dy + height / 2.0));
            if height > stepy {
                dy += height - stepy;
            }
        }
        clip_and_install(gv, e, gv.aghead(e), &mut points, sinfo)?;
    }
    Ok(())
}

fn self_right(
    gv: &mut Gv,
    edges: &[EdgeId],
    stepx: f64,
    sizey: f64,
    sinfo: &SplineInfo,
) -> GvResult<()> {
    let n = SelfNode::new(gv, edges[0]);
    let (np, tp, hp) = (n.np, n.tp, n.hp);
    let stepy = fmax(sizey / 2.0 / edges.len() as f64, 2.0);
    let mut sgn = if tp.y >= hp.y { 1.0 } else { -1.0 };
    let mut dx = n.rw;
    let mut dy = 0.0;
    // certain adjustments are required for some point_pairs in order to improve the
    // display of the edge path between them
    if matches!(n.point_pair, 32 | 65) && tp.y == hp.y {
        sgn = -sgn;
    }
    let mut tx = fmin(dx, 3.0 * (np.x + dx - tp.x));
    let mut hx = fmin(dx, 3.0 * (np.x + dx - hp.x));
    for &e in edges {
        dx += stepx;
        tx += stepx;
        hx += stepx;
        dy += sgn * stepy;
        let mut points = [
            tp,
            Pointf::new(tp.x + tx / 3.0, tp.y + dy),
            Pointf::new(np.x + dx, tp.y + dy),
            Pointf::new(np.x + dx, (tp.y + hp.y) / 2.0),
            Pointf::new(np.x + dx, hp.y - dy),
            Pointf::new(hp.x + hx / 3.0, hp.y - dy),
            hp,
        ];
        if let Some(Pointf { x: width, .. }) = label_size(gv, e) {
            place_label(gv, e, Pointf::new(np.x + dx + width / 2.0, np.y));
            if width > stepx {
                dx += width - stepx;
            }
        }
        clip_and_install(gv, e, gv.aghead(e), &mut points, sinfo)?;
    }
    Ok(())
}

fn self_left(
    gv: &mut Gv,
    edges: &[EdgeId],
    stepx: f64,
    sizey: f64,
    sinfo: &SplineInfo,
) -> GvResult<()> {
    let n = SelfNode::new(gv, edges[0]);
    let (np, tp, hp) = (n.np, n.tp, n.hp);
    let stepy = fmax(sizey / 2.0 / edges.len() as f64, 2.0);
    let mut sgn = if tp.y >= hp.y { 1.0 } else { -1.0 };
    let mut dx = n.lw;
    let mut dy = 0.0;
    // certain adjustments are required for some point_pairs in order to improve the
    // display of the edge path between them
    if matches!(n.point_pair, 12 | 67) && tp.y == hp.y {
        sgn = -sgn;
    }
    let mut tx = fmin(dx, 3.0 * (tp.x + dx - np.x));
    let mut hx = fmin(dx, 3.0 * (hp.x + dx - np.x));
    for &e in edges {
        dx += stepx;
        tx += stepx;
        hx += stepx;
        dy += sgn * stepy;
        let mut points = [
            tp,
            Pointf::new(tp.x - tx / 3.0, tp.y + dy),
            Pointf::new(np.x - dx, tp.y + dy),
            Pointf::new(np.x - dx, (tp.y + hp.y) / 2.0),
            Pointf::new(np.x - dx, hp.y - dy),
            Pointf::new(hp.x - hx / 3.0, hp.y - dy),
            hp,
        ];
        if let Some(Pointf { x: width, .. }) = label_size(gv, e) {
            place_label(gv, e, Pointf::new(np.x - dx - width / 2.0, np.y));
            if width > stepx {
                dx += width - stepx;
            }
        }
        clip_and_install(gv, e, gv.aghead(e), &mut points, sinfo)?;
    }
    Ok(())
}

/// `makeSelfEdge`: routes loops with the same ends; `edges` must not be empty.
///
/// The routing is biased towards the right side because this is what dot supports, and leaves room for.
/// `selfRightSpace` is in dotgen/position.rs.
pub(crate) fn make_self_edge(
    gv: &mut Gv,
    edges: &[EdgeId],
    sizex: f64,
    sizey: f64,
    sinfo: &SplineInfo,
) -> GvResult<()> {
    let Some(&e) = edges.first() else {
        return Ok(());
    };
    let (tail_port, head_port) = (&gv[e].tail_port, &gv[e].head_port);
    let (tail, head) = (tail_port.side, head_port.side);
    /* self edge without ports or
     * self edge with all ports inside, on the right, or at most 1 on top
     * and at most 1 on bottom
     */
    if (!tail_port.defined && !head_port.defined)
        || (tail & LEFT == 0 && head & LEFT == 0 && (tail != head || tail & (TOP | BOTTOM) == 0))
    {
        self_right(gv, edges, sizex, sizey, sinfo)
    } else if (tail | head) & LEFT != 0 {
        // self edge with port on left side; handle L-R specially
        if (tail | head) & RIGHT != 0 {
            self_top(gv, edges, sizex, sizey, sinfo)
        } else {
            self_left(gv, edges, sizex, sizey, sinfo)
        }
    } else if tail & TOP != 0 {
        // self edge with both ports on top side
        self_top(gv, edges, sizex, sizey, sinfo)
    } else if tail & BOTTOM != 0 {
        self_bottom(gv, edges, sizex, sizey, sinfo)
    } else {
        Err(GvError::Failed(format!(
            "a loop from side {tail} to side {head} has no route"
        )))
    }
}
