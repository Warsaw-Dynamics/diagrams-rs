/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, lib/ortho/ortho.c: orthogonal edges.

mod maze;
mod partition;
mod rawgraph;
mod sgraph;
mod trapezoid;

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::ops::Add;

use crate::cdt::DtTree;
use crate::graph::{Gv, GvError, GvResult};
use crate::model::{Boxf, EdgeId, GraphId, NodeId, Pointf};
use maze::{M_BOTTOM, M_LEFT, M_RIGHT, M_TOP, Maze, missing_cell};
use rawgraph::RawGraph;
use sgraph::Pq;

/// `paird`
#[derive(Clone, Copy, PartialEq, Default)]
struct Paird {
    p1: f64,
    p2: f64,
}

/// `bend`
#[derive(Clone, Copy, PartialEq, Default)]
enum Bend {
    #[default]
    Node,
    Up,
    Left,
    Down,
    Right,
}

/// `segment`: a part of a route. For a vertical one `comm_coord` is x and `p` has the ends' y.
#[derive(Clone, Copy, Default)]
struct Segment {
    is_vert: bool,
    /// the common coordinate
    comm_coord: f64,
    /// end points
    p: Paird,
    l1: Bend,
    l2: Bend,
    /// index number of this segment in its channel
    ind_no: usize,
    /// track number assigned in the channel
    track_no: usize,
    prev: Option<usize>,
    next: Option<usize>,
}

/// `channel`
struct Channel {
    seg_list: Vec<usize>,
    g: RawGraph,
    cp: usize,
}

/// The dictionary `hchans` or `vchans`: for each coordinate the channels there, with their extrema.
type Channels = DtTree<(f64, DtTree<(Paird, usize)>)>;

/// Why the routing stopped.
enum Stop {
    /// C returns without edges.
    GiveUp,
    Failed(GvError),
}

impl From<GvError> for Stop {
    fn from(error: GvError) -> Self {
        Self::Failed(error)
    }
}

type StopResult<T> = Result<T, Stop>;

fn failed(what: &str) -> Stop {
    Stop::Failed(GvError::Failed(format!("ortho: {what}")))
}

/// What `orthoEdges` works on: the maze, the channels in it and the segments of all routes.
struct Router {
    mp: Maze,
    segs: Vec<Segment>,
    channels: Vec<Channel>,
    hchans: Channels,
    vchans: Channels,
}

/// `MID`
fn mid(a: f64, b: f64) -> f64 {
    (a + b) / 2.0
}

/// `setSeg`: p1 stores smaller value. Assume b1 != b2
fn set_seg(is_vert: bool, fix: f64, (b1, l1): (f64, Bend), (b2, l2): (f64, Bend)) -> Segment {
    let ((p1, l1), (p2, l2)) = if b1 < b2 {
        ((b1, l1), (b2, l2))
    } else {
        ((b2, l2), (b1, l1))
    };
    Segment {
        is_vert,
        comm_coord: fix,
        p: Paird { p1, p2 },
        l1,
        l2,
        ..Segment::default()
    }
}

/// `chancmpid`: compares intervals. Two intervals are equal if one contains the other. Otherwise, the one with the smaller
/// p1 value is less.
fn chancmpid(key1: Paird, key2: Paird) -> Ordering {
    if key1.p1 > key2.p1 {
        return if key1.p2 <= key2.p2 {
            Ordering::Equal
        } else {
            Ordering::Greater
        };
    }
    if key1.p1 < key2.p1 {
        return if key1.p2 >= key2.p2 {
            Ordering::Equal
        } else {
            Ordering::Less
        };
    }
    Ordering::Equal
}

/// `dcmpid`
fn dcmpid(key1: f64, key2: f64) -> Ordering {
    key1.partial_cmp(&key2).unwrap_or(Ordering::Equal)
}

/// `eqEndSeg`
fn eq_end_seg(s1l2: Bend, s2l2: Bend, t1: Bend, t2: Bend) -> i32 {
    if (s1l2 == t2 && s2l2 != t2) || (s1l2 == Bend::Node && s2l2 == t1) {
        0
    } else {
        -1
    }
}

/// `overlapSeg`
fn overlap_seg(s1: &Segment, s2: &Segment, t1: Bend, t2: Bend) -> i32 {
    if s1.p.p2 < s2.p.p2 {
        if s1.l2 == t1 && s2.l1 == t2 {
            return -1;
        }
        return i32::from(s1.l2 == t2 && s2.l1 == t1);
    }
    if s1.p.p2 > s2.p.p2 {
        if s2.l1 == t2 && s2.l2 == t2 {
            return -1;
        }
        return i32::from(s2.l1 == t1 && s2.l2 == t1);
    }
    if s2.l1 == t2 {
        return eq_end_seg(s1.l2, s2.l2, t1, t2);
    }
    -eq_end_seg(s2.l2, s1.l2, t1, t2)
}

