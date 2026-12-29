/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, lib/label/xlabels.c: places labels where they overlap little.

mod index;
mod rectangle;

use crate::cdt::DtTree;
use crate::graph::{GvError, GvResult};
use crate::model::{Boxf, LabelId, Point, Pointf};
use crate::pathplan::cmath::{fmax, fmin};
use index::RTree;
use rectangle::Rect;

/// `xlabel_t`
#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub(crate) struct Xlabel {
    /// Size of label (input)
    pub sz: Pointf,
    /// Position of lower-left corner of label (output)
    pub pos: Pointf,
    /// label in the graph
    pub lbl: Option<LabelId>,
    /// true if the position has been set (input/output)
    pub set: bool,
}

/// `object_t`
#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub(crate) struct Object {
    /// Position of lower-left corner of object
    pub pos: Pointf,
    /// Size of object; may be zero for a point
    pub sz: Pointf,
    /// Label attached to object
    pub lbl: Option<Xlabel>,
}

/// `label_params_t`
#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub(crate) struct LabelParams {
    /// Bounding box of all objects
    pub bb: Boxf,
    /// if true, all labels must be placed
    pub force: bool,
}

const XLXDENOM: f64 = 8.0;
const XLYDENOM: f64 = 2.0;
const XLNBR: usize = 9;
// indexes of neighbors in certain arrays
// the node of interest is usually in node 4
// 6 7 8
// 3 4 5
// 0 1 2
const XLPXPY: usize = 0;
const XLCXPY: usize = 1;
const XLNXPY: usize = 2;
const XLPXCY: usize = 3;
const XLNXCY: usize = 5;
const XLPXNY: usize = 6;
const XLCXNY: usize = 7;
const XLNXNY: usize = 8;

/// `BestPos_t`
#[derive(Clone, Copy)]
struct BestPos {
    n: i32,
    area: f64,
    pos: Pointf,
}

/// `XLabels_t`
struct XLabels<'a> {
    objs: &'a mut [Object],
    spdx: RTree,
    poll: &'a dyn Fn() -> GvResult<()>,
}

/// The objects a label meets, by the direction they are in.
type Intersections = [Option<usize>; XLNBR];

/// `xlhorder`: the order of the Hilbert curve that covers all objects
fn xlhorder(obj_bb: &Boxf) -> u32 {
    let order = fmax(obj_bb.ur.x, obj_bb.ur.y).round().log2().floor();
    // A logarithm of 0 or less becomes LONG_MIN in C, whose low half is 0.
    let low = if order.is_finite() {
        order as i64 as u32
    } else {
        0
    };
    low.wrapping_add(1)
}

/// `hd_hil_s_from_xy`: the length of the Hilbert curve of order `n` from the origin to `p`
///
/// from the site for the book Hacker's Delight by Henry S Warren, adapted from lams1.c
fn hd_hil_s_from_xy(p: Point, n: u32) -> u32 {
    let (mut x, mut y) = (p.x, p.y);
    let mut s: u32 = 0;
    for i in (0..n).rev() {
        let xi = x.wrapping_shr(i) & 1; /* Get bit i of x. */
        let yi = y.wrapping_shr(i) & 1; /* Get bit i of y. */
        s = s.wrapping_mul(4).wrapping_add((2 * xi + (xi ^ yi)) as u32); // Append two bits to s.

        x ^= y; /* These 3 lines swap */
        y ^= x & (yi - 1); /* x and y if yi = 0. */
        x ^= y;
        x ^= -xi & (yi - 1); /* Complement x and y if */
        y ^= -xi & (yi - 1); /* xi = 1 and yi = 0. */
    }
    s
}

/// `aabbaabb`: the area two rectangles share
fn aabbaabb(r: &Rect, s: &Rect) -> f64 {
    if !r.overlaps(s) {
        return 0.0;
    }
    /* rightmost left edge of the 2 rectangles */
    let iminx = fmax(r.boundary[0], s.boundary[0]);
    /* upmost bottom edge */
    let iminy = fmax(r.boundary[1], s.boundary[1]);
    /* leftmost right edge */
    let imaxx = fmin(r.boundary[2], s.boundary[2]);
    /* downmost top edge */
    let imaxy = fmin(r.boundary[3], s.boundary[3]);
    (imaxx - iminx) * (imaxy - iminy)
}

