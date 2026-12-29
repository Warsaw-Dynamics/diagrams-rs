/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, lib/ortho/partition.c: divides the space around the nodes into rectangles.

use std::ops::Sub;

use super::trapezoid::{
    Segment, Trap, construct_trapezoids, equal_to, fp_equal, greater_than, is_valid_trap,
};
use crate::graph::{GvError, GvResult};
use crate::model::{Boxf, Pointf};
use crate::pathplan::cmath::{Rand48, fmax, fmin};

const C_EPS: f64 = 1.0e-7;

/// for traverse-direction
#[derive(Clone, Copy, PartialEq)]
enum Dir {
    FromUp,
    FromDn,
}

/// Which coordinate decomposition the segments are for (`flip`)
#[derive(Clone, Copy, PartialEq)]
enum Flip {
    No,
    Yes,
}

/// `monchain_t`: an element of the circularly linked lists that describe the monotone polygons
#[derive(Clone, Copy, Default)]
struct MonChain {
    vnum: usize,
    next: usize,
    prev: usize,
}

/// `vertexchain_t`
#[derive(Clone, Copy, Default)]
struct VertexChain {
    pt: Pointf,
    /// next vertices for the 4 chains, 0 for none
    vnext: [usize; 4],
    /// position of v in the 4 chains
    vpos: [usize; 4],
    nextfree: usize,
}

/// `convert`
fn convert(bb: &Boxf, flip: Flip, is_ccw: bool) -> [Pointf; 4] {
    let lower_right = Pointf::new(bb.ur.x, bb.ll.y);
    let upper_left = Pointf::new(bb.ll.x, bb.ur.y);
    let pts = if is_ccw {
        [bb.ll, lower_right, bb.ur, upper_left]
    } else {
        [bb.ll, upper_left, bb.ur, lower_right]
    };
    if flip == Flip::Yes {
        // `perp`
        return pts.map(|p| Pointf::new(-p.y, p.x));
    }
    pts
}

/// `genSegments` with `store`: the borders of `bb` and the cells, counted from 1. What trapezoid.c keeps in a segment stays.
fn gen_segments(cells: &[Boxf], bb: &Boxf, seg: &mut [Segment], flip: Flip) {
    let boxes = std::iter::once((bb, true)).chain(cells.iter().map(|cell| (cell, false)));
    for (at, (bb, is_ccw)) in boxes.enumerate() {
        let first = 4 * at + 1;
        let pts = convert(bb, flip, is_ccw);
        for j in 0..4 {
            let s = &mut seg[first + j];
            s.next = first + (j + 1) % 4;
            s.prev = first + (j + 3) % 4;
            s.is_inserted = false;
            s.v0 = pts[j];
            s.v1 = pts[(j + 1) % 4];
        }
    }
}

/// `generateRandomOrdering`: a random permutation of the segments 1..n
fn generate_random_ordering(n: usize, random: &mut Rand48) -> Vec<usize> {
    let mut permute: Vec<usize> = (1..=n).collect();
    for i in 0..n {
        let j = (i as f64 + random.next() * (n - i) as f64) as usize;
        if j != i {
            permute.swap(i, j.min(n - 1));
        }
    }
    permute
}

/// `inside_polygon`: returns true if the trapezoid lies inside the polygon
fn inside_polygon(t: &Trap, seg: &[Segment]) -> bool {
    if !t.is_valid || t.lseg == 0 || t.rseg == 0 {
        return false;
    }
    let is_triangle = (!is_valid_trap(t.u0) && !is_valid_trap(t.u1))
        || (!is_valid_trap(t.d0) && !is_valid_trap(t.d1));
    is_triangle && greater_than(seg[t.rseg].v1, seg[t.rseg].v0)
}

/// `get_angle`
fn get_angle(vp0: Pointf, vpnext: Pointf, vp1: Pointf) -> f64 {
    let v0 = vpnext.sub(vp0);
    let v1 = vp1.sub(vp0);
    let dot = v0.x * v1.x + v0.y * v1.y;
    let (len0, len1) = (v0.x.hypot(v0.y), v1.x.hypot(v1.y));
    if v0.x * v1.y - v1.x * v0.y >= 0.0 {
        /* sine is positive */
        return dot / len0 / len1;
    }
    -dot / len0 / len1 - 2.0
}