/// `ellSeg`
fn ell_seg(s1l1: Bend, s1l2: Bend, t: Bend) -> i32 {
    if s1l1 != t {
        return 1;
    }
    if s1l2 == t { -1 } else { 0 }
}

/// `segCmp`
fn seg_cmp_bends(s1: &Segment, s2: &Segment, t1: Bend, t2: Bend) -> i32 {
    /* no overlap */
    if s1.p.p2 < s2.p.p1 || s1.p.p1 > s2.p.p2 {
        return 0;
    }
    /* left endpoint of S2 inside S1 */
    if s1.p.p1 < s2.p.p1 && s2.p.p1 < s1.p.p2 {
        return overlap_seg(s1, s2, t1, t2);
    }
    /* left endpoint of S1 inside S2 */
    if s2.p.p1 < s1.p.p1 && s1.p.p1 < s2.p.p2 {
        return -overlap_seg(s2, s1, t1, t2);
    }
    if s1.p.p1 == s2.p.p1 {
        if s1.p.p2 < s2.p.p2 {
            let cmp = eq_end_seg(s2.l1, s1.l1, t1, t2);
            return if s1.l2 == t1 { cmp } else { -cmp };
        }
        if s1.p.p2 > s2.p.p2 {
            let cmp = eq_end_seg(s1.l1, s2.l1, t1, t2);
            return if s2.l2 == t2 { cmp } else { -cmp };
        }
        return seg_cmp_same_ends(s1, s2, t1, t2);
    }
    if s1.p.p2 == s2.p.p1 {
        if s1.l2 == s2.l1 {
            return 0;
        }
        return if s1.l2 == t2 { 1 } else { -1 };
    }
    // S1.p.p1 == S2.p.p2
    if s1.l1 == s2.l2 {
        return 0;
    }
    if s1.l1 == t2 { 1 } else { -1 }
}

/// The part of `segCmp` for segments with the same end points.
fn seg_cmp_same_ends(s1: &Segment, s2: &Segment, t1: Bend, t2: Bend) -> i32 {
    if s1.l1 == s2.l1 && s1.l2 == s2.l2 {
        return 0;
    }
    if s2.l1 == s2.l2 {
        if s2.l1 == t1 {
            return 1;
        }
        if s2.l1 == t2 {
            return -1;
        }
        if s1.l1 != t1 && s1.l2 != t1 {
            return 1;
        }
        return if s1.l1 != t2 && s1.l2 != t2 { -1 } else { 0 };
    }
    if s2.l1 == t1 && s2.l2 == t2 {
        if s1.l1 != t1 && s1.l2 == t2 {
            return 1;
        }
        return if s1.l1 == t1 && s1.l2 != t2 { -1 } else { 0 };
    }
    if s2.l2 == t1 && s2.l1 == t2 {
        if s1.l2 != t1 && s1.l1 == t2 {
            return 1;
        }
        return if s1.l2 == t1 && s1.l1 != t2 { -1 } else { 0 };
    }
    if s2.l1 == Bend::Node && s2.l2 == t1 {
        return ell_seg(s1.l1, s1.l2, t1);
    }
    if s2.l1 == Bend::Node && s2.l2 == t2 {
        return -ell_seg(s1.l1, s1.l2, t2);
    }
    if s2.l1 == t1 && s2.l2 == Bend::Node {
        return ell_seg(s1.l2, s1.l1, t1);
    }
    // S2.l1 == T2 && S2.l2 == B_NODE
    -ell_seg(s1.l2, s1.l1, t2)
}

/// `seg_cmp` returns
///   -1 if S1 HAS TO BE to the right/below S2 to avoid a crossing,
///    0 if a crossing is unavoidable or there is no crossing at all or the segments are parallel,
///    1 if S1 HAS TO BE to the left/above S2 to avoid a crossing
///
/// Gives up if they are incomparable.
///
/// Note: This definition means horizontal segments have track numbers increasing as y decreases, while vertical segments have
/// track numbers increasing as x increases.
fn seg_cmp(s1: &Segment, s2: &Segment) -> StopResult<i32> {
    if s1.is_vert != s2.is_vert || s1.comm_coord != s2.comm_coord {
        return Err(Stop::GiveUp);
    }
    Ok(if s1.is_vert {
        seg_cmp_bends(s1, s2, Bend::Right, Bend::Left)
    } else {
        seg_cmp_bends(s1, s2, Bend::Down, Bend::Up)
    })
}

/// `is_parallel`, which aborts in C when the segments are not in the same channel
fn is_parallel(s1: &Segment, s2: &Segment) -> StopResult<bool> {
    if s1.comm_coord != s2.comm_coord {
        return Err(failed(
            "two routes that run together part in an unexpected way",
        ));
    }
    Ok(s1.p == s2.p && s1.l1 == s2.l1 && s1.l2 == s2.l2)
}

