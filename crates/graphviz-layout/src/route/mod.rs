/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, common/splines.c.
//!
//! Functions related to creating a spline and attaching it to an edge, starting from a list of control points.

mod bounds;
mod routespl;
mod selfedge;
#[cfg(test)]
mod tests;

pub(crate) use bounds::{compute_bb, dotneato_closest, expandbb, update_bb_bz};
pub(crate) use routespl::{make_straight_edges, routepolylines, routesplines, simple_spline_route};
pub(crate) use selfedge::make_self_edge;

use std::f64::consts::PI;

use crate::arrows::{ARR_NONE, arrow_end_clip, arrow_flags, arrow_ortho_clip, arrow_start_clip};
use crate::graph::{Gv, GvError, GvResult};
use crate::model::{
    BOTTOM, Bezier, Boxf, EDGETYPE_CURVED, EDGETYPE_SPLINE, EdgeId, FLATEDGE, GraphId, IGNORED,
    LEFT, NORMAL, NodeId, PORT_LABEL_ANGLE, PORT_LABEL_DISTANCE, Pointf, Port, REGULAREDGE, RIGHT,
    Splines, TOP, c_max, c_min,
};
use crate::shapes::geom::{add_pointf, dist, dist2, mid_pointf, sub_pointf};
use crate::shapes::utils::{bezier, bezier_clip};
use crate::shapes::{InsideContext, NodeView, resolve_port};

/// `splineInfo`: what differs between the layout programs.
#[derive(Clone, Copy)]
pub(crate) struct SplineInfo {
    /// Should head and tail be swapped?
    pub(crate) swap_ends: fn(&Gv, EdgeId) -> bool,
    /// Is n a node in the middle of an edge?
    pub(crate) spline_merge: fn(&Gv, NodeId) -> bool,
    /// Test for swapped edges if false
    pub(crate) ignore_swap: bool,
    /// Orthogonal routing used
    pub(crate) is_ortho: bool,
}

/// `pathend_t`
#[derive(Clone, Copy, Default, Debug)]
pub(crate) struct PathEnd {
    /// the node box
    pub(crate) nb: Boxf,
    /// node port
    pub(crate) np: Pointf,
    pub(crate) sidemask: i32,
    pub(crate) boxn: usize,
    pub(crate) boxes: [Boxf; 20],
}

impl PathEnd {
    pub(crate) fn boxes(&self) -> &[Boxf] {
        &self.boxes[..self.boxn.min(self.boxes.len())]
    }

    fn set_boxes(&mut self, boxes: &[Boxf]) {
        self.boxes[..boxes.len()].copy_from_slice(boxes);
        self.boxn = boxes.len();
    }
}

/// `path`: internal specification for an edge spline
#[derive(Clone, Default, Debug)]
pub(crate) struct Path {
    pub(crate) start: Port,
    pub(crate) end: Port,
    /// number of subdivisions
    pub(crate) nbox: usize,
    /// rectangular regions of subdivision; those behind `nbox` are left over from earlier edges
    pub(crate) boxes: Vec<Boxf>,
    pub(crate) data: Option<EdgeId>,
}

pub(super) const FUDGE: i32 = 2;
pub(super) const MILLIPOINT: f64 = 0.001;

/// `APPROXEQPT`
pub(crate) fn approxeqpt(p: Pointf, q: Pointf, tol: f64) -> bool {
    dist2(p, q) < tol * tol
}

/// The edge of the input that `e` stands for.
pub(crate) fn normal_edge(gv: &Gv, mut e: EdgeId) -> EdgeId {
    while let Some(orig) = gv[e].to_orig.filter(|_| gv[e].edge_type != NORMAL) {
        e = orig;
    }
    e
}

/// `new_spline`: attaches a curve to the edge of the input that `e` stands for.
pub(crate) fn push_bezier(gv: &mut Gv, e: EdgeId, bz: Bezier) {
    let e = normal_edge(gv, e);
    gv[e].spl.get_or_insert_default().list.push(bz);
}