/// `lblenclosing`: whether the point `objp1` is inside the label
fn lblenclosing(xlp: &Xlabel, objp1: &Object) -> bool {
    objp1.pos.x > xlp.pos.x
        && objp1.pos.x < xlp.pos.x + xlp.sz.x
        && objp1.pos.y > xlp.pos.y
        && objp1.pos.y < xlp.pos.y + xlp.sz.y
}

fn rounded_rect(pos: Pointf, sz: Pointf) -> Rect {
    Rect {
        boundary: [
            pos.x.round(),
            pos.y.round(),
            (pos.x + sz.x).round(),
            (pos.y + sz.y).round(),
        ],
    }
}

/// `objp2rect`
fn objp2rect(op: &Object) -> Rect {
    rounded_rect(op.pos, op.sz)
}

/// `objplp2rect`
fn objplp2rect(lp: &Xlabel) -> Rect {
    rounded_rect(lp.pos, lp.sz)
}

/// `objplpmks`: encloses all places the label can take
fn objplpmks(objp: &Object) -> Rect {
    let p = objp.lbl.map_or(Pointf::default(), |lbl| lbl.sz);
    Rect {
        boundary: [
            (objp.pos.x - p.x).floor(),
            (objp.pos.y - p.y).floor(),
            (objp.pos.x + objp.sz.x + p.x).ceil(),
            (objp.pos.y + objp.sz.y + p.y).ceil(),
        ],
    }
}

/// `getintrsxi`: the position `cp` takes among the intersections
fn getintrsxi(op: &Object, cp: &Object) -> Option<usize> {
    // Where cp has no label C reads through NULL. It does not get there: a label that is being placed is not set.
    if !op.lbl.is_some_and(|lp| lp.set) || !cp.lbl.is_some_and(|clp| clp.set) {
        return None;
    }
    if (op.pos.x == 0.0 && op.pos.y == 0.0) || (cp.pos.x == 0.0 && cp.pos.y == 0.0) {
        return None;
    }
    let by_x = |less, equal, greater| {
        if cp.pos.x < op.pos.x {
            less
        } else if cp.pos.x > op.pos.x {
            greater
        } else {
            equal
        }
    };
    if cp.pos.y < op.pos.y {
        return by_x(Some(XLPXPY), Some(XLCXPY), Some(XLNXPY));
    }
    if cp.pos.y > op.pos.y {
        return by_x(Some(XLPXNY), Some(XLCXNY), Some(XLNXNY));
    }
    by_x(Some(XLPXCY), None, Some(XLNXCY))
}