/// Whether to follow a route to its start or its end (0 and 1 in C)
#[derive(Clone, Copy, PartialEq)]
enum Dir {
    Prev,
    Next,
}

impl Dir {
    /// `1 - dir`
    fn opposite(self) -> Self {
        if self == Self::Prev {
            Self::Next
        } else {
            Self::Prev
        }
    }
}

fn extract_chans(
    mp: &mut Maze,
    channels: &mut Vec<Channel>,
    is_vert: bool,
) -> StopResult<Channels> {
    let mut chans = Channels::new();
    let (back, ahead) = if is_vert {
        (M_BOTTOM, M_TOP)
    } else {
        (M_LEFT, M_RIGHT)
    };
    let neighbour = |mp: &Maze, cp: usize, side: usize, end: usize| {
        let np = mp.cells[cp].sides[side]?;
        mp.sg.nodes[np].cells[end].filter(|&next| !mp.cells[next].is_node)
    };
    for i in 0..mp.ncells {
        let mut cp = i;
        if if is_vert {
            mp.cells[cp].is_vscan
        } else {
            mp.cells[cp].is_hscan
        } {
            continue;
        }
        /* move left, or down */
        let mut steps = 0;
        while let Some(next) = neighbour(mp, cp, back, 0) {
            cp = next;
            steps += 1;
            if steps > mp.ncells {
                return Err(failed("the cells go round in a circle"));
            }
        }
        let first = cp;
        /* move right, or up */
        loop {
            let cell = &mut mp.cells[cp];
            let is_scanned = if is_vert {
                &mut cell.is_vscan
            } else {
                &mut cell.is_hscan
            };
            *is_scanned = true;
            steps += 1;
            if steps > 3 * mp.ncells {
                return Err(failed("the cells go round in a circle"));
            }
            let Some(next) = neighbour(mp, cp, ahead, 1) else {
                break;
            };
            cp = next;
        }
        let (ll, ur) = (mp.cells[first].bb.ll, mp.cells[cp].bb.ur);
        let (p, v) = if is_vert {
            (Paird { p1: ll.y, p2: ur.y }, ll.x)
        } else {
            (Paird { p1: ll.x, p2: ur.x }, ll.y)
        };
        // `addChan`
        let subd = match chans.dtmatch(|item| dcmpid(v, item.0)) {
            Some(subd) => subd,
            None => chans.insert_in_set((v, DtTree::new()), |item| dcmpid(v, item.0)),
        };
        let chan = channels.len();
        let subchans = &mut chans.item_mut(subd).1;
        let at = subchans.insert_in_set((p, chan), |item| chancmpid(p, item.0));
        if subchans.item(at).1 == chan {
            channels.push(Channel {
                seg_list: Vec::new(),
                g: RawGraph::default(),
                cp: first,
            });
        }
    }
    Ok(chans)
}

/// The channels in the order of `dtflatten`.
fn channels_of(chans: &mut Channels) -> Vec<usize> {
    let mut list = Vec::new();
    let mut l1 = chans.dtflatten();
    while let Some(at) = l1 {
        let lp = &mut chans.item_mut(at).1;
        let mut l2 = lp.dtflatten();
        while let Some(chan) = l2 {
            list.push(lp.item(chan).1);
            l2 = lp.dtlink(chan);
        }
        l1 = chans.dtlink(at);
    }
    list
}

impl Router {
    /// `cellOf`: given 2 snodes sharing a cell, return the cell
    fn cell_of(&self, p: usize, q: usize) -> StopResult<usize> {
        let [first, second] = self.mp.sg.nodes[p].cells;
        let cell = if first.is_some() && self.mp.sg.nodes[q].cells.contains(&first) {
            first
        } else {
            second
        };
        Ok(cell.ok_or_else(|| missing_cell(p))?)
    }

    /// `midPt`
    fn mid_pt(&self, cp: usize) -> Pointf {
        let Boxf { ll, ur } = self.mp.cells[cp].bb;
        Pointf::new((ll.x + ur.x) / 2.0, (ll.y + ur.y) / 2.0)
    }

    /// `sidePt`: given a cell and an snode on one of its sides, return the midpoint of the side
    fn side_pt(&self, ptr: usize, cp: usize) -> Pointf {
        let ptr = &self.mp.sg.nodes[ptr];
        let Boxf { ll, ur } = self.mp.cells[cp].bb;
        let corner = if ptr.cells[1] == Some(cp) { ll } else { ur };
        if ptr.is_vert {
            Pointf::new(corner.x, mid(ll.y, ur.y))
        } else {
            Pointf::new(mid(ll.x, ur.x), corner.y)
        }
    }