/* Clip arrow to node boundary.
 * The real work is done elsewhere. Here we get the real edge,
 * check that the edge has arrowheads, and that an endpoint
 * isn't a merge point where several parts of an edge meet.
 * (e.g., with edge concentrators).
 */
fn arrow_clip(
    gv: &Gv,
    fe: EdgeId,
    hn: NodeId,
    ps: &mut [Pointf],
    (mut start, mut end): (usize, usize),
    spl: &mut Bezier,
    info: &SplineInfo,
) -> (usize, usize) {
    let mut e = fe;
    while let Some(orig) = gv[e].to_orig {
        e = orig;
    }
    let j = !info.ignore_swap && (info.swap_ends)(gv, e);
    let (mut sflag, mut eflag) = arrow_flags(gv, e);
    if (info.spline_merge)(gv, hn) {
        eflag = ARR_NONE;
    }
    if (info.spline_merge)(gv, gv.agtail(fe)) {
        sflag = ARR_NONE;
    }
    // swap the two ends
    if j {
        std::mem::swap(&mut sflag, &mut eflag);
    }
    if info.is_ortho {
        if eflag != 0 || sflag != 0 {
            arrow_ortho_clip(gv, e, ps, start, end, spl, sflag, eflag);
        }
    } else {
        if sflag != 0 {
            start = arrow_start_clip(gv, e, ps, start, end, spl, sflag);
        }
        if eflag != 0 {
            end = arrow_end_clip(gv, e, ps, start, end, spl, eflag);
        }
    }
    (start, end)
}

/// `shape_clip0`: clips a Bezier curve to the shape of a node using binary search.
fn shape_clip0(
    n: &NodeView,
    coord: Pointf,
    ctxt: &mut InsideContext,
    curve: &mut [Pointf],
    left_inside: bool,
) {
    let mut c = [curve[0], curve[1], curve[2], curve[3]].map(|p| sub_pointf(p, coord));
    bezier_clip(&mut |p| n.inside(ctxt, p), &mut c, left_inside);
    curve[..4].copy_from_slice(&c.map(|p| add_pointf(p, coord)));
}

/// Given a raw spline (the control points `ps`), representing a path from edge agtail(fe) ending in node hn, clip the ends
/// to the node boundaries and attach the resulting spline to the edge.
pub(crate) fn clip_and_install(
    gv: &mut Gv,
    fe: EdgeId,
    mut hn: NodeId,
    ps: &mut [Pointf],
    info: &SplineInfo,
) -> GvResult<()> {
    let pn = ps.len();
    if pn < 4 || pn % 3 != 1 {
        return Err(GvError::Failed(format!("a spline has {pn} control points")));
    }
    let mut tn = gv.agtail(fe);
    let g = gv.node_root(tn);
    let mut newspl = Bezier::default();
    let orig = normal_edge(gv, fe);

    // may be a reversed flat edge
    if !info.ignore_swap && gv[tn].rank == gv[hn].rank && gv[tn].order > gv[hn].order {
        std::mem::swap(&mut hn, &mut tn);
    }
    let (tail_port, head_port) = (&gv[orig].tail_port, &gv[orig].head_port);
    let (tport, hport) = if tn == gv.agtail(orig) {
        (tail_port, head_port)
    } else {
        // fe and orig are reversed
        (head_port, tail_port)
    };

    // spline may be interior to node
    let mut start = 0;
    if let Some(view) = NodeView::new(gv, tn).filter(|_| tport.clip) {
        let coord = gv[tn].coord;
        let mut ctxt = InsideContext::default();
        ctxt.bp = tport.bp;
        while start < pn - 4 && view.inside(&mut ctxt, sub_pointf(ps[start + 3], coord)) {
            start += 3;
        }
        shape_clip0(&view, coord, &mut ctxt, &mut ps[start..], true);
    }
    let mut end = pn - 4;
    if let Some(view) = NodeView::new(gv, hn).filter(|_| hport.clip) {
        let coord = gv[hn].coord;
        let mut ctxt = InsideContext::default();
        ctxt.bp = hport.bp;
        while end > 0 && view.inside(&mut ctxt, sub_pointf(ps[end], coord)) {
            end -= 3;
        }
        shape_clip0(&view, coord, &mut ctxt, &mut ps[end..], false);
    }
    while start < pn - 4 && approxeqpt(ps[start], ps[start + 3], MILLIPOINT) {
        start += 3;
    }
    while end > 0 && approxeqpt(ps[end], ps[end + 3], MILLIPOINT) {
        end -= 3;
    }
    let (start, end) = arrow_clip(gv, fe, hn, ps, (start, end), &mut newspl, info);
    if end + 4 < start {
        // C computes a size below zero here.
        return Err(GvError::Failed(
            "nothing is left of a spline between its nodes".into(),
        ));
    }
    newspl.list = ps[start..end + 4].to_vec();
    let bb = &mut gv[g].bb;
    for i in (start..end + 1).step_by(3) {
        update_bb_bz(bb, &[ps[i], ps[i + 1], ps[i + 2], ps[i + 3]]);
    }
    push_bezier(gv, orig, newspl);
    Ok(())
}

