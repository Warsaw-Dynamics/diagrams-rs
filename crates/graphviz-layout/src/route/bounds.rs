/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, common/emit.c (`update_bb_bz`), common/geom.c (`ptToLine2`) and common/utils.c
//! (`dotneato_closest`, `compute_bb`).

use crate::graph::{Gv, GvError, GvResult};
use crate::model::{Boxf, GraphId, LabelId, Pointf, Splines, fmax, fmin};
use crate::shapes::geom::{POINTS_PER_INCH, add_pointf, dist2, sub_pointf};
use crate::shapes::utils::bezier;

/// `ptToLine2`: distance from point p to line a-b squared.
fn pt_to_line2(a: Pointf, b: Pointf, p: Pointf) -> f64 {
    const SMALL: f64 = 0.0000000001;
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let mut a2 = (p.y - a.y) * dx - (p.x - a.x) * dy;
    a2 *= a2; // square - ensures that it is positive
    if a2 < SMALL {
        return 0.0; // avoid 0/0 problems
    }
    a2 / (dx * dx + dy * dy)
}

/// Checks the size of the quadrilateral formed by four control points.
fn check_control_points(cp: &[Pointf; 4]) -> bool {
    /// maximum distance away from line, in points
    const HW: f64 = 2.0;
    let dis1 = pt_to_line2(cp[0], cp[3], cp[1]);
    let dis2 = pt_to_line2(cp[0], cp[3], cp[2]);
    dis1 < HW * HW && dis2 < HW * HW
}

/// `update_bb_bz`: extends a bounding box by a Bezier curve.
pub(crate) fn update_bb_bz(bb: &mut Boxf, cp: &[Pointf; 4]) {
    // The original calls itself for the halves. The work is bounded here, for control points far outside of any drawing.
    const MAX_SEGMENTS: usize = 100_000;
    let mut todo = vec![*cp];
    let mut segments = 0;
    while let Some(cp) = todo.pop() {
        segments += 1;
        // if any control point of the segment is outside the bounding box
        if !cp
            .iter()
            .any(|p| p.x > bb.ur.x || p.x < bb.ll.x || p.y > bb.ur.y || p.y < bb.ll.y)
        {
            continue;
        }
        // if the segment is sufficiently refined
        if check_control_points(&cp) || segments >= MAX_SEGMENTS {
            for p in cp {
                if p.x > bb.ur.x {
                    bb.ur.x = p.x;
                } else if p.x < bb.ll.x {
                    bb.ll.x = p.x;
                }
                if p.y > bb.ur.y {
                    bb.ur.y = p.y;
                } else if p.y < bb.ll.y {
                    bb.ll.y = p.y;
                }
            }
        } else {
            let (_, left, right) = bezier(&cp, 0.5);
            todo.push(right);
            todo.push(left);
        }
    }
}

/// `dotneato_closest`: a point of the spline near `pt`.
pub(crate) fn dotneato_closest(spl: &Splines, pt: Pointf) -> GvResult<Pointf> {
    let mut best: Option<(usize, usize, f64)> = None;
    for (i, bz) in spl.list.iter().enumerate() {
        for (j, &b) in bz.list.iter().enumerate() {
            let d2 = dist2(b, pt);
            if best.is_none_or(|(.., bestdist2)| d2 < bestdist2) {
                best = Some((i, j, d2));
            }
        }
    }
    let empty = || GvError::Failed("a spline has fewer than 4 control points".into());
    let (besti, mut bestj, _) = best.ok_or_else(empty)?;
    let bz = &spl.list[besti];
    /* Pick best Bézier. If bestj is the last point in the B-spline, decrement.
     * Then set j to be the first point in the corresponding Bézier by dividing
     * then multiplying be 3. Thus, 0,1,2 => 0; 3,4,5 => 3, etc.
     */
    if bz.list.len() == 1 {
        // C starts one point before the only one that is left of a clipped spline, and zeros follow it.
        return Ok(bezier(
            &[
                Pointf::default(),
                bz.list[0],
                Pointf::default(),
                Pointf::default(),
            ],
            0.5,
        )
        .0);
    }
    if bestj == bz.list.len() - 1 {
        bestj -= 1;
    }
    let j = 3 * (bestj / 3);
    let c: &[Pointf; 4] = bz.list[j..].first_chunk().ok_or_else(empty)?;
    let (mut low, mut high) = (0.0_f64, 1.0_f64);
    let mut dlow2 = dist2(c[0], pt);
    let mut dhigh2 = dist2(c[3], pt);
    loop {
        let t = (low + high) / 2.0;
        let (pt2, ..) = bezier(c, t);
        if (dlow2 - dhigh2).abs() < 1.0 || (high - low).abs() < 0.00001 {
            return Ok(pt2);
        }
        if dlow2 < dhigh2 {
            high = t;
            dhigh2 = dist2(pt2, pt);
        } else {
            low = t;
            dlow2 = dist2(pt2, pt);
        }
    }
}

/// `EXPANDBB`
pub(crate) fn expandbb(b0: &mut Boxf, b1: Boxf) {
    b0.ll.x = fmin(b0.ll.x, b1.ll.x);
    b0.ll.y = fmin(b0.ll.y, b1.ll.y);
    b0.ur.x = fmax(b0.ur.x, b1.ur.x);
    b0.ur.y = fmax(b0.ur.y, b1.ur.y);
}

/// `compute_bb`: the box around all nodes, splines, placed labels and clusters.
pub(crate) fn compute_bb(gv: &mut Gv, g: GraphId) {
    if gv.agnnodes(g) == 0 && gv[g].n_cluster() == 0 {
        // C computes an empty box here, but does not store it.
        return;
    }
    let int_max = f64::from(i32::MAX);
    gv[g].bb = Boxf {
        ll: Pointf::new(int_max, int_max),
        ur: Pointf::new(-int_max, -int_max),
    };
    let add_label = |gv: &mut Gv, lp: Option<LabelId>| {
        if let Some(lp) = lp.filter(|&lp| gv[lp].set) {
            crate::shapes::update_bb(gv, g, lp);
        }
    };
    for n in gv.agnodes(g) {
        let info = &gv[n];
        let s2 = Pointf::new((info.lw + info.rw) / 2.0, info.ht / 2.0);
        // `coord` of common/utils.c
        let center = info.pos.map_or(info.coord, |[x, y]| {
            Pointf::new(POINTS_PER_INCH * x, POINTS_PER_INCH * y)
        });
        let b = Boxf {
            ll: sub_pointf(center, s2),
            ur: add_pointf(center, s2),
        };
        expandbb(&mut gv[g].bb, b);
        let xlabel = gv[n].xlabel;
        add_label(gv, xlabel);
        for e in gv.agoutedges(g, n) {
            let mut bb = gv[g].bb;
            let info = &gv[e];
            let Some(spl) = &info.spl else { continue };
            for &p in spl.list.iter().flat_map(|bz| &bz.list) {
                expandbb(&mut bb, Boxf { ll: p, ur: p });
            }
            let labels = [info.label, info.head_label, info.tail_label, info.xlabel];
            gv[g].bb = bb;
            for lp in labels {
                add_label(gv, lp);
            }
        }
    }
    for c in gv[g].clust.clone() {
        let bf = gv[c].bb;
        expandbb(&mut gv[g].bb, bf);
    }
    let label = gv[g].label;
    add_label(gv, label);
}