    /// The end of a segment that bends at `ncp` into `next`, or that is a node.
    fn bend_at(&self, ptr: usize, next: usize, ncp: usize) -> Bend {
        let nodes = &self.mp.sg.nodes;
        if nodes[ptr].is_vert == nodes[next].is_vert {
            return Bend::Node;
        }
        match (nodes[ptr].is_vert, nodes[next].cells[0] == Some(ncp)) {
            (true, true) => Bend::Up,
            (true, false) => Bend::Down,
            (false, true) => Bend::Right,
            (false, false) => Bend::Left,
        }
    }

    /// The segment from cell `cp` to cell `ncp`; horizontal when the search nodes on it are vertical.
    fn seg_between(
        &self,
        is_horizontal: bool,
        (cp, l1): (usize, Bend),
        (ncp, l2): (usize, Bend),
    ) -> Segment {
        let (from, to) = (self.mp.cells[cp].bb.ll, self.mp.cells[ncp].bb.ll);
        if is_horizontal {
            set_seg(false, from.y, (from.x, l1), (to.x, l2))
        } else {
            set_seg(true, from.x, (from.y, l1), (to.y, l2))
        }
    }

    /// `convertSPtoRoute`: converts a route in the shortest path graph to a route of segments. This records the first and
    /// last cells, plus cells where the path bends. Gives the range of its segments.
    ///
    /// Note that the shortest path will always have at least 4 nodes: the two dummy nodes representing the center of the two
    /// real nodes, and the two nodes on the boundary of the two real nodes.
    fn convert_sp_to_route(
        &mut self,
        fst: usize,
        lst: usize,
    ) -> StopResult<std::ops::Range<usize>> {
        let start = self.segs.len();
        let dad = |router: &Self, n: usize| router.mp.sg.nodes[n].n_dad;
        let too_short = || failed("a path is too short");
        let fst_dad = dad(self, fst).ok_or_else(too_short)?;
        let mut ptr = fst_dad;
        let mut prev = ptr; /* node in shortest path just previous to next */
        let mut next = dad(self, ptr).ok_or_else(too_short)?;
        let [first, second] = self.mp.sg.nodes[ptr].cells;
        let first = first.ok_or_else(|| missing_cell(ptr))?;
        let mut cp = if self.mp.cells[first].is_node {
            second.ok_or_else(|| missing_cell(ptr))?
        } else {
            first
        };
        let mut bp1 = self.side_pt(ptr, cp);
        let mut prevbp = Pointf::default(); /* bend points */
        let start_bend = |is_horizontal: bool, prevbp: Pointf, bp1: Pointf| {
            if is_horizontal {
                if prevbp.y > bp1.y {
                    Bend::Up
                } else {
                    Bend::Down
                }
            } else if prevbp.x > bp1.x {
                Bend::Right
            } else {
                Bend::Left
            }
        };
        let mut steps = 0;
        while let Some(next_dad) = dad(self, next) {
            steps += 1;
            if steps > self.mp.sg.nodes.len() {
                return Err(failed("a path goes round in a circle"));
            }
            let ncp = self.cell_of(prev, next)?;
            self.mp.update_wts(ncp, self.mp.sg.nodes[ptr].n_edge);

            /* add seg if path bends or at end */
            let (ptr_vert, next_vert) = (
                self.mp.sg.nodes[ptr].is_vert,
                self.mp.sg.nodes[next].is_vert,
            );
            let is_bend = ptr_vert != next_vert;
            if is_bend || next_dad == lst {
                let bp2 = if is_bend {
                    self.mid_pt(ncp)
                } else {
                    self.side_pt(next, ncp)
                };
                let l1 = if ptr == fst_dad {
                    Bend::Node
                } else {
                    start_bend(ptr_vert, prevbp, bp1)
                };
                let l2 = self.bend_at(ptr, next, ncp);
                self.segs
                    .push(self.seg_between(ptr_vert, (cp, l1), (ncp, l2)));
                cp = ncp;
                prevbp = bp1;
                bp1 = bp2;
                if is_bend && next_dad == lst {
                    let l1 = start_bend(next_vert, prevbp, bp1);
                    self.segs
                        .push(self.seg_between(next_vert, (cp, l1), (ncp, Bend::Node)));
                }
                ptr = next;
            }
            prev = next;
            next = next_dad;
        }
        let end = self.segs.len();
        for i in start..end {
            self.segs[i].prev = (i > start).then(|| i - 1);
            self.segs[i].next = (i + 1 < end).then_some(i + 1);
        }
        Ok(start..end)
    }