fn conc_slope(gv: &Gv, n: NodeId) -> GvResult<f64> {
    let info = &gv[n];
    let (Some(&first_in), Some(&first_out)) = (info.in_.first(), info.out.first()) else {
        return Err(GvError::Failed(
            "a merge point of concentrated edges has no edges".into(),
        ));
    };
    let (mut s_in, mut s_out) = (0.0, 0.0);
    for &e in &info.in_ {
        s_in += gv[gv.agtail(e)].coord.x;
    }
    for &e in &info.out {
        s_out += gv[gv.aghead(e)].coord.x;
    }
    let x1 = info.coord.x - s_in / info.in_.len() as f64;
    let y1 = info.coord.y - gv[gv.agtail(first_in)].coord.y;
    let m_in = y1.atan2(x1);
    let x2 = s_out / info.out.len() as f64 - info.coord.x;
    let y2 = gv[gv.aghead(first_out)].coord.y - info.coord.y;
    let m_out = y2.atan2(x2);
    Ok((m_in + m_out) / 2.0)
}

pub(crate) fn add_box(p: &mut Path, b: Boxf) {
    if b.ll.x < b.ur.x && b.ll.y < b.ur.y {
        if p.nbox < p.boxes.len() {
            p.boxes[p.nbox] = b;
        } else {
            p.boxes.push(b);
        }
        p.nbox += 1;
    }
}

/// The numbers of a node that beginpath and endpath use.
struct Node {
    coord: Pointf,
    ht2: f64,
    lw: f64,
    rw: f64,
    half_ranksep: f64,
}

impl Node {
    fn new(gv: &Gv, n: NodeId) -> Self {
        let info = &gv[n];
        let half_ranksep = f64::from(gv[gv.node_root(n)].ranksep / 2);
        Self {
            coord: info.coord,
            ht2: info.ht / 2.0,
            lw: info.lw,
            rw: info.rw,
            half_ranksep,
        }
    }
}

const FUDGE_2: f64 = (FUDGE - 2) as f64;

fn has_side(side: u8, wanted: u8) -> bool {
    side & wanted != 0
}

/// Clears the flag to clip the end of the original edge at `n`.
fn clear_clip(gv: &mut Gv, e: EdgeId, n: NodeId, at_tail: bool) {
    let orig = normal_edge(gv, e);
    let is_tail = if at_tail {
        n == gv.agtail(orig)
    } else {
        n != gv.aghead(orig)
    };
    let info = &mut gv[orig];
    let port = if is_tail {
        &mut info.tail_port
    } else {
        &mut info.head_port
    };
    port.clip = false;
}

