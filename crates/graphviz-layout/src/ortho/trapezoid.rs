/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, lib/ortho/trapezoid.c and trap.h.

#![allow(clippy::neg_cmp_op_on_partial_ord)] // as in C, for coordinates that are not numbers

use crate::graph::{GvError, GvResult};
use crate::model::Pointf;
use crate::pathplan::cmath::to_int;

/// `segment_t`
#[derive(Clone, Copy, Default)]
pub(super) struct Segment {
    pub v0: Pointf,
    pub v1: Pointf,
    pub is_inserted: bool,
    /// root nodes in Q
    root0: usize,
    root1: usize,
    /// Next logical segment
    pub next: usize,
    /// Previous segment
    pub prev: usize,
}

/// `trap_t`
#[derive(Clone, Copy, Default)]
pub(super) struct Trap {
    /// two adjoining segments, 0 for none
    pub lseg: usize,
    pub rseg: usize,
    /// max/min y-values
    pub hi: Pointf,
    pub lo: Pointf,
    pub u0: usize,
    pub u1: usize,
    pub d0: usize,
    pub d1: usize,
    /// pointer to corresponding in Q
    sink: usize,
    usave: usize,
    uside: Side,
    pub is_valid: bool,
}

#[derive(Clone, Copy, PartialEq, Default)]
enum Side {
    #[default]
    None,
    Left,
    Right,
}

/// An unset trapezoid; 0 is one too.
const NOTRAP: usize = usize::MAX;

/// `is_valid_trap`
pub(super) fn is_valid_trap(index: usize) -> bool {
    index != 0 && index != NOTRAP
}

fn failed(what: &str) -> GvError {
    GvError::Failed(format!("ortho: {what}"))
}

/// `traps_t` and `qnodes_t`: C checks the index of every access and aborts.
struct List<T>(Vec<T>);

impl<T: Copy + Default> List<T> {
    fn get(&self, at: usize) -> GvResult<T> {
        self.0
            .get(at)
            .copied()
            .ok_or_else(|| failed("a trapezoid has no neighbour where one must be"))
    }

    fn at(&mut self, at: usize) -> GvResult<&mut T> {
        self.0
            .get_mut(at)
            .ok_or_else(|| failed("a trapezoid has no neighbour where one must be"))
    }

    /// `newnode` and `newtrap`
    fn add(&mut self) -> usize {
        self.0.push(T::default());
        self.0.len() - 1
    }
}

const C_EPS: f64 = 1.0e-7;

pub(super) fn fp_equal(s: f64, t: f64) -> bool {
    (s - t).abs() <= C_EPS
}

/// `dfp_cmp`
pub(super) fn dfp_cmp(f1: f64, f2: f64) -> std::cmp::Ordering {
    let d = f1 - f2;
    if d < -C_EPS {
        std::cmp::Ordering::Less
    } else if d > C_EPS {
        std::cmp::Ordering::Greater
    } else {
        std::cmp::Ordering::Equal
    }
}

pub(super) fn equal_to(v0: Pointf, v1: Pointf) -> bool {
    fp_equal(v0.y, v1.y) && fp_equal(v0.x, v1.x)
}

pub(super) fn greater_than(v0: Pointf, v1: Pointf) -> bool {
    if v0.y > v1.y + C_EPS {
        return true;
    }
    if v0.y < v1.y - C_EPS {
        return false;
    }
    v0.x > v1.x
}

fn greater_than_equal_to(v0: Pointf, v1: Pointf) -> bool {
    greater_than(v0, v1) || equal_to(v0, v1)
}

fn less_than(v0: Pointf, v1: Pointf) -> bool {
    !greater_than_equal_to(v0, v1)
}

fn cross(v0: Pointf, v1: Pointf, v2: Pointf) -> f64 {
    (v1.x - v0.x) * (v2.y - v0.y) - (v1.y - v0.y) * (v2.x - v0.x)
}

/// `max_`: return the maximum of the two points
fn max_(v0: Pointf, v1: Pointf) -> Pointf {
    if v0.y > v1.y + C_EPS || (fp_equal(v0.y, v1.y) && v0.x > v1.x + C_EPS) {
        return v0;
    }
    v1
}

/// `min_`: return the minimum of the two points
fn min_(v0: Pointf, v1: Pointf) -> Pointf {
    if v0.y < v1.y - C_EPS || (fp_equal(v0.y, v1.y) && v0.x < v1.x) {
        return v0;
    }
    v1
}