    /// `chanSearch`
    fn chan_search(&mut self, seg: usize) -> StopResult<usize> {
        let seg = &self.segs[seg];
        let chans = if seg.is_vert {
            &mut self.vchans
        } else {
            &mut self.hchans
        };
        let not_found = || failed("a segment is in no channel");
        let chani = chans
            .dtmatch(|item| dcmpid(seg.comm_coord, item.0))
            .ok_or_else(not_found)?;
        let chans = &mut chans.item_mut(chani).1;
        let cp = chans
            .dtmatch(|item| chancmpid(seg.p, item.0))
            .ok_or_else(not_found)?;
        Ok(chans.item(cp).1)
    }

    /// `assignSegs`
    fn assign_segs(&mut self) -> StopResult<()> {
        for seg in 0..self.segs.len() {
            let chan = self.chan_search(seg)?;
            let seg_list = &mut self.channels[chan].seg_list;
            self.segs[seg].ind_no = seg_list.len();
            seg_list.push(seg);
        }
        Ok(())
    }

    /// `addLoop`: connects two temporary nodes that are the two ends of a loop at cell cp
    fn add_loop(&mut self, cp: usize, dp: usize, sp: usize) -> StopResult<()> {
        for onp in self.mp.cells[cp].sides.clone().into_iter().flatten() {
            let node = &self.mp.sg.nodes[onp];
            if node.is_vert {
                continue;
            }
            let is_on_top = node.cells[0] == Some(cp);
            self.mp
                .sg
                .create_sedge(if is_on_top { sp } else { dp }, onp, 0.0)?;
        }
        self.mp.sg.nnodes += 2;
        Ok(())
    }

    /// `addNodeEdges`: connects the temporary node np that is cell cp
    fn add_node_edges(&mut self, cp: usize, np: usize) -> StopResult<()> {
        for onp in self.mp.cells[cp].sides.clone().into_iter().flatten() {
            self.mp.sg.create_sedge(np, onp, 0.0)?;
        }
        self.mp.sg.nnodes += 1;
        Ok(())
    }

    /// `assignTrackNo`
    fn assign_track_no(&mut self) {
        for cp in &self.channels {
            for (&seg, order) in cp.seg_list.iter().zip(cp.g.top_sort()) {
                self.segs[seg].track_no = order + 1;
            }
        }
    }

    /// `add_edges_in_G`
    fn add_edges_in_g(&mut self, chan: usize) -> StopResult<()> {
        let cp = &mut self.channels[chan];
        for x in 0..cp.seg_list.len() {
            for y in x + 1..cp.seg_list.len() {
                match seg_cmp(&self.segs[cp.seg_list[x]], &self.segs[cp.seg_list[y]])? {
                    1 => cp.g.insert_edge(x, y),
                    -1 => cp.g.insert_edge(y, x),
                    _ => {}
                }
            }
        }
        Ok(())
    }

    /// `next_seg`
    fn next_seg(&self, seg: usize, dir: Dir) -> Option<usize> {
        if dir == Dir::Prev {
            self.segs[seg].prev
        } else {
            self.segs[seg].next
        }
    }

    fn next_seg_or_fail(&self, seg: usize, dir: Dir) -> StopResult<usize> {
        self.next_seg(seg, dir)
            .ok_or_else(|| failed("a route ends where another one goes on"))
    }

    /// `propagate_prec`: propagates the precedence relationship along a series of parallel segments on 2 edges
    fn propagate_prec(&self, seg: usize, prec: i32, hops: usize, dir: Dir) -> StopResult<i32> {
        let mut ans = prec;
        let mut current = seg;
        for _ in 0..hops {
            let next = self.next_seg_or_fail(current, dir)?;
            let cur = &self.segs[current];
            let is_at_p1 = self.segs[next].comm_coord == cur.p.p1;
            let is_turned = match (cur.is_vert, is_at_p1) {
                (false, true) => cur.l1 == Bend::Up,
                (false, false) => cur.l2 == Bend::Down,
                (true, true) => cur.l1 == Bend::Right,
                (true, false) => cur.l2 == Bend::Left,
            };
            if is_turned {
                ans = -ans;
            }
            current = next;
        }
        Ok(ans)
    }

    /// `decide_point`: the number of hops needed in the given directions along the 2 edges to get to a deciding point (or
    /// NODES) and the appropriate dependency (follows same convention as seg_cmp)
    fn decide_point(&self, si: usize, sj: usize, dir1: Dir, dir2: Dir) -> StopResult<(usize, i32)> {
        let (mut si, mut sj) = (si, sj);
        let mut ans = 0;
        loop {
            let Some(np1) = self.next_seg(si, dir1) else {
                return Ok((ans, 0));
            };
            let np2 = self.next_seg_or_fail(sj, dir2)?;
            if !is_parallel(&self.segs[np1], &self.segs[np2])? {
                let temp = seg_cmp(&self.segs[np1], &self.segs[np2])?;
                return Ok((
                    ans,
                    self.propagate_prec(np1, temp, ans + 1, dir1.opposite())?,
                ));
            }
            ans += 1;
            si = np1;
            sj = np2;
        }
    }