/* Set up boxes near the tail node.
 * For regular nodes, the result should be a list of contiguous rectangles
 * such that the last one has the smallest LL.y and its LL.y is above
 * the bottom of the rank (rank.ht1).
 *
 * For flat edges, we assume endp->sidemask has been set. For regular
 * edges, we set this, but it doesn't appear to be needed any more.
 *
 * In many cases, we tweak the x or y coordinate of P->start.p by 1.
 * This is because of a problem in the path routing code. If the starting
 * point actually lies on the polygon, in some cases, the router gets
 * confused and routes the path outside the polygon. So, the offset ensures
 * the starting point is in the polygon.
 *
 * FIX: Creating the initial boxes only really works for rankdir=TB and
 * rankdir=LR. For the others, we rely on compassPort flipping the side
 * and then assume that the node shape has top-bottom symmetry. Since we
 * at present only put compass points on the bounding box, this works.
 * If we attempt to implement compass points on actual node perimeters,
 * something major will probably be necessary. Doing the coordinate
 * flip (postprocess) before spline routing will be too disruptive. The
 * correct solution is probably to have beginpath/endpath create the
 * boxes assuming an inverted node. Note that compassPort already does
 * some flipping. Even better would be to allow the *_path function
 * to provide a polygon.
 *
 * The extra space provided by FUDGE-2 prevents the edge from getting
 * too close the side of the node.
 */