impl XLabels<'_> {
    fn label(&self, i: usize) -> Xlabel {
        self.objs[i].lbl.unwrap_or_default()
    }

    /// `recordointrsx` and `recordlintrsx`, which are the same
    fn record(&self, op: usize, cp: usize, rp: &Rect, a: f64, intrsx: &mut Intersections) -> f64 {
        let i = getintrsxi(&self.objs[op], &self.objs[cp]).unwrap_or(XLNXCY);
        if let Some(old) = intrsx[i] {
            let old = &self.objs[old];
            let mut maxa = 0.0;
            /* keep maximally overlapping object */
            let sa = aabbaabb(rp, &objp2rect(old));
            if sa > a {
                maxa = sa;
            }
            /*keep maximally overlapping label */
            if let Some(lbl) = &old.lbl {
                let sa = aabbaabb(rp, &objplp2rect(lbl));
                if sa > a {
                    maxa = fmax(sa, maxa);
                }
            }
            if maxa > 0.0 {
                return maxa;
            }
        }
        intrsx[i] = Some(cp);
        a
    }

    /// `xlintersections`: the objects and labels the label of `objp` meets where it is now
    fn intersections(&self, objp: usize, intrsx: &mut Intersections) -> GvResult<BestPos> {
        let lp = self.label(objp);
        let mut bp = BestPos {
            n: 0,
            area: 0.0,
            pos: lp.pos,
        };
        for (i, obj) in self.objs.iter().enumerate() {
            if i == objp || (obj.sz.x > 0.0 && obj.sz.y > 0.0) {
                continue;
            }
            if obj.sz.x != 0.0 || obj.sz.y != 0.0 {
                // C stops at an assertion here.
                let what = format!(
                    "label: an object of size {:?} is neither a point nor a rectangle",
                    obj.sz
                );
                return Err(GvError::Failed(what));
            }
            if lblenclosing(&lp, obj) {
                bp.n += 1;
            }
        }

        let rect = objplp2rect(&lp);
        for cp in self.spdx.search(&rect) {
            if cp == objp {
                continue;
            }
            /*label-object intersect */
            let a = aabbaabb(&rect, &objp2rect(&self.objs[cp]));
            if a > 0.0 {
                bp.area += self.record(objp, cp, &rect, a, intrsx);
                bp.n += 1;
            }
            /*label-label intersect */
            let Some(clp) = self.objs[cp].lbl.filter(|clp| clp.set) else {
                continue;
            };
            let a = aabbaabb(&rect, &objplp2rect(&clp));
            if a > 0.0 {
                bp.area += self.record(objp, cp, &rect, a, intrsx);
                bp.n += 1;
            }
        }
        Ok(bp)
    }

    fn move_to(&mut self, i: usize, pos: Pointf) {
        if let Some(lbl) = &mut self.objs[i].lbl {
            lbl.pos = pos;
        }
    }

    /// Moves the label of `i` to `pos`; true when it meets nothing there. `bp` keeps the best place so far.
    fn try_place(
        &mut self,
        i: usize,
        pos: Pointf,
        bp: &mut Option<BestPos>,
        intrsx: &mut Intersections,
    ) -> GvResult<bool> {
        (self.poll)()?;
        self.move_to(i, pos);
        let nbp = self.intersections(i, intrsx)?;
        if nbp.n == 0 || bp.is_none_or(|bp| nbp.area < bp.area) {
            *bp = Some(nbp);
        }
        Ok(nbp.n == 0)
    }

    /// `xladjust`: finds a label position. The first places stand in the order of preference.
    fn adjust(&mut self, i: usize) -> GvResult<BestPos> {
        let Object { pos, sz, .. } = self.objs[i];
        let lsz = self.label(i).sz;
        let incr = Pointf::new(
            (2.0 * lsz.x + sz.x) / XLXDENOM,
            (2.0 * lsz.y + sz.y) / XLYDENOM,
        );
        let (left, right) = (pos.x - lsz.x, pos.x + sz.x);
        let (bottom, top) = (pos.y - lsz.y, pos.y + sz.y);
        let mut intrsx = [None; XLNBR];
        let mut best = None;

        let places = [
            (left, top),
            (left, pos.y),
            (left, bottom),
            (pos.x, top),
            (pos.x, bottom),
            (right, top),
            (right, pos.y),
            (right, bottom),
        ];
        for (x, y) in places {
            if self.try_place(i, Pointf::new(x, y), &mut best, &mut intrsx)? {
                return Ok(best_of(best));
            }
        }

        let is_met = |intrsx: &Intersections, any_of: &[usize]| {
            any_of.iter().any(|&at| intrsx[at].is_some())
        };
        /*sliding from top left */
        if is_met(&intrsx, &[XLPXNY, XLCXNY, XLNXNY, XLPXCY, XLPXPY]) {
            if !is_met(&intrsx, &[XLCXNY, XLNXNY]) {
                /* slide along upper edge */
                let mut x = left;
                while x <= right {
                    if self.try_place(i, Pointf::new(x, top), &mut best, &mut intrsx)? {
                        return Ok(best_of(best));
                    }
                    x = step(x, incr.x)?;
                }
            }
            if !is_met(&intrsx, &[XLPXCY, XLPXPY]) {
                /* slide down left edge */
                let mut y = top;
                while y >= bottom {
                    if self.try_place(i, Pointf::new(left, y), &mut best, &mut intrsx)? {
                        return Ok(best_of(best));
                    }
                    y = step(y, -incr.y)?;
                }
            }
        }

        /*sliding from bottom right */
        // Where a label stays without a place, later labels are still compared with where it was tried last.
        self.move_to(i, Pointf::new(right, bottom));
        if is_met(&intrsx, &[XLNXPY, XLCXPY, XLPXPY, XLNXCY, XLNXNY]) {
            if !is_met(&intrsx, &[XLCXPY, XLPXPY]) {
                /* slide along lower edge */
                let mut x = right;
                while x >= left {
                    if self.try_place(i, Pointf::new(x, bottom), &mut best, &mut intrsx)? {
                        return Ok(best_of(best));
                    }
                    x = step(x, -incr.x)?;
                }
                self.move_to(i, Pointf::new(x, bottom));
            }
            if !is_met(&intrsx, &[XLNXCY, XLNXNY]) {
                /* slide up right edge */
                let mut y = bottom;
                while y <= top {
                    if self.try_place(i, Pointf::new(right, y), &mut best, &mut intrsx)? {
                        return Ok(best_of(best));
                    }
                    y = step(y, incr.y)?;
                }
                self.move_to(i, Pointf::new(right, y));
            }
        }
        Ok(best_of(best))
    }
}