fn failed(what: &str) -> GvError {
    GvError::Failed(format!("ortho: {what}"))
}

/// A call of `traverse_polygon` that is still to be made.
#[derive(Clone, Copy)]
struct Visit {
    mcur: usize,
    trnum: usize,
    from: usize,
    dir: Dir,
}

/// What `monotonate_trapezoids` shares with the functions it calls.
struct Monotonator<'a> {
    seg: &'a [Segment],
    tr: &'a [Trap],
    vert: Vec<VertexChain>,
    chain: Vec<MonChain>,
    /// `mon`: contains position of any vertex in the monotone chain for the polygon
    mon: Vec<usize>,
    flip: Flip,
}

impl Monotonator<'_> {
    /// `get_vertex_positions` for one end: the chain to use for `v0`
    fn get_vertex_position(&self, v0: usize, v1: usize) -> usize {
        /* Scan from (v0, v1) rightwards till you hit the first segment starting from v0. */
        /* That chain is the chain of our interest */
        let vp0 = &self.vert[v0];
        let mut angle = -4.0;
        let mut tp = 0;
        for i in 0..4 {
            if vp0.vnext[i] == 0 {
                continue;
            }
            let temp = get_angle(vp0.pt, self.vert[vp0.vnext[i]].pt, self.vert[v1].pt);
            if temp > angle {
                angle = temp;
                tp = i;
            }
        }
        tp
    }

    /// `make_new_monotone_poly`: splits the polygon `mcur` into two using the diagonal (v0, v1), which are in
    /// anti-clockwise order with respect to `mcur`
    fn make_new_monotone_poly(&mut self, mcur: usize, v0: usize, v1: usize) -> GvResult<usize> {
        let ip = self.get_vertex_position(v0, v1);
        let iq = self.get_vertex_position(v1, v0);
        let p = self.vert[v0].vpos[ip];
        let q = self.vert[v1].vpos[iq];

        /* At this stage, we have got the positions of v0 and v1 in the */
        /* desired chain. Now modify the linked lists */
        let i = self.chain.len(); /* for the new list */
        let j = i + 1;
        self.chain.push(MonChain {
            vnum: v0,
            ..MonChain::default()
        });
        self.chain.push(MonChain {
            vnum: v1,
            ..MonChain::default()
        });
        let chain = &mut self.chain;
        chain[i].next = chain[p].next;
        let next = chain[p].next;
        chain[next].prev = i;
        chain[i].prev = j;
        chain[j].next = i;
        chain[j].prev = chain[q].prev;
        let prev = chain[q].prev;
        chain[prev].next = j;

        chain[p].next = q;
        chain[q].prev = p;

        let (nf0, nf1) = (self.vert[v0].nextfree, self.vert[v1].nextfree);
        if nf0 >= 4 || nf1 >= 4 {
            // C writes over what follows in memory.
            return Err(failed("more than 4 polygons meet in a point"));
        }
        self.vert[v0].vnext[ip] = v1;

        self.vert[v0].vpos[nf0] = i;
        self.vert[v0].vnext[nf0] = self.chain[self.chain[i].next].vnum;
        self.vert[v1].vpos[nf1] = j;
        self.vert[v1].vnext[nf1] = v0;

        self.vert[v0].nextfree += 1;
        self.vert[v1].nextfree += 1;

        self.mon[mcur] = p;
        self.mon.push(i);
        Ok(self.mon.len() - 1)
    }

    fn neighbour(&self, t: usize) -> GvResult<&Trap> {
        self.tr
            .get(t)
            .ok_or_else(|| failed("a trapezoid has no neighbour where one must be"))
    }

    /// The box of a trapezoid whose sides are upright, in the coordinates of the drawing.
    fn box_of(&self, t: &Trap) -> Option<Boxf> {
        let (lseg, rseg) = (&self.seg[t.lseg], &self.seg[t.rseg]);
        let is_box = t.hi.y > t.lo.y + C_EPS
            && fp_equal(lseg.v0.x, lseg.v1.x)
            && fp_equal(rseg.v0.x, rseg.v1.x);
        if !is_box {
            return None;
        }
        Some(if self.flip == Flip::Yes {
            Boxf {
                ll: Pointf::new(t.lo.y, -rseg.v0.x),
                ur: Pointf::new(t.hi.y, -lseg.v0.x),
            }
        } else {
            Boxf {
                ll: Pointf::new(lseg.v0.x, t.lo.y),
                ur: Pointf::new(rseg.v0.x, t.hi.y),
            }
        })
    }

    /// The part of `traverse_polygon` before it calls itself: the calls it makes, in their order.
    fn visit(&mut self, v: Visit) -> GvResult<[Option<Visit>; 4]> {
        use Dir::{FromDn, FromUp};
        let Visit {
            mcur,
            trnum,
            from,
            dir,
        } = v;
        let t = *self.neighbour(trnum)?;
        let Trap {
            u0,
            u1,
            d0,
            d1,
            lseg,
            rseg,
            ..
        } = t;
        let up = |mcur, trnum| {
            Some(Visit {
                mcur,
                trnum,
                from: v.trnum,
                dir: FromUp,
            })
        };
        let dn = |mcur, trnum| {
            Some(Visit {
                mcur,
                trnum,
                from: v.trnum,
                dir: FromDn,
            })
        };
        let has = is_valid_trap;

        /* We have much more information available here. */
        /* rseg: goes upwards   */
        /* lseg: goes downwards */

        /* Initially assume that dir = TR_FROM_DN (from the left) */
        /* Switch v0 and v1 if necessary afterwards */

        /* special cases for triangles with cusps at the opposite ends. */
        /* take care of this first */
        if !has(u0) && !has(u1) {
            if has(d0) && has(d1) {
                // downward opening triangle
                let v0 = self.neighbour(d1)?.lseg;
                let v1 = lseg;
                if from == d1 {
                    let mnew = self.make_new_monotone_poly(mcur, v1, v0)?;
                    return Ok([up(mcur, d1), up(mnew, d0), None, None]);
                }
                let mnew = self.make_new_monotone_poly(mcur, v0, v1)?;
                return Ok([up(mcur, d0), up(mnew, d1), None, None]);
            }
            /* Just traverse all neighbours */
            return Ok([dn(mcur, u0), dn(mcur, u1), up(mcur, d0), up(mcur, d1)]);
        }
        if !has(d0) && !has(d1) {
            if has(u0) && has(u1) {
                // upward opening triangle
                let v0 = rseg;
                let v1 = self.neighbour(u0)?.rseg;
                if from == u1 {
                    let mnew = self.make_new_monotone_poly(mcur, v1, v0)?;
                    return Ok([dn(mcur, u1), dn(mnew, u0), None, None]);
                }
                let mnew = self.make_new_monotone_poly(mcur, v0, v1)?;
                return Ok([dn(mcur, u0), dn(mnew, u1), None, None]);
            }
            /* Just traverse all neighbours */
            return Ok([dn(mcur, u0), dn(mcur, u1), up(mcur, d0), up(mcur, d1)]);
        }
        let seg = self.seg;
        if has(u0) && has(u1) {
            if has(d0) && has(d1) {
                // downward + upward cusps
                let v0 = self.neighbour(d1)?.lseg;
                let v1 = self.neighbour(u0)?.rseg;
                if (dir == FromDn && d1 == from) || (dir == FromUp && u1 == from) {
                    let mnew = self.make_new_monotone_poly(mcur, v1, v0)?;
                    return Ok([dn(mcur, u1), up(mcur, d1), dn(mnew, u0), up(mnew, d0)]);
                }
                let mnew = self.make_new_monotone_poly(mcur, v0, v1)?;
                return Ok([dn(mcur, u0), up(mcur, d0), dn(mnew, u1), up(mnew, d1)]);
            }
            /* only downward cusp */
            if equal_to(t.lo, seg[lseg].v1) {
                let v0 = self.neighbour(u0)?.rseg;
                let v1 = seg[lseg].next;
                if dir == FromUp && u0 == from {
                    let mnew = self.make_new_monotone_poly(mcur, v1, v0)?;
                    return Ok([dn(mcur, u0), up(mnew, d0), dn(mnew, u1), up(mnew, d1)]);
                }
                let mnew = self.make_new_monotone_poly(mcur, v0, v1)?;
                return Ok([dn(mcur, u1), up(mcur, d0), up(mcur, d1), dn(mnew, u0)]);
            }
            let v0 = rseg;
            let v1 = self.neighbour(u0)?.rseg;
            if dir == FromUp && u1 == from {
                let mnew = self.make_new_monotone_poly(mcur, v1, v0)?;
                return Ok([dn(mcur, u1), up(mnew, d1), up(mnew, d0), dn(mnew, u0)]);
            }
            let mnew = self.make_new_monotone_poly(mcur, v0, v1)?;
            return Ok([dn(mcur, u0), up(mcur, d0), up(mcur, d1), dn(mnew, u1)]);
        }
        // no downward cusp
        if has(d0) && has(d1) {
            // only upward cusp
            let v0 = self.neighbour(d1)?.lseg;
            if equal_to(t.hi, seg[lseg].v0) {
                let v1 = lseg;
                if !(dir == FromDn && d0 == from) {
                    let mnew = self.make_new_monotone_poly(mcur, v1, v0)?;
                    return Ok([dn(mcur, u1), up(mcur, d1), dn(mcur, u0), up(mnew, d0)]);
                }
                let mnew = self.make_new_monotone_poly(mcur, v0, v1)?;
                return Ok([up(mcur, d0), dn(mnew, u0), dn(mnew, u1), up(mnew, d1)]);
            }
            let v1 = seg[rseg].next;
            if dir == FromDn && d1 == from {
                let mnew = self.make_new_monotone_poly(mcur, v1, v0)?;
                return Ok([up(mcur, d1), dn(mnew, u1), dn(mnew, u0), up(mnew, d0)]);
            }
            let mnew = self.make_new_monotone_poly(mcur, v0, v1)?;
            return Ok([dn(mcur, u0), up(mcur, d0), dn(mcur, u1), up(mnew, d1)]);
        }
        /* no cusp */
        let ends = if equal_to(t.hi, seg[lseg].v0) && equal_to(t.lo, seg[rseg].v0) {
            Some((rseg, lseg))
        } else if equal_to(t.hi, seg[rseg].v1) && equal_to(t.lo, seg[lseg].v1) {
            Some((seg[rseg].next, seg[lseg].next))
        } else {
            None
        };
        let Some((v0, v1)) = ends else {
            /* no split possible */
            return Ok([dn(mcur, u0), up(mcur, d0), dn(mcur, u1), up(mcur, d1)]);
        };
        if dir == FromUp {
            let mnew = self.make_new_monotone_poly(mcur, v1, v0)?;
            return Ok([dn(mcur, u0), dn(mcur, u1), up(mnew, d1), up(mnew, d0)]);
        }
        let mnew = self.make_new_monotone_poly(mcur, v0, v1)?;
        Ok([up(mcur, d1), up(mcur, d0), dn(mnew, u0), dn(mnew, u1)])
    }

    /// `traverse_polygon`: visits all the trapezoids. The recursion is a stack here.
    fn traverse_polygon(&mut self, start: Visit) -> GvResult<Vec<Boxf>> {
        let mut decomp = Vec::new();
        let mut visited = vec![false; self.tr.len()];
        let mut todo = vec![start];
        while let Some(v) = todo.pop() {
            if !is_valid_trap(v.trnum) {
                continue;
            }
            match visited.get_mut(v.trnum) {
                Some(is_visited) if *is_visited => continue,
                Some(is_visited) => *is_visited = true,
                None => return Err(failed("a trapezoid has no neighbour where one must be")),
            }
            decomp.extend(self.box_of(&self.tr[v.trnum]));
            let calls = self.visit(v)?;
            todo.extend(calls.into_iter().rev().flatten());
        }
        Ok(decomp)
    }
}