pub(crate) fn beginpath(
    gv: &mut Gv,
    p: &mut Path,
    e: EdgeId,
    et: i32,
    endp: &mut PathEnd,
    merge: bool,
) -> GvResult<()> {
    let n = gv.agtail(e);
    if gv[e].tail_port.dyna {
        gv[e].tail_port = resolve_port(gv, n, gv.aghead(e), &gv[e].tail_port);
    }
    let nd = Node::new(gv, n);
    let port = gv[e].tail_port.clone();
    p.start.p = add_pointf(nd.coord, port.p);
    if merge {
        p.start.theta = conc_slope(gv, n)?;
        p.start.constrained = true;
    } else if port.constrained {
        p.start.theta = port.theta;
        p.start.constrained = true;
    } else {
        p.start.constrained = false;
    }
    p.nbox = 0;
    p.data = Some(e);
    endp.np = p.start.p;
    let side = port.side;
    let mut b0 = Boxf::default();
    let mut b = endp.nb;
    if et == REGULAREDGE && gv[n].node_type == NORMAL && side != 0 {
        if has_side(side, TOP) {
            endp.sidemask = i32::from(TOP);
            if p.start.p.x < nd.coord.x {
                // go left
                b0.ll.x = b.ll.x - 1.0;
                b0.ll.y = p.start.p.y;
                b0.ur.x = b.ur.x;
                b0.ur.y = nd.coord.y + nd.ht2 + nd.half_ranksep;
                b.ur.x = nd.coord.x - nd.lw - FUDGE_2;
                b.ur.y = b0.ll.y;
                b.ll.y = nd.coord.y - nd.ht2;
                b.ll.x -= 1.0;
            } else {
                b0.ll.x = b.ll.x;
                b0.ll.y = p.start.p.y;
                b0.ur.x = b.ur.x + 1.0;
                b0.ur.y = nd.coord.y + nd.ht2 + nd.half_ranksep;
                b.ll.x = nd.coord.x + nd.rw + FUDGE_2;
                b.ur.y = b0.ll.y;
                b.ll.y = nd.coord.y - nd.ht2;
                b.ur.x += 1.0;
            }
            endp.set_boxes(&[b0, b]);
            p.start.p.y += 1.0;
        } else if has_side(side, BOTTOM) {
            endp.sidemask = i32::from(BOTTOM);
            b.ur.y = c_max(b.ur.y, p.start.p.y);
            endp.set_boxes(&[b]);
            p.start.p.y -= 1.0;
        } else if has_side(side, LEFT) {
            endp.sidemask = i32::from(LEFT);
            b.ur.x = p.start.p.x;
            b.ll.y = nd.coord.y - nd.ht2;
            b.ur.y = p.start.p.y;
            endp.set_boxes(&[b]);
            p.start.p.x -= 1.0;
        } else {
            endp.sidemask = i32::from(RIGHT);
            b.ll.x = p.start.p.x;
            b.ll.y = nd.coord.y - nd.ht2;
            b.ur.y = p.start.p.y;
            endp.set_boxes(&[b]);
            p.start.p.x += 1.0;
        }
        clear_clip(gv, e, n, true);
        return Ok(());
    }
    let is_top = endp.sidemask == i32::from(TOP);
    if et == FLATEDGE && side != 0 {
        if has_side(side, TOP) {
            b.ll.y = c_min(b.ll.y, p.start.p.y);
            endp.set_boxes(&[b]);
            p.start.p.y += 1.0;
        } else if has_side(side, BOTTOM) {
            if is_top {
                b0.ur.y = nd.coord.y - nd.ht2;
                b0.ur.x = b.ur.x + 1.0;
                b0.ll.x = p.start.p.x;
                b0.ll.y = b0.ur.y - nd.half_ranksep;
                b.ll.x = nd.coord.x + nd.rw + FUDGE_2;
                b.ll.y = b0.ur.y;
                b.ur.y = nd.coord.y + nd.ht2;
                b.ur.x += 1.0;
                endp.set_boxes(&[b0, b]);
            } else {
                b.ur.y = c_max(b.ur.y, p.start.p.y);
                endp.set_boxes(&[b]);
            }
            p.start.p.y -= 1.0;
        } else if has_side(side, LEFT) {
            b.ur.x = p.start.p.x + 1.0;
            if is_top {
                b.ur.y = nd.coord.y + nd.ht2;
                b.ll.y = p.start.p.y - 1.0;
            } else {
                b.ll.y = nd.coord.y - nd.ht2;
                b.ur.y = p.start.p.y + 1.0;
            }
            endp.set_boxes(&[b]);
            p.start.p.x -= 1.0;
        } else {
            b.ll.x = p.start.p.x;
            if is_top {
                b.ur.y = nd.coord.y + nd.ht2;
                b.ll.y = p.start.p.y;
            } else {
                b.ll.y = nd.coord.y - nd.ht2;
                b.ur.y = p.start.p.y + 1.0;
            }
            endp.set_boxes(&[b]);
            p.start.p.x += 1.0;
        }
        clear_clip(gv, e, n, true);
        endp.sidemask = i32::from(side);
        return Ok(());
    }

    let side = if et == REGULAREDGE {
        i32::from(BOTTOM)
    } else {
        endp.sidemask
    };
    if shape_path(gv, n, &port, side, endp) {
        return Ok(());
    }
    endp.set_boxes(&[endp.nb]);
    match et {
        FLATEDGE if is_top => endp.boxes[0].ll.y = p.start.p.y,
        FLATEDGE => endp.boxes[0].ur.y = p.start.p.y,
        REGULAREDGE => {
            endp.boxes[0].ur.y = p.start.p.y;
            endp.sidemask = i32::from(BOTTOM);
            p.start.p.y -= 1.0;
        }
        _ => {}
    }
    Ok(())
}

/// Lets the shape of the node give the boxes (`pboxfn`). False when it does not.
fn shape_path(gv: &Gv, n: NodeId, port: &Port, side: i32, endp: &mut PathEnd) -> bool {
    let Some((mask, b)) = NodeView::new(gv, n).and_then(|view| view.path(port, side)) else {
        return false;
    };
    if mask == 0 {
        return false;
    }
    if let Some(b) = b {
        endp.set_boxes(&[b]);
    }
    endp.sidemask = mask;
    true
}