fn best_of(best: Option<BestPos>) -> BestPos {
    best.unwrap_or(BestPos {
        n: 0,
        area: 0.0,
        pos: Pointf::default(),
    })
}

/// The next place of a sliding label. Where a step has no effect C never ends.
fn step(at: f64, by: f64) -> GvResult<f64> {
    let next = at + by;
    if next == at {
        return Err(GvError::Failed(format!(
            "a label cannot slide from {at} by {by}"
        )));
    }
    Ok(next)
}

/// `xlinitialize`: loads the rtree in hilbert space filling curve order
fn load(objs: &[Object], obj_bb: &Boxf, poll: &dyn Fn() -> GvResult<()>) -> GvResult<RTree> {
    let order = xlhorder(obj_bb);
    let mut hdx = DtTree::new();
    let mut rects = Vec::with_capacity(objs.len());
    for objp in objs {
        poll()?;
        let rect = objplpmks(objp);
        let b = rect.boundary;
        /* center of the labeling area */
        let x = b[0] + (b[2] - b[0]) / 2.0;
        let y = b[1] + (b[3] - b[1]) / 2.0;
        let ints = f64::from(i32::MIN)..=f64::from(i32::MAX);
        if !ints.contains(&x) || !ints.contains(&y) || b[0] > b[2] || b[1] > b[3] {
            let (pos, sz) = (objp.pos, objp.sz);
            let what = format!("a label cannot be placed at an object at {pos:?} of size {sz:?}");
            return Err(GvError::Failed(what));
        }
        let key = hd_hil_s_from_xy(
            Point {
                x: x as i32,
                y: y as i32,
            },
            order,
        ) as i32;
        hdx.insert_in_bag(key, |other| key.cmp(other));
        rects.push(rect);
    }
    let mut spdx = RTree::new();
    let mut op = hdx.dtflatten();
    while let Some(i) = op {
        poll()?;
        spdx.insert(rects[i], i)?;
        op = hdx.dtlink(i);
    }
    Ok(spdx)
}

/// `placeLabels`: places the labels near their objects so that they meet no object and no other label, if possible. An
/// object that is a point meets nothing. Labels with a position are `set` afterwards; with `force` that is all of them.
///
/// False when some label has no place without overlap.
pub(crate) fn place_labels(
    objs: &mut [Object],
    params: &LabelParams,
    poll: &dyn Fn() -> GvResult<()>,
) -> GvResult<bool> {
    let spdx = load(objs, &params.bb, poll)?;
    let mut xlp = XLabels { objs, spdx, poll };
    let mut all_placed = true;
    for i in 0..xlp.objs.len() {
        if xlp.objs[i].lbl.is_none() {
            continue;
        }
        let bp = xlp.adjust(i)?;
        let is_placed = bp.n == 0 || bp.area == 0.0 || params.force;
        all_placed &= is_placed;
        if let Some(lbl) = xlp.objs[i].lbl.as_mut().filter(|_| is_placed) {
            lbl.pos = bp.pos;
            lbl.set = true;
        }
    }
    Ok(all_placed)
}

#[cfg(test)]
mod tests;