    /// `set_parallel_edges`: sets the edges for a series of parallel segments along two edges starting from seg1, seg2. It
    /// is assumed that the edge should be from seg1 to seg2 - the dependency is appropriately propagated
    fn set_parallel_edges(
        &mut self,
        segs: (usize, usize),
        dirs: (Dir, Dir),
        hops: usize,
    ) -> StopResult<()> {
        let (mut seg1, mut seg2) = segs;
        let mut chan = self.chan_search(seg1)?;
        let (i1, i2) = (self.segs[seg1].ind_no, self.segs[seg2].ind_no);
        self.insert_edge(chan, i1, i2)?;
        for _ in 0..hops {
            let prev1 = self.next_seg_or_fail(seg1, dirs.0)?;
            let prev2 = self.next_seg_or_fail(seg2, dirs.1)?;
            let nchan = self.chan_search(prev1)?;
            let s1 = self.segs[seg1];
            let is_at_p1 = self.segs[prev1].comm_coord == s1.p.p1;
            let bend = if is_at_p1 { s1.l1 } else { s1.l2 };
            // C writes the eight cases out.
            let is_kept = if s1.is_vert {
                is_at_p1 == (bend == Bend::Left)
            } else {
                is_at_p1 != (bend == Bend::Up)
            };
            let has_edge = self.channels[chan]
                .g
                .edge_exists(s1.ind_no, self.segs[seg2].ind_no);
            let (i1, i2) = (self.segs[prev1].ind_no, self.segs[prev2].ind_no);
            if is_kept == has_edge {
                self.insert_edge(nchan, i1, i2)?;
            } else {
                self.insert_edge(nchan, i2, i1)?;
            }
            chan = nchan;
            seg1 = prev1;
            seg2 = prev2;
        }
        Ok(())
    }

    /// Inserts an edge; the segments have been taken for ones of the same channel.
    fn insert_edge(&mut self, chan: usize, v1: usize, v2: usize) -> StopResult<()> {
        let cp = &mut self.channels[chan];
        if v1.max(v2) >= cp.seg_list.len() {
            return Err(failed(
                "two routes that run together part in an unexpected way",
            ));
        }
        cp.g.insert_edge(v1, v2);
        Ok(())
    }

    /// `removeEdge`: removes the edge between segments after the resolution of a conflict
    fn remove_edge(&mut self, seg1: usize, seg2: usize, dir: Dir) -> StopResult<()> {
        let (mut ptr1, mut ptr2) = (seg1, seg2);
        while is_parallel(&self.segs[ptr1], &self.segs[ptr2])? {
            ptr1 = self.next_seg_or_fail(ptr1, Dir::Next)?;
            ptr2 = self.next_seg_or_fail(ptr2, dir)?;
        }
        let chan = self.chan_search(ptr1)?;
        let (i1, i2) = (self.segs[ptr1].ind_no, self.segs[ptr2].ind_no);
        let cp = &mut self.channels[chan];
        if i1.max(i2) >= cp.seg_list.len() {
            return Err(failed(
                "two routes that run together part in an unexpected way",
            ));
        }
        cp.g.remove_redge(i1, i2);
        Ok(())
    }

    /// `addPEdges`
    fn add_pedges(&mut self, chan: usize) -> StopResult<()> {
        for i in 0..self.channels[chan].seg_list.len() {
            for j in i + 1..self.channels[chan].seg_list.len() {
                let cp = &self.channels[chan];
                if cp.g.edge_exists(i, j) || cp.g.edge_exists(j, i) {
                    continue;
                }
                let (si, sj) = (cp.seg_list[i], cp.seg_list[j]);
                if is_parallel(&self.segs[si], &self.segs[sj])? {
                    self.add_parallel_pair(si, sj)?;
                }
            }
        }
        Ok(())
    }

    /// The body of the loops in `addPEdges`, for two parallel segments.
    fn add_parallel_pair(&mut self, si: usize, sj: usize) -> StopResult<()> {
        /* get_directions */
        let dir = match (self.segs[si].prev, self.segs[sj].prev) {
            (None, None) => Dir::Prev,
            (Some(pi), Some(pj)) if self.segs[pi].comm_coord == self.segs[pj].comm_coord => {
                Dir::Prev
            }
            _ => Dir::Next,
        };
        let back = dir.opposite();
        let (hops_a, prec1) = self.decide_point(si, sj, Dir::Prev, dir)?;
        let (hops_b, prec2) = self.decide_point(si, sj, Dir::Next, back)?;

        let is_reversed = prec1 == -1 || (prec1 == 0 && prec2 == -1);
        if is_reversed {
            self.set_parallel_edges((sj, si), (dir, Dir::Prev), hops_a)?;
            self.set_parallel_edges((sj, si), (back, Dir::Next), hops_b)?;
        } else {
            self.set_parallel_edges((si, sj), (Dir::Prev, dir), hops_a)?;
            self.set_parallel_edges((si, sj), (Dir::Next, back), hops_b)?;
        }
        if prec1 != 0 && prec2 == -prec1 {
            self.remove_edge(si, sj, back)?;
        }
        Ok(())
    }