pub(crate) fn endpath(
    gv: &mut Gv,
    p: &mut Path,
    e: EdgeId,
    et: i32,
    endp: &mut PathEnd,
    merge: bool,
) -> GvResult<()> {
    let n = gv.aghead(e);
    if gv[e].head_port.dyna {
        gv[e].head_port = resolve_port(gv, n, gv.agtail(e), &gv[e].head_port);
    }
    let nd = Node::new(gv, n);
    let port = gv[e].head_port.clone();
    p.end.p = add_pointf(nd.coord, port.p);
    if merge {
        p.end.theta = conc_slope(gv, n)? + PI;
        if p.end.theta >= 2.0 * PI {
            // an assertion in C
            return Err(GvError::Failed(format!(
                "a merge point of concentrated edges has the angle {}",
                p.end.theta
            )));
        }
        p.end.constrained = true;
    } else if port.constrained {
        p.end.theta = port.theta;
        p.end.constrained = true;
    } else {
        p.end.constrained = false;
    }
    endp.np = p.end.p;
    let side = port.side;
    let mut b0 = Boxf::default();
    let mut b = endp.nb;
    if et == REGULAREDGE && gv[n].node_type == NORMAL && side != 0 {
        if has_side(side, TOP) {
            b.ll.y = c_min(b.ll.y, p.end.p.y);
            endp.set_boxes(&[b]);
            p.end.p.y += 1.0;
        } else if has_side(side, BOTTOM) {
            if p.end.p.x < nd.coord.x {
                // go left
                b0.ll.x = b.ll.x - 1.0;
                b0.ur.y = p.end.p.y;
                b0.ur.x = b.ur.x;
                b0.ll.y = nd.coord.y - nd.ht2 - nd.half_ranksep;
                b.ur.x = nd.coord.x - nd.lw - FUDGE_2;
                b.ll.y = b0.ur.y;
                b.ur.y = nd.coord.y + nd.ht2;
                b.ll.x -= 1.0;
            } else {
                b0.ll.x = b.ll.x;
                b0.ur.y = p.end.p.y;
                b0.ur.x = b.ur.x + 1.0;
                b0.ll.y = nd.coord.y - nd.ht2 - nd.half_ranksep;
                b.ll.x = nd.coord.x + nd.rw + FUDGE_2;
                b.ll.y = b0.ur.y;
                b.ur.y = nd.coord.y + nd.ht2;
                b.ur.x += 1.0;
            }
            endp.set_boxes(&[b0, b]);
            p.end.p.y -= 1.0;
        } else if has_side(side, LEFT) {
            b.ur.x = p.end.p.x;
            b.ur.y = nd.coord.y + nd.ht2;
            b.ll.y = p.end.p.y;
            endp.set_boxes(&[b]);
            p.end.p.x -= 1.0;
        } else {
            b.ll.x = p.end.p.x;
            b.ur.y = nd.coord.y + nd.ht2;
            b.ll.y = p.end.p.y;
            endp.set_boxes(&[b]);
            p.end.p.x += 1.0;
        }
        clear_clip(gv, e, n, false);
        endp.sidemask = i32::from(side);
        return Ok(());
    }
    let is_top = endp.sidemask == i32::from(TOP);
    if et == FLATEDGE && side != 0 {
        if has_side(side, TOP) {
            b.ll.y = c_min(b.ll.y, p.end.p.y);
            endp.set_boxes(&[b]);
            p.end.p.y += 1.0;
        } else if has_side(side, BOTTOM) {
            if is_top {
                b0.ll.x = b.ll.x - 1.0;
                b0.ur.y = nd.coord.y - nd.ht2;
                b0.ur.x = p.end.p.x;
                b0.ll.y = b0.ur.y - nd.half_ranksep;
                b.ur.x = nd.coord.x - nd.lw - 2.0;
                b.ll.y = b0.ur.y;
                b.ur.y = nd.coord.y + nd.ht2;
                b.ll.x -= 1.0;
                endp.set_boxes(&[b0, b]);
            } else {
                // The original uses the start here, not the end.
                b.ur.y = c_max(b.ur.y, p.start.p.y);
                endp.set_boxes(&[b]);
            }
            p.end.p.y -= 1.0;
        } else if has_side(side, LEFT) {
            b.ur.x = p.end.p.x + 1.0;
            if is_top {
                b.ur.y = nd.coord.y + nd.ht2;
                b.ll.y = p.end.p.y - 1.0;
            } else {
                b.ll.y = nd.coord.y - nd.ht2;
                b.ur.y = p.end.p.y + 1.0;
            }
            endp.set_boxes(&[b]);
            p.end.p.x -= 1.0;
        } else {
            b.ll.x = p.end.p.x - 1.0;
            if is_top {
                b.ur.y = nd.coord.y + nd.ht2;
                b.ll.y = p.end.p.y - 1.0;
            } else {
                b.ll.y = nd.coord.y - nd.ht2;
                b.ur.y = p.end.p.y;
            }
            endp.set_boxes(&[b]);
            p.end.p.x += 1.0;
        }
        clear_clip(gv, e, n, false);
        endp.sidemask = i32::from(side);
        return Ok(());
    }

    let side = if et == REGULAREDGE {
        i32::from(TOP)
    } else {
        endp.sidemask
    };
    if shape_path(gv, n, &port, side, endp) {
        return Ok(());
    }
    endp.set_boxes(&[endp.nb]);
    match et {
        FLATEDGE if is_top => endp.boxes[0].ll.y = p.end.p.y,
        FLATEDGE => endp.boxes[0].ur.y = p.end.p.y,
        REGULAREDGE => {
            endp.boxes[0].ll.y = p.end.p.y;
            endp.sidemask = i32::from(TOP);
            p.end.p.y += 1.0;
        }
        _ => {}
    }
    Ok(())
}