/// `monotonate_trapezoids`: the boxes the trapezoids make up
fn monotonate_trapezoids(
    nsegs: usize,
    seg: &[Segment],
    tr: &[Trap],
    flip: Flip,
) -> GvResult<Vec<Boxf>> {
    /* First locate a trapezoid which lies inside the polygon */
    /* and which is triangular */
    let Some(tr_start) = tr.iter().position(|t| inside_polygon(t, seg)) else {
        return Err(failed("no trapezoid is inside the polygon"));
    };
    /* Initialise the mon data-structure and start spanning all the */
    /* trapezoids within the polygon */
    let mut chain = vec![MonChain::default()];
    let mut vert = vec![VertexChain::default()];
    for (i, s) in seg.iter().enumerate().take(nsegs + 1).skip(1) {
        chain.push(MonChain {
            prev: s.prev,
            next: s.next,
            vnum: i,
        });
        vert.push(VertexChain {
            pt: s.v0,
            vnext: [s.next, 0, 0, 0],
            vpos: [i, 0, 0, 0],
            nextfree: 1,
        });
    }
    /* position of any vertex in the first chain  */
    let mut m = Monotonator {
        seg,
        tr,
        vert,
        chain,
        mon: vec![1],
        flip,
    };

    /* traverse the polygon */
    let Trap { u0, d0, .. } = tr[tr_start];
    if is_valid_trap(u0) {
        return m.traverse_polygon(Visit {
            mcur: 0,
            trnum: tr_start,
            from: u0,
            dir: Dir::FromUp,
        });
    }
    if is_valid_trap(d0) {
        return m.traverse_polygon(Visit {
            mcur: 0,
            trnum: tr_start,
            from: d0,
            dir: Dir::FromDn,
        });
    }
    Ok(Vec::new())
}