    fn chans(&mut self, is_vert: bool) -> &mut Channels {
        if is_vert {
            &mut self.vchans
        } else {
            &mut self.hchans
        }
    }

    /// `add_p_edges`
    ///
    /// `addPEdges` searches in the dictionaries this walks over, which moves the items around. C goes on with whatever is to
    /// the right of the last one then, and so leaves some channels out.
    fn add_p_edges(&mut self, is_vert: bool, poll: &dyn Fn() -> GvResult<()>) -> StopResult<()> {
        let mut l1 = self.chans(is_vert).dtflatten();
        while let Some(at) = l1 {
            let mut l2 = self.chans(is_vert).item_mut(at).1.dtflatten();
            while let Some(chan) = l2 {
                poll()?;
                let cp = self.chans(is_vert).item(at).1.item(chan).1;
                self.add_pedges(cp)?;
                l2 = self.chans(is_vert).item(at).1.dtlink(chan);
            }
            l1 = self.chans(is_vert).dtlink(at);
        }
        Ok(())
    }

    /// `assignTracks`
    fn assign_tracks(&mut self, poll: &dyn Fn() -> GvResult<()>) -> StopResult<()> {
        /* Create the graphs for each channel */
        for cp in &mut self.channels {
            cp.g = RawGraph::new(cp.seg_list.len());
        }
        /* add edges between non-parallel segments */
        for is_vert in [false, true] {
            for chan in channels_of(self.chans(is_vert)) {
                poll()?;
                self.add_edges_in_g(chan)?;
            }
        }
        /* add edges between parallel segments + remove appropriate edges */
        self.add_p_edges(false, poll)?;
        self.add_p_edges(true, poll)?;
        /* Assign the tracks after a top sort */
        self.assign_track_no();
        Ok(())
    }

    /// `vtrack` and `htrack`: the place of a segment across its channel
    fn track(&mut self, seg: usize) -> StopResult<f64> {
        let chan = self.chan_search(seg)?;
        let chp = &self.channels[chan];
        let Boxf { ll, ur } = self.mp.cells[chp.cp].bb;
        let f = self.segs[seg].track_no as f64 / (chp.seg_list.len() as f64 + 1.0);
        if self.segs[seg].is_vert {
            return Ok(ll.x + f * (ur.x - ll.x));
        }
        let f = 1.0 - f;
        Ok((ll.y + f * (ur.y - ll.y)).round())
    }

    /// The part of `attachOrthoEdges` for one edge: its control points, none when it has no segments.
    fn spline(
        &mut self,
        rte: std::ops::Range<usize>,
        p1: Pointf,
        q1: Pointf,
    ) -> StopResult<Vec<Pointf>> {
        if rte.is_empty() {
            return Ok(Vec::new());
        }
        let first = rte.start;
        let last = rte.end - 1;
        let at = self.track(first)?;
        let mut p = if self.segs[first].is_vert {
            Pointf::new(at, p1.y)
        } else {
            Pointf::new(p1.x, at)
        };
        let mut ispline = vec![p, p];
        for seg in first + 1..=last {
            let at = self.track(seg)?;
            if self.segs[seg].is_vert {
                p.x = at;
            } else {
                p.y = at;
            }
            ispline.extend([p, p, p]);
        }
        let at = self.track(last)?;
        p = if self.segs[last].is_vert {
            Pointf::new(at, q1.y)
        } else {
            Pointf::new(q1.x, at)
        };
        ispline.extend([p, p]);
        Ok(ispline)
    }
}

/// An edge to route: numbers of its nodes and where it starts and ends.
#[derive(Clone, Copy, Debug)]
pub(crate) struct OrthoEdge {
    pub tail: usize,
    pub head: usize,
    pub p: Pointf,
    pub q: Pointf,
}

/// What `route_edges` makes of the edges.
#[derive(Clone, PartialEq, Debug)]
pub(crate) enum OrthoRoutes {
    /// The control points of every edge, before clipping; none for an edge that stays without a spline.
    Routed(Vec<Vec<Pointf>>),
    /// C gives up and leaves all edges without splines.
    GaveUp,
    /// C cannot make the maze and reports an error.
    NoMaze,
}