/// `makePortLabels`: add head and tail labels if necessary and update bounding box
pub(crate) fn make_port_labels(gv: &mut Gv, e: EdgeId) {
    /* Only use this if labelangle or labeldistance is set for the edge;
     * otherwise, handle with external labels.
     */
    if gv.syms.e_labelangle.is_none() && gv.syms.e_labeldistance.is_none() {
        return;
    }
    let root = gv.edge_root(e);
    for head_p in [true, false] {
        let label = if head_p {
            gv[e].head_label
        } else {
            gv[e].tail_label
        };
        if let Some(l) = label.filter(|&l| !gv[l].set)
            && place_portlabel(gv, e, head_p)
        {
            crate::shapes::update_bb(gv, root, l);
        }
    }
}

/// `endPoints`: extract the actual end points of the spline, where they touch the node
fn end_points(spl: &Splines) -> Option<(Pointf, Pointf)> {
    let first = spl.list.first()?;
    let p = if first.sflag != 0 {
        first.sp
    } else {
        *first.list.first()?
    };
    let last = spl.list.last()?;
    let q = if last.eflag != 0 {
        last.ep
    } else {
        *last.list.last()?
    };
    Some((p, q))
}

/// `polylineMidpoint`: find midpoint of polyline.
fn polyline_midpoint(spl: &Splines) -> Option<Pointf> {
    let segments = || {
        spl.list.iter().flat_map(|bz| {
            bz.list
                .iter()
                .step_by(3)
                .zip(bz.list.iter().skip(3).step_by(3))
        })
    };
    let mut length = 0.0;
    for (&pf, &qf) in segments() {
        length += dist(pf, qf);
    }
    length /= 2.0;
    for (&pf, &qf) in segments() {
        let d = dist(pf, qf);
        if d >= length {
            return Some(Pointf::new(
                (qf.x * length + pf.x * (d - length)) / d,
                (qf.y * length + pf.y * (d - length)) / d,
            ));
        }
        length -= d;
    }
    None
}

/// `edgeMidpoint`
pub(crate) fn edge_midpoint(gv: &Gv, g: GraphId, e: EdgeId) -> GvResult<Pointf> {
    let no_spline = || GvError::Failed("an edge without a spline has no middle".into());
    let et = gv[g].edge_type();
    let spl = gv[e].spl.as_deref().ok_or_else(no_spline)?;
    let (p, q) = end_points(spl).ok_or_else(no_spline)?;
    if approxeqpt(p, q, MILLIPOINT) {
        // degenerate spline
        return Ok(p);
    }
    if et == EDGETYPE_SPLINE || et == EDGETYPE_CURVED {
        return dotneato_closest(spl, mid_pointf(p, q));
    }
    // EDGETYPE_PLINE, EDGETYPE_ORTHO or EDGETYPE_LINE
    polyline_midpoint(spl).ok_or_else(no_spline)
}