#[derive(Clone, Copy, PartialEq, Default)]
enum NodeType {
    #[default]
    None,
    X,
    Y,
    Sink,
}

/// `qnode_t`
#[derive(Clone, Copy, Default)]
struct Qnode {
    nodetype: NodeType,
    segnum: usize,
    yval: Pointf,
    trnum: usize,
    /// doubly linked DAG
    parent: usize,
    /// children
    left: usize,
    right: usize,
}

/// The trapezoids `tr`, the query structure `qs` and the segments they are made of.
struct Builder<'a> {
    seg: &'a mut [Segment],
    tr: List<Trap>,
    qs: List<Qnode>,
}

impl Builder<'_> {
    /// `init_query_structure`: the first segment gives 4 trapezoids, one S-node and 2 Y-nodes
    fn init_query_structure(&mut self, segnum: usize) -> GvResult<usize> {
        let s = self.seg[segnum];
        let [i1, i2, i3, i4, i5, i6, i7] = std::array::from_fn(|_| self.qs.add());
        let (hi, lo) = (max_(s.v0, s.v1), min_(s.v0, s.v1));
        let none = Qnode::default();
        let sink = |parent, trnum| Qnode {
            nodetype: NodeType::Sink,
            parent,
            trnum,
            ..none
        };
        let t1 = self.tr.add(); // middle left
        let t2 = self.tr.add(); // middle right
        let t3 = self.tr.add(); // bottom-most
        let t4 = self.tr.add(); // topmost
        *self.qs.at(i1)? = Qnode {
            nodetype: NodeType::Y,
            yval: hi,
            left: i3,
            right: i2,
            ..none
        };
        *self.qs.at(i2)? = sink(i1, t4);
        *self.qs.at(i3)? = Qnode {
            nodetype: NodeType::Y,
            yval: lo,
            parent: i1,
            left: i4,
            right: i5,
            ..none
        };
        *self.qs.at(i4)? = sink(i3, t3);
        *self.qs.at(i5)? = Qnode {
            nodetype: NodeType::X,
            segnum,
            parent: i3,
            left: i6,
            right: i7,
            ..none
        };
        *self.qs.at(i6)? = sink(i5, t1);
        *self.qs.at(i7)? = sink(i5, t2);

        let none = Trap {
            is_valid: true,
            ..Trap::default()
        };
        let far = Pointf::new(f64::MAX, f64::MAX);
        let near = Pointf::new(-f64::MAX, -f64::MAX);
        *self.tr.at(t1)? = Trap {
            hi,
            lo,
            rseg: segnum,
            u0: t4,
            d0: t3,
            sink: i6,
            ..none
        };
        *self.tr.at(t2)? = Trap {
            hi,
            lo,
            lseg: segnum,
            u0: t4,
            d0: t3,
            sink: i7,
            ..none
        };
        *self.tr.at(t3)? = Trap {
            hi: lo,
            lo: near,
            u0: t1,
            u1: t2,
            sink: i4,
            ..none
        };
        *self.tr.at(t4)? = Trap {
            hi: far,
            lo: hi,
            d0: t1,
            d1: t2,
            sink: i2,
            ..none
        };

        self.seg[segnum].is_inserted = true;
        Ok(i1)
    }

    /// `is_left_of`: whether `v` is to the left of the segment. Takes care of the degenerate cases when both the
    /// vertices have the same y--cood, etc.
    fn is_left_of(&self, segnum: usize, v: Pointf) -> bool {
        let s = &self.seg[segnum];
        if fp_equal(s.v1.y, v.y) {
            return v.x < s.v1.x;
        }
        if fp_equal(s.v0.y, v.y) {
            return v.x < s.v0.x;
        }
        // segment going upwards, or downwards
        let area = if greater_than(s.v1, s.v0) {
            cross(s.v0, s.v1, v)
        } else {
            cross(s.v1, s.v0, v)
        };
        area > 0.0
    }

    /// `locate_endpoint`: the number of the trapezoid the point `v` lies in
    fn locate_endpoint(&self, v: Pointf, vo: Pointf, mut r: usize) -> GvResult<usize> {
        for _ in 0..=self.qs.0.len() {
            let rptr = self.qs.get(r)?;
            let is_right = match rptr.nodetype {
                NodeType::Sink => return Ok(rptr.trnum),
                // above, or the point is already inserted and the other one is above
                NodeType::Y => {
                    greater_than(v, rptr.yval)
                        || (equal_to(v, rptr.yval) && greater_than(vo, rptr.yval))
                }
                NodeType::X => {
                    let s = &self.seg[rptr.segnum];
                    if equal_to(v, s.v0) || equal_to(v, s.v1) {
                        if fp_equal(v.y, vo.y) {
                            !(vo.x < v.x) // horizontal segment
                        } else {
                            !self.is_left_of(rptr.segnum, vo)
                        }
                    } else {
                        !self.is_left_of(rptr.segnum, v)
                    }
                }
                NodeType::None => break,
            };
            r = if is_right { rptr.right } else { rptr.left };
        }
        Err(failed("the query structure does not lead to a trapezoid"))
    }

    /// `merge_trapezoids`: merges all trapezoids which flank this segment and have been divided by its insertion
    fn merge_trapezoids(
        &mut self,
        segnum: usize,
        tfirst: usize,
        tlast: usize,
        side: Side,
    ) -> GvResult<()> {
        let mut t = tfirst;
        let mut steps = 0;
        while is_valid_trap(t) && greater_than_equal_to(self.tr.get(t)?.lo, self.tr.get(tlast)?.lo)
        {
            steps += 1;
            if steps > 2 * self.tr.0.len() {
                return Err(failed("the trapezoids go round in a circle"));
            }
            let upper = self.tr.get(t)?;
            let mut tnext = upper.d0;
            let mut cond = self.is_flanked(tnext, segnum, side)?;
            if !cond {
                tnext = upper.d1;
                cond = self.is_flanked(tnext, segnum, side)?;
            }
            if !cond {
                /* do not satisfy the outer if */
                t = tnext;
                continue;
            }
            let lower = self.tr.get(tnext)?;
            if upper.lseg != lower.lseg || upper.rseg != lower.rseg {
                /* not good neighbours */
                t = tnext;
                continue;
            }
            /* merge them: use the upper node as the new node i.e. t */
            let parent = self.qs.at(self.qs.get(lower.sink)?.parent)?;
            if parent.left == lower.sink {
                parent.left = upper.sink;
            } else {
                parent.right = upper.sink; // redirect parent
            }
            /* Change the upper neighbours of the lower trapezoids */
            self.tr.at(t)?.d0 = lower.d0;
            self.replace_upper(lower.d0, tnext, t)?;
            self.tr.at(t)?.d1 = lower.d1;
            self.replace_upper(lower.d1, tnext, t)?;
            self.tr.at(t)?.lo = self.tr.get(tnext)?.lo;
            self.tr.at(tnext)?.is_valid = false; // invalidate the lower trapezium
        }
        Ok(())
    }

    fn is_flanked(&self, t: usize, segnum: usize, side: Side) -> GvResult<bool> {
        if !is_valid_trap(t) {
            return Ok(false);
        }
        let trap = self.tr.get(t)?;
        Ok(segnum
            == if side == Side::Left {
                trap.rseg
            } else {
                trap.lseg
            })
    }

    fn replace_upper(&mut self, below: usize, old: usize, new: usize) -> GvResult<()> {
        if is_valid_trap(below) {
            let trap = self.tr.at(below)?;
            if trap.u0 == old {
                trap.u0 = new;
            } else if trap.u1 == old {
                trap.u1 = new;
            }
        }
        Ok(())
    }

    /// `update_trapezoid`
    fn update_trapezoid(&mut self, s: &Segment, t: usize, tn: usize) -> GvResult<()> {
        let Trap {
            u0,
            u1,
            usave,
            uside,
            ..
        } = self.tr.get(t)?;
        if is_valid_trap(u0) && is_valid_trap(u1) {
            /* continuation of a chain from abv. */
            if !is_valid_trap(usave) {
                /* No usave.... simple case */
                self.tr.at(tn)?.u0 = u1;
                self.tr.at(t)?.u1 = NOTRAP;
                self.tr.at(tn)?.u1 = NOTRAP;
                self.tr.at(u1)?.d0 = tn;
                return Ok(());
            }
            // three upper neighbours
            if uside == Side::Left {
                self.tr.at(tn)?.u0 = u1;
                self.tr.at(t)?.u1 = NOTRAP;
                self.tr.at(tn)?.u1 = usave;

                self.tr.at(u0)?.d0 = t;
                self.tr.at(u1)?.d0 = tn;
                self.tr.at(usave)?.d0 = tn;
            } else {
                /* intersects in the right */
                self.tr.at(tn)?.u1 = NOTRAP;
                self.tr.at(tn)?.u0 = u1;
                self.tr.at(t)?.u1 = u0;
                self.tr.at(t)?.u0 = usave;

                self.tr.at(usave)?.d0 = t;
                self.tr.at(u0)?.d0 = t;
                self.tr.at(u1)?.d0 = tn;
            }
            self.tr.at(t)?.usave = 0;
            self.tr.at(tn)?.usave = 0;
            return Ok(());
        }
        /* fresh seg. or upward cusp */
        let above = self.tr.get(u0)?;
        let td0 = above.d0;
        if !(is_valid_trap(td0) && is_valid_trap(above.d1)) {
            /* fresh segment */
            self.tr.at(u0)?.d0 = t;
            self.tr.at(u0)?.d1 = tn;
            return Ok(());
        }
        /* upward cusp */
        let rseg = self.tr.get(td0)?.rseg;
        if rseg > 0 && !self.is_left_of(rseg, s.v1) {
            self.tr.at(t)?.u0 = NOTRAP;
            self.tr.at(t)?.u1 = NOTRAP;
            self.tr.at(tn)?.u1 = NOTRAP;
            let above = self.tr.get(tn)?.u0;
            self.tr.at(above)?.d1 = tn;
        } else {
            /* cusp going leftwards */
            self.tr.at(tn)?.u0 = NOTRAP;
            self.tr.at(tn)?.u1 = NOTRAP;
            self.tr.at(t)?.u1 = NOTRAP;
            let above = self.tr.get(t)?.u0;
            self.tr.at(above)?.d0 = t;
        }
        Ok(())
    }

    /// Inserts the end `v` of a segment in the tree: gives the trapezoid above it and the new one below.
    fn insert_endpoint(
        &mut self,
        segnum: usize,
        v: Pointf,
        vo: Pointf,
        root: usize,
    ) -> GvResult<(usize, usize)> {
        let tu = self.locate_endpoint(v, vo, root)?;
        let tl = self.tr.add(); // tl is the new lower trapezoid
        let old = self.tr.get(tu)?;
        *self.tr.at(tl)? = Trap {
            hi: v,
            u0: tu,
            u1: 0,
            ..old
        };
        *self.tr.at(tu)? = Trap {
            lo: v,
            d0: tl,
            d1: 0,
            ..old
        };
        for below in [old.d0, old.d1] {
            if is_valid_trap(below) {
                let trap = self.tr.at(below)?;
                if trap.u0 == tu {
                    trap.u0 = tl;
                }
                if trap.u1 == tu {
                    trap.u1 = tl;
                }
            }
        }

        /* Now update the query structure and obtain the sinks for the two trapezoids */
        let i1 = self.qs.add(); // Upper trapezoid sink
        let i2 = self.qs.add(); // Lower trapezoid sink
        let sk = self.tr.get(tu)?.sink;
        let node = self.qs.at(sk)?;
        node.nodetype = NodeType::Y;
        node.yval = v;
        node.segnum = segnum;
        node.left = i2;
        node.right = i1;
        self.set_sink(i1, tu, sk)?;
        self.set_sink(i2, tl, sk)?;
        Ok((tu, tl))
    }

    fn set_sink(&mut self, sink: usize, trnum: usize, parent: usize) -> GvResult<()> {
        let node = self.qs.at(sink)?;
        node.nodetype = NodeType::Sink;
        node.trnum = trnum;
        node.parent = parent;
        self.tr.at(trnum)?.sink = sink;
        Ok(())
    }

    /// `add_segment`: adds the new segment into the trapezoidation. False when that fails.
    fn add_segment(&mut self, segnum: usize) -> GvResult<bool> {
        let mut s = self.seg[segnum];
        let is_swapped = greater_than(s.v1, s.v0);
        if is_swapped {
            // Get higher vertex in v0
            std::mem::swap(&mut s.v0, &mut s.v1);
            std::mem::swap(&mut s.root0, &mut s.root1);
        }
        // `inserted`: an end is there when the segment that shares it is
        let (upper, lower) = if is_swapped {
            (s.next, s.prev)
        } else {
            (s.prev, s.next)
        };
        let tfirst = if self.seg[upper].is_inserted {
            /* v0 already present: get the topmost intersecting trapezoid */
            self.locate_endpoint(s.v0, s.v1, s.root0)?
        } else {
            self.insert_endpoint(segnum, s.v0, s.v1, s.root0)?.1
        };
        let tribot = self.seg[lower].is_inserted;
        let tlast = if tribot {
            /* v1 already present: get the lowermost intersecting trapezoid */
            self.locate_endpoint(s.v1, s.v0, s.root1)?
        } else {
            self.insert_endpoint(segnum, s.v1, s.v0, s.root1)?.0
        };

        /* Thread the segment into the query tree creating a new X-node */
        /* First, split all the trapezoids which are intersected by s into two */
        let (mut tfirstr, mut tlastr) = (0, 0);
        let mut t = tfirst; // topmost trapezoid
        let mut steps = self.tr.0.len();
        /* traverse from top to bot */
        while is_valid_trap(t) && greater_than_equal_to(self.tr.get(t)?.lo, self.tr.get(tlast)?.lo)
        {
            if steps == 0 {
                return Err(failed("the trapezoids go round in a circle"));
            }
            steps -= 1;
            let sk = self.tr.get(t)?.sink;
            let i1 = self.qs.add(); // left trapezoid sink
            let i2 = self.qs.add(); // right trapezoid sink
            let node = self.qs.at(sk)?;
            node.nodetype = NodeType::X;
            node.segnum = segnum;
            node.left = i1;
            node.right = i2;

            let tn = self.tr.add();
            if t == tfirst {
                tfirstr = tn;
            }
            if equal_to(self.tr.get(t)?.lo, self.tr.get(tlast)?.lo) {
                tlastr = tn;
            }
            *self.tr.at(tn)? = self.tr.get(t)?;
            self.set_sink(i1, t, sk)?;
            self.set_sink(i2, tn, sk)?;
            let (t_sav, tn_sav) = (t, tn);

            let Trap { d0, d1, lo, .. } = self.tr.get(t)?;
            if !is_valid_trap(d0) && !is_valid_trap(d1) {
                return Ok(false); // error
            }
            let is_at_last = |lo: Pointf, last: Pointf| {
                fp_equal(lo.y, last.y) && fp_equal(lo.x, last.x) && tribot
            };
            if is_valid_trap(d0) != is_valid_trap(d1) {
                // only one trapezoid below
                let below = if is_valid_trap(d0) { d0 } else { d1 };
                self.update_trapezoid(&s, t, tn)?;
                if is_at_last(lo, self.tr.get(tlast)?.lo) {
                    /* bottom forms a triangle */
                    let tmptriseg = lower;
                    let cusp = if tmptriseg > 0 && self.is_left_of(tmptriseg, s.v0) {
                        /* L-R downward cusp */
                        self.tr.at(below)?.u0 = t;
                        tn
                    } else {
                        /* R-L downward cusp */
                        self.tr.at(below)?.u1 = tn;
                        t
                    };
                    self.tr.at(cusp)?.d0 = NOTRAP;
                    self.tr.at(cusp)?.d1 = NOTRAP;
                } else {
                    let trap = self.tr.at(below)?;
                    if is_valid_trap(trap.u0) && is_valid_trap(trap.u1) {
                        if trap.u0 == t {
                            // passes through LHS
                            trap.usave = trap.u1;
                            trap.uside = Side::Left;
                        } else {
                            trap.usave = trap.u0;
                            trap.uside = Side::Right;
                        }
                    }
                    trap.u0 = t;
                    trap.u1 = tn;
                }
                // The field is read again: the cusp may have cleared it, which ends the loop.
                let trap = self.tr.get(t)?;
                t = if is_valid_trap(d0) { trap.d0 } else { trap.d1 };
            } else {
                /* two trapezoids below. Find out which one is intersected by */
                /* this segment and proceed down that one */
                let i_d0 = if fp_equal(lo.y, s.v0.y) {
                    lo.x > s.v0.x
                } else {
                    let y0 = lo.y;
                    let yt = (y0 - s.v0.y) / (s.v1.y - s.v0.y);
                    less_than(Pointf::new(s.v0.x + yt * (s.v1.x - s.v0.x), y0), lo)
                };

                /* check continuity from the top so that the lower-neighbour */
                /* values are properly filled for the upper trapezoid */
                self.update_trapezoid(&s, t, tn)?;
                if is_at_last(lo, self.tr.get(tlast)?.lo) {
                    /* this case arises only at the lowest trapezoid.. i.e. */
                    /* tlast, if the lower endpoint of the segment is */
                    /* already inserted in the structure */
                    self.tr.at(d0)?.u0 = t;
                    self.tr.at(d0)?.u1 = NOTRAP;
                    self.tr.at(d1)?.u0 = tn;
                    self.tr.at(d1)?.u1 = NOTRAP;

                    self.tr.at(tn)?.d0 = d1;
                    self.tr.at(t)?.d1 = NOTRAP;
                    self.tr.at(tn)?.d1 = NOTRAP;

                    t = self.tr.get(t)?.d1;
                } else if i_d0 {
                    /* intersecting d0 */
                    self.tr.at(d0)?.u0 = t;
                    self.tr.at(d0)?.u1 = tn;
                    self.tr.at(d1)?.u0 = tn;
                    self.tr.at(d1)?.u1 = NOTRAP;

                    /* new code to determine the bottom neighbours of the */
                    /* newly partitioned trapezoid */
                    self.tr.at(t)?.d1 = NOTRAP;

                    t = d0;
                } else {
                    /* intersecting d1 */
                    self.tr.at(d0)?.u0 = t;
                    self.tr.at(d0)?.u1 = NOTRAP;
                    self.tr.at(d1)?.u0 = t;
                    self.tr.at(d1)?.u1 = tn;

                    self.tr.at(tn)?.d0 = d1;
                    self.tr.at(tn)?.d1 = NOTRAP;

                    t = d1;
                }
            }
            self.tr.at(t_sav)?.rseg = segnum;
            self.tr.at(tn_sav)?.lseg = segnum;
        }

        /* Now combine those trapezoids which share common segments. We can */
        /* use the pointers to the parent to connect these together. This */
        /* works only because all these new trapezoids have been formed */
        /* due to splitting by the segment, and hence have only one parent */
        self.merge_trapezoids(segnum, tfirst, tlast, Side::Left)?;
        self.merge_trapezoids(segnum, tfirstr, tlastr, Side::Right)?;
        self.seg[segnum].is_inserted = true;
        Ok(true)
    }

    /// `find_new_roots`: updates the roots stored for each of the endpoints of the segment, to speed up later queries
    fn find_new_roots(&mut self, segnum: usize) -> GvResult<()> {
        let s = self.seg[segnum];
        if s.is_inserted {
            return Ok(());
        }
        let root0 = self.locate_endpoint(s.v0, s.v1, s.root0)?;
        self.seg[segnum].root0 = self.tr.get(root0)?.sink;
        let root1 = self.locate_endpoint(s.v1, s.v0, s.root1)?;
        self.seg[segnum].root1 = self.tr.get(root1)?.sink;
        Ok(())
    }
}