/// The core of `orthoEdges`. `nodes` are the sizes and centres of the nodes, `edges` the sorted edges.
pub(crate) fn route_edges(
    nodes: &[(Pointf, Pointf)],
    edges: &[OrthoEdge],
    poll: &dyn Fn() -> GvResult<()>,
) -> GvResult<OrthoRoutes> {
    let Some(mp) = Maze::new(nodes, poll)? else {
        return Ok(OrthoRoutes::NoMaze);
    };
    match route_in_maze(mp, edges, poll) {
        Ok(splines) => Ok(OrthoRoutes::Routed(splines)),
        Err(Stop::GiveUp) => Ok(OrthoRoutes::GaveUp),
        Err(Stop::Failed(error)) => Err(error),
    }
}

fn route_in_maze(
    mp: Maze,
    edges: &[OrthoEdge],
    poll: &dyn Fn() -> GvResult<()>,
) -> StopResult<Vec<Vec<Pointf>>> {
    let gstart = mp.sg.nnodes;
    let (sn, dn) = (gstart, gstart + 1);
    let mut pq = Pq::new(gstart + 2);
    let mut router = Router {
        mp,
        segs: Vec::new(),
        channels: Vec::new(),
        hchans: Channels::new(),
        vchans: Channels::new(),
    };
    let mut routes = Vec::with_capacity(edges.len());
    for e in edges {
        poll()?;
        let start = router.mp.ncells + e.tail;
        let dest = router.mp.ncells + e.head;
        if start == dest {
            router.add_loop(start, dn, sn)?;
        } else {
            router.add_node_edges(dest, dn)?;
            router.add_node_edges(start, sn)?;
        }
        if !router.mp.sg.short_path(&mut pq, dn, sn)? {
            return Err(Stop::GiveUp);
        }
        routes.push(router.convert_sp_to_route(sn, dn)?);
        router.mp.sg.reset();
    }

    router.hchans = extract_chans(&mut router.mp, &mut router.channels, false)?;
    router.vchans = extract_chans(&mut router.mp, &mut router.channels, true)?;
    router.assign_segs()?;
    router.assign_tracks(poll)?;
    routes
        .into_iter()
        .zip(edges)
        .map(|(rte, e)| router.spline(rte, e.p, e.q))
        .collect()
}

/// The edges `orthoEdges` routes, sorted by the distance of their nodes. With `concentrate` one for each pair of nodes.
fn sorted_edges(gv: &Gv, g: GraphId) -> Vec<EdgeId> {
    let mut ps = HashSet::new();
    let mut es = Vec::new();
    for n in gv.agnodes(g) {
        for e in gv.agoutedges(g, n) {
            let (ti, hi) = (gv.node_seq(gv.agtail(e)), gv.node_seq(gv.aghead(e)));
            if gv.concentrate && !ps.insert((ti.min(hi), ti.max(hi))) {
                continue;
            }
            let (p, q) = (gv[gv.agtail(e)].coord, gv[gv.aghead(e)].coord);
            es.push(((p.x - q.x) * (p.x - q.x) + (p.y - q.y) * (p.y - q.y), e));
        }
    }
    let mut cmp =
        |e0: &(f64, EdgeId), e1: &(f64, EdgeId)| i32::from(e0.0 > e1.0) - i32::from(e0.0 < e1.0);
    crate::graph::qsort(&mut es, &mut cmp);
    es.into_iter().map(|(_, e)| e).collect()
}

/// An edge and the control points of its route.
pub(crate) type OrthoRoute = (EdgeId, Vec<Pointf>);

/// `orthoEdges` without the call of `clip_and_install`: the edges with their control points, in the order C installs them.
/// `None` when C reports an error.
pub(crate) fn ortho_routes(gv: &Gv, g: GraphId) -> GvResult<Option<Vec<OrthoRoute>>> {
    let members = gv.agnodes(g);
    let numbers: HashMap<NodeId, usize> =
        members.iter().enumerate().map(|(i, &n)| (n, i)).collect();
    // `ND_xsize` and `ND_ysize`
    let nodes: Vec<_> = members
        .iter()
        .map(|&n| (Pointf::new(gv[n].lw + gv[n].rw, gv[n].ht), gv[n].coord))
        .collect();
    let es = sorted_edges(gv, g);
    let edges: Vec<_> = es
        .iter()
        .map(|&e| {
            let (tail, head) = (gv.agtail(e), gv.aghead(e));
            OrthoEdge {
                tail: numbers[&tail],
                head: numbers[&head],
                p: gv[tail].coord.add(gv[e].tail_port.p),
                q: gv[head].coord.add(gv[e].head_port.p),
            }
        })
        .collect();
    Ok(match route_edges(&nodes, &edges, &|| gv.poll())? {
        OrthoRoutes::Routed(splines) => Some(
            es.into_iter()
                .zip(splines)
                .filter(|(_, ps)| !ps.is_empty())
                .collect(),
        ),
        OrthoRoutes::GaveUp => Some(Vec::new()),
        OrthoRoutes::NoMaze => None,
    })
}

#[cfg(test)]
mod tests;