/// `addEdgeLabels`: adds label, headlabel and taillabel. Updates bounding box. We use the endpoints of the spline.
pub(crate) fn add_edge_labels(gv: &mut Gv, e: EdgeId) {
    make_port_labels(gv, e);
}

/// `place_portlabel`: place the {head,tail}label (depending on head_p) of edge E
/// N.B. Assume edges are normalized, so tail is at spl->list[0].list[0] and head is at the last point of the last curve.
pub(crate) fn place_portlabel(gv: &mut Gv, e: EdgeId, head_p: bool) -> bool {
    if gv[e].edge_type == IGNORED {
        return false;
    }
    // add label here only if labelangle or labeldistance is defined; else, use external label
    let (angle, distance) = (gv.syms.e_labelangle, gv.syms.e_labeldistance);
    if gv.late_nnstring(e, angle).is_none() && gv.late_nnstring(e, distance).is_none() {
        return false;
    }
    let label = if head_p {
        gv[e].head_label
    } else {
        gv[e].tail_label
    };
    let (Some(l), Some(owner)) = (label, getsplinepoints(gv, e)) else {
        return false;
    };
    let Some((pe, pf)) = gv[owner]
        .spl
        .as_ref()
        .and_then(|spl| port_label_axis(spl, head_p))
    else {
        return false;
    };
    let radians = |deg: f64| deg / 180.0 * PI;
    let angle = (pf.y - pe.y).atan2(pf.x - pe.x)
        + radians(gv.late_double(e, angle, f64::from(PORT_LABEL_ANGLE), -180.0));
    let distance = f64::from(PORT_LABEL_DISTANCE) * gv.late_double(e, distance, 1.0, 0.0);
    let label = &mut gv[l];
    label.pos.x = pe.x + distance * angle.cos();
    label.pos.y = pe.y + distance * angle.sin();
    label.set = true;
    true
}

/// The first four points. C allocates a spline before it clips it, so that zeros follow when only one point is left.
fn first_curve(bz: &Bezier) -> [Pointf; 4] {
    std::array::from_fn(|i| bz.list.get(i).copied().unwrap_or_default())
}

/// The last four points. Of a spline with one point C reads what lies before it in memory; that is mostly zero.
fn last_curve(bz: &Bezier) -> [Pointf; 4] {
    let missing = 4usize.saturating_sub(bz.list.len());
    let first = bz.list.len().saturating_sub(4);
    std::array::from_fn(|i| {
        if i < missing {
            Pointf::default()
        } else {
            bz.list[first + i - missing]
        }
    })
}

/// The end of a spline, and a point next to it.
fn port_label_axis(spl: &Splines, head_p: bool) -> Option<(Pointf, Pointf)> {
    if head_p {
        let bez = spl.list.last()?;
        let last = *bez.list.last()?;
        if bez.eflag != 0 {
            return Some((bez.ep, last));
        }
        return Some((last, bezier(&last_curve(bez), 0.9).0));
    }
    let bez = spl.list.first()?;
    let first = *bez.list.first()?;
    if bez.sflag != 0 {
        return Some((bez.sp, first));
    }
    Some((first, bezier(&first_curve(bez), 0.1).0))
}

/// `getsplinepoints`: the edge whose `spl` has the points of `e`.
pub(crate) fn getsplinepoints(gv: &mut Gv, e: EdgeId) -> Option<EdgeId> {
    let mut le = e;
    while gv[le].spl.is_none() && gv[le].edge_type != NORMAL {
        let Some(orig) = gv[le].to_orig else { break };
        le = orig;
    }
    if gv[le].spl.is_none() {
        let message = format!(
            "getsplinepoints: no spline points available for edge ({},{})",
            gv.agnameof(gv.agtail(e)).as_str(),
            gv.agnameof(gv.aghead(e)).as_str()
        );
        gv.warn(message);
        return None;
    }
    Some(le)
}