/// `rectIntersect`
fn rect_intersect(r0: &Boxf, r1: &Boxf) -> Option<Boxf> {
    let d = Boxf {
        ll: Pointf::new(fmax(r0.ll.x, r1.ll.x), fmax(r0.ll.y, r1.ll.y)),
        ur: Pointf::new(fmin(r0.ur.x, r1.ur.x), fmin(r0.ur.y, r1.ur.y)),
    };
    let is_empty = d.ll.x >= d.ur.x || d.ll.y >= d.ur.y;
    (!is_empty).then_some(d)
}

/// The maze needs memory for every rectangle.
const MAX_RECTS: usize = 1 << 21;

/// `partition`: partitions space around cells (nodes) into rectangular tiles. `None` when that fails.
pub(super) fn partition(
    cells: &[Boxf],
    bb: &Boxf,
    poll: &dyn Fn() -> GvResult<()>,
) -> GvResult<Option<Vec<Boxf>>> {
    let nsegs = 4 * (cells.len() + 1);
    let mut segs = vec![Segment::default(); nsegs + 1];
    // The second permutation goes on with the numbers of the first.
    let mut random = Rand48::new(173);
    let mut decomps = Vec::with_capacity(2);
    for flip in [Flip::No, Flip::Yes] {
        gen_segments(cells, bb, &mut segs, flip);
        let permute = generate_random_ordering(nsegs, &mut random);
        let Some(traps) = construct_trapezoids(&mut segs, &permute, poll)? else {
            return Ok(None);
        };
        decomps.push(monotonate_trapezoids(nsegs, &segs, &traps, flip)?);
    }
    let mut rs = Vec::new();
    for vert in &decomps[1] {
        poll()?;
        rs.extend(
            decomps[0]
                .iter()
                .filter_map(|hor| rect_intersect(vert, hor)),
        );
        if rs.len() > MAX_RECTS {
            return Err(GvError::Limit(format!(
                "orthogonal edges need more than {MAX_RECTS} rectangles"
            )));
        }
    }
    // An empty list is a null pointer in C, which the caller takes for a failure.
    Ok((!rs.is_empty()).then_some(rs))
}