/// `math_logstar_n`: get log*n for given n
fn math_logstar_n(n: i32) -> i32 {
    let mut i = 0;
    let mut v = f64::from(n);
    while v >= 1.0 {
        v = v.log2();
        i += 1;
    }
    i - 1
}

/// `math_N`
fn math_n(n: i32, h: i32) -> i32 {
    let mut v = f64::from(n);
    for _ in 0..h {
        v = v.log2();
    }
    to_int((f64::from(n) / v).ceil())
}

/// `construct_trapezoids`: main routine to perform trapezoidation. `None` when it fails. Segments count from 1, and so
/// do trapezoids; the first of the list is a sentinel.
pub(super) fn construct_trapezoids(
    seg: &mut [Segment],
    permute: &[usize],
    poll: &dyn Fn() -> GvResult<()>,
) -> GvResult<Option<Vec<Trap>>> {
    let nseg = permute.len() as i32;
    let mut segments = permute.iter();
    let Some(&first) = segments.next() else {
        return Ok(None);
    };
    let mut b = Builder {
        seg,
        tr: List(vec![Trap::default()]),
        qs: List(Vec::new()),
    };
    let root = b.init_query_structure(first)?;
    for s in &mut b.seg[1..=permute.len()] {
        s.root0 = root;
        s.root1 = root;
    }

    let logstar = math_logstar_n(nseg);
    for h in 1..=logstar + 1 {
        let is_last = h > logstar;
        let end = if is_last { nseg } else { math_n(nseg, h) };
        for _ in math_n(nseg, h - 1) + 1..=end {
            poll()?;
            let Some(&segnum) = segments.next() else {
                return Err(failed("too many segments"));
            };
            if !b.add_segment(segnum)? {
                return Ok(None);
            }
        }
        if !is_last {
            /* Find a new root for each of the segment endpoints */
            for i in 1..=permute.len() {
                b.find_new_roots(i)?;
            }
        }
    }
    Ok(Some(b.tr.0))
}
