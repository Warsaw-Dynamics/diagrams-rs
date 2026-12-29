/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, lib/pack: packing disconnected graphs together.
//! Based on "Disconnected Graph Layout and the Polyomino Packing Approach", K. Freivalds et al., GD0'01, LNCS 2265, pp. 378-391.
//!
//! Only what dot reaches is here: `fixed` graphs and `packRects` are left out, and the edges always come from the root graph.

mod ccomps;
#[cfg(test)]
mod tests;

use std::collections::HashSet;
use std::ops::{Add, Sub};

use crate::graph::{Gv, GvError, GvResult, qsort, strtol};
use crate::model::*;
use crate::route::{compute_bb, expandbb};

pub(crate) use ccomps::cccomps;

/// Max. avg. polyomino size
const C: f64 = 100.0;

/// `pack_mode`
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub(crate) enum PackMode {
    #[default]
    Undef,
    Clust,
    Node,
    Graph,
    Array,
    Aspect,
}

/// The `PK_` flags of the array mode.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
struct ArrayFlags {
    col_major: bool,
    user_vals: bool,
    left_align: bool,
    right_align: bool,
    top_align: bool,
    bot_align: bool,
    input_order: bool,
}

/// `pack_info`
#[derive(Clone, PartialEq, Default, Debug)]
pub(crate) struct PackInfo {
    /// no. of rows or columns
    sz: i32,
    /// margin left around objects, in points
    pub(crate) margin: i32,
    /// use splines in constructing graph shape
    pub(crate) do_splines: bool,
    /// granularity and method
    pub(crate) mode: PackMode,
    flags: ArrayFlags,
}

/// The cells of polyominoes. The original keeps them as doubles, always whole numbers.
type PointSet = HashSet<(i32, i32)>;

/// `ginfo`
struct Ginfo {
    /// half size of bounding rectangle perimeter
    perim: i32,
    /// cells in covering polyomino
    cells: Vec<(i32, i32)>,
    /// index in original array
    index: usize,
}

/// given cell size `s`, how many cells are required by size x?
fn grid(x: f64, s: i32) -> i32 {
    c_int((x / f64::from(s)).ceil())
}

/// `CELL`: Given grid cell size s, the cell containing point p
fn cell(p: Pointf, s: i32) -> Pointf {
    let s = f64::from(s);
    let cval = |v: f64| {
        if v >= 0.0 {
            v / s
        } else {
            ((v + 1.0) / s) - 1.0
        }
    };
    Pointf::new(cval(p.x), cval(p.y))
}

/// The size of a box with a margin on all sides.
fn size_with_margin(bb: &Boxf, margin: i32) -> (f64, f64) {
    let margins = 2.0 * f64::from(margin);
    (bb.ur.x - bb.ll.x + margins, bb.ur.y - bb.ll.y + margins)
}

/// Compute grid step size. This is a root of the quadratic equation a×l² + b×l + c, where a, b and c are defined below.
/// `None` when there is none; C then leaves the graphs where they are.
fn compute_step(bbs: &[Boxf], margin: i32) -> Option<i32> {
    let a = C * bbs.len() as f64 - 1.0;
    let mut c = 0.0;
    let mut b = 0.0;
    for bb in bbs {
        let (w, h) = size_with_margin(bb, margin);
        b -= w + h;
        c -= w * h;
    }
    let d = b * b - 4.0 * a * c;
    let l1 = (-b + d.sqrt()) / (2.0 * a);
    match c_int(l1) {
        0 => Some(1),
        root => Some(root).filter(|&root| root > 0),
    }
}

/// Adds the cells of a rectangle.
fn fill_box(ps: &mut PointSet, ll: Pointf, ur: Pointf) -> GvResult<()> {
    /// C has no limit. On average a graph has 100 cells.
    const MAX_CELLS: f64 = 50_000_000.0;
    let (ll, ur) = ([ll.x.round(), ll.y.round()], [ur.x.round(), ur.y.round()]);
    let is_small = ll.iter().chain(&ur).all(|v| v.abs() < f64::from(i32::MAX));
    if !is_small || (ur[0] - ll[0] + 1.0) * (ur[1] - ll[1] + 1.0) + ps.len() as f64 > MAX_CELLS {
        return Err(GvError::Limit(format!(
            "a component covers the cells {ll:?} to {ur:?} while packing"
        )));
    }
    for x in c_int(ll[0])..=c_int(ur[0]) {
        for y in c_int(ll[1])..=c_int(ur[1]) {
            ps.insert((x, y));
        }
    }
    Ok(())
}

/// Mark cells crossed by line from cell p to cell q. Bresenham's algorithm, from Graphics Gems I, pp. 99-100.
fn fill_line(p: Pointf, q: Pointf, ps: &mut PointSet) -> GvResult<()> {
    const MAX_CELL: i32 = 1 << 24;
    let (x1, y1, x2, y2) = (
        round_int(p.x),
        round_int(p.y),
        round_int(q.x),
        round_int(q.y),
    );
    if [x1, y1, x2, y2]
        .iter()
        .any(|v| !(-MAX_CELL..=MAX_CELL).contains(v))
    {
        return Err(GvError::Limit(format!(
            "an edge from cell {p:?} to {q:?} while packing"
        )));
    }
    let sgn = |x: i32| if x > 0 { 1 } else { -1 };
    let (dx, dy) = (x2 - x1, y2 - y1);
    let (ax, ay) = (dx.abs() << 1, dy.abs() << 1);
    let (sx, sy) = (sgn(dx), sgn(dy));
    let (mut x, mut y) = (x1, y1);
    if ax > ay {
        // x dominant
        let mut d = ay - (ax >> 1);
        loop {
            ps.insert((x, y));
            if x == x2 {
                return Ok(());
            }
            if d >= 0 {
                y += sy;
                d -= ax;
            }
            x += sx;
            d += ay;
        }
    }
    // y dominant
    let mut d = ax - (ay >> 1);
    loop {
        ps.insert((x, y));
        if y == y2 {
            return Ok(());
        }
        if d >= 0 {
            x += sx;
            d -= ay;
        }
        y += sy;
        d += ax;
    }
}

/// `coord`: the position of a node while packing, in points
fn coord(gv: &Gv, n: NodeId) -> Pointf {
    let [x, y] = gv[n].pos.unwrap_or_default();
    Pointf::new(72.0 * x, 72.0 * y)
}

/// How to get from a graph's coordinates to cells.
struct Placing {
    /// `MOVEPT`
    shift: Pointf,
    ssize: i32,
}

impl Placing {
    fn cell(&self, p: Pointf) -> Pointf {
        cell(p.add(self.shift), self.ssize)
    }
}

/// It appears that spline_edges always have the start point at the beginning and the end point at the end.
fn fill_edge(
    gv: &Gv,
    e: EdgeId,
    p: Pointf,
    ps: &mut PointSet,
    to: &Placing,
    info: &PackInfo,
) -> GvResult<()> {
    // If do_splines is false or the edge has not splines, use line segment
    let Some(spl) = gv[e].spl.as_deref().filter(|_| info.do_splines) else {
        return fill_line(p, to.cell(coord(gv, gv.aghead(e))), ps);
    };
    for bz in &spl.list {
        let first = (bz.sflag != 0).then_some(bz.sp);
        let last = (bz.eflag != 0).then_some(bz.ep);
        let points: Vec<Pointf> = first
            .into_iter()
            .chain(bz.list.iter().copied())
            .chain(last)
            .map(|p| to.cell(p))
            .collect();
        for pair in points.windows(2) {
            fill_line(pair[0], pair[1], ps)?;
        }
    }
    Ok(())
}

fn round_point(p: Pointf) -> Pointf {
    Pointf::new(p.x.round(), p.y.round())
}

fn round_box(b: &Boxf) -> Boxf {
    Boxf {
        ll: round_point(b.ll),
        ur: round_point(b.ur),
    }
}

fn half_perimeter(bb: &Boxf, margin: i32, ssize: i32) -> i32 {
    let (w, h) = size_with_margin(bb, margin);
    grid(w, ssize).wrapping_add(grid(h, ssize))
}

/// Generate polyomino info from graph using the bounding box of the graph.
fn gen_box(bb0: &Boxf, index: usize, ssize: i32, margin: i32) -> GvResult<Ginfo> {
    let bb = round_box(bb0);
    let mut ps = PointSet::new();
    let m = f64::from(margin);
    let ll = Pointf::new(0.0 - m, 0.0 - m);
    let ur = Pointf::new(0.0 + bb.ur.x - bb.ll.x + m, 0.0 + bb.ur.y - bb.ll.y + m);
    fill_box(&mut ps, cell(ll, ssize), cell(ur, ssize))?;
    Ok(Ginfo {
        perim: half_perimeter(bb0, margin, ssize),
        cells: ps.into_iter().collect(),
        index,
    })
}

/// Adds the cells of a node.
fn fill_node(
    gv: &Gv,
    n: NodeId,
    pt: Pointf,
    ps: &mut PointSet,
    ssize: i32,
    margin: i32,
) -> GvResult<()> {
    let info = &gv[n];
    let m = f64::from(margin);
    let s2 = round_point(Pointf::new(
        m + (info.lw + info.rw) / 2.0,
        m + info.ht / 2.0,
    ));
    fill_box(ps, cell(pt.sub(s2), ssize), cell(pt.add(s2), ssize))
}

/// Generate polyomino info from graph.
/// We add all cells covered partially by the bounding box of the node. If do_splines is true and an edge has a spline, we use
/// the polyline determined by the control point. Otherwise, we use each cell crossed by a straight edge between the head and
/// tail. If mode = Clust, we use the graph's clust array to treat the top level clusters like large nodes.
fn gen_poly(
    gv: &mut Gv,
    root: GraphId,
    g: GraphId,
    index: usize,
    ssize: i32,
    pinfo: &PackInfo,
) -> GvResult<Ginfo> {
    let margin = pinfo.margin;
    let bb = gv[g].bb;
    let mut ps = PointSet::new();
    let shift = Pointf::new(0.0 - bb.ll.x.round(), 0.0 - bb.ll.y.round());
    let to = Placing { shift, ssize };
    let nodes = gv.agnodes(g);

    if pinfo.mode == PackMode::Clust {
        // do bbox of top clusters
        for subg in gv[g].clust.clone() {
            let mut bb = round_box(&gv[subg].bb);
            if bb.ur.x > bb.ll.x && bb.ur.y > bb.ll.y {
                let m = Pointf::new(f64::from(margin), f64::from(margin));
                bb.ll = bb.ll.add(shift).sub(m);
                bb.ur = bb.ur.add(shift).add(m);
                fill_box(&mut ps, cell(bb.ll, ssize), cell(bb.ur, ssize))?;
                // note which nodes are in clusters
                for n in gv.agnodes(subg) {
                    gv[n].clust = Some(subg);
                }
            }
        }
    }

    // now do remaining nodes and edges
    for n in nodes {
        gv.poll()?;
        let pt = round_point(coord(gv, n)).add(shift);
        let clust = gv[n].clust.filter(|_| pinfo.mode == PackMode::Clust);
        if clust.is_none() {
            fill_node(gv, n, pt, &mut ps, ssize, margin)?;
        }
        let pt = round_point(cell(pt, ssize));
        for e in gv.agoutedges(root, n) {
            if clust.is_some() && clust == gv[gv.aghead(e)].clust {
                continue;
            }
            fill_edge(gv, e, pt, &mut ps, &to, pinfo)?;
        }
    }
    Ok(Ginfo {
        perim: half_perimeter(&bb, margin, ssize),
        cells: ps.into_iter().collect(),
        index,
    })
}

/// The places taken so far, and the grid.
struct Plane<'a> {
    ps: PointSet,
    step: i32,
    margin: i32,
    bbs: &'a [Boxf],
}

impl Plane<'_> {
    /// Check if polyomino fits at given point. If so, add cells to pointset and return the place.
    fn fit(&mut self, x: i32, y: i32, info: &Ginfo) -> Option<Pointf> {
        let moved = |&(cx, cy): &(i32, i32)| (cx.wrapping_add(x), cy.wrapping_add(y));
        if info.cells.iter().any(|cell| self.ps.contains(&moved(cell))) {
            return None;
        }
        self.ps.extend(info.cells.iter().map(moved));
        let ll = round_point(self.bbs[info.index].ll);
        let at = |cell: i32| f64::from(self.step.wrapping_mul(cell));
        Some(Pointf::new(at(x) - ll.x, at(y) - ll.y))
    }

    /// Search for points on concentric "circles" out from the origin. Check if polyomino can be placed with bounding box origin
    /// at point. First graph (i == 0) is centered on the origin if possible.
    fn place_graph(
        &mut self,
        i: usize,
        info: &Ginfo,
        poll: &dyn Fn() -> GvResult<()>,
    ) -> GvResult<Pointf> {
        let bb = self.bbs[info.index];
        if i == 0 {
            let (w, h) = size_with_margin(&bb, self.margin);
            let (w, h) = (grid(w, self.step), grid(h, self.step));
            if let Some(place) = self.fit(-w / 2, -h / 2, info) {
                return Ok(place);
            }
        }
        if let Some(place) = self.fit(0, 0, info) {
            return Ok(place);
        }
        let is_wide = (bb.ur.x - bb.ll.x).ceil() >= (bb.ur.y - bb.ll.y).ceil();
        for bnd in 1..i32::MAX {
            poll()?;
            for (x, y) in ring(bnd, is_wide) {
                if let Some(place) = self.fit(x, y, info) {
                    return Ok(place);
                }
            }
        }
        Err(GvError::Failed("no place for a component".into()))
    }
}

/// The points of a square around the origin in the order they are tried.
fn ring(bnd: i32, is_wide: bool) -> impl Iterator<Item = (i32, i32)> {
    // from the middle of the bottom, counterclockwise; for tall graphs from the middle of the left side, which is the same turned
    let bottom = (0..bnd).map(move |x| (x, -bnd));
    let right = (-bnd..bnd).map(move |y| (bnd, y));
    let top = (-bnd + 1..=bnd).rev().map(move |x| (x, bnd));
    let left = (-bnd + 1..=bnd).rev().map(move |y| (-bnd, y));
    let rest = (-bnd..0).map(move |x| (x, -bnd));
    let turn = move |(x, y): (i32, i32)| if is_wide { (x, y) } else { (y, -x) };
    bottom
        .chain(right)
        .chain(top)
        .chain(left)
        .chain(rest)
        .map(turn)
}

/// step to the next iteration of a matrix cell loop
fn inc(is_row_major: bool, (c, r): (usize, usize), nc: usize, nr: usize) -> (usize, usize) {
    match (is_row_major, c + 1 == nc, r + 1 == nr) {
        (true, true, _) => (0, r + 1),
        (true, false, _) => (c + 1, r),
        (false, _, true) => (c + 1, 0),
        (false, _, false) => (c, r + 1),
    }
}

/// `arrayRects`; `vals` are the user's sort values
fn array_rects(gs: &[Boxf], pinfo: &PackInfo, vals: Option<&[u32]>) -> Vec<Pointf> {
    let ng = gs.len();
    let flags = pinfo.flags;
    // set up no. of rows and columns; more than there are graphs changes nothing
    let major = match usize::try_from(pinfo.sz) {
        Ok(sz) if sz > 0 => sz.min(ng),
        _ => (ng as f64).sqrt().ceil() as usize,
    };
    let minor = ng.div_ceil(major);
    let (nr, nc) = if flags.col_major {
        (major, minor)
    } else {
        (minor, major)
    };
    let row_major = !flags.col_major;

    let margin = f64::from(pinfo.margin);
    let sizes: Vec<_> = gs
        .iter()
        .map(|bb| (bb.ur.x - bb.ll.x + margin, bb.ur.y - bb.ll.y + margin))
        .collect();
    let mut sinfo: Vec<usize> = (0..ng).collect();
    if let Some(vals) = vals {
        sinfo.sort_by_key(|&i| vals[i]);
    } else if !flags.input_order {
        let half = |i: usize| sizes[i].1 + sizes[i].0;
        qsort(&mut sinfo, &mut |&x, &y| {
            i32::from(half(x) < half(y)) - i32::from(half(x) > half(y))
        });
    }

    // compute column widths and row heights
    let mut widths = vec![0.0; nc + 1];
    let mut heights = vec![0.0; nr + 1];
    let mut at = (0, 0);
    for &i in &sinfo {
        widths[at.0] = fmax(widths[at.0], sizes[i].0);
        heights[at.1] = fmax(heights[at.1], sizes[i].1);
        at = inc(row_major, at, nc, nr);
    }

    // convert widths and heights to positions
    let mut wd = 0.0;
    for width in &mut widths {
        let v = std::mem::replace(width, wd);
        wd += v;
    }
    let mut ht = 0.0;
    for i in (1..=nr).rev() {
        let v = heights[i - 1];
        heights[i] = ht;
        ht += v;
    }
    heights[0] = ht;

    // position rects
    let mut places = vec![Pointf::default(); ng];
    at = (0, 0);
    for idx in sinfo {
        let bb = gs[idx];
        let (c, r) = at;
        places[idx].x = if flags.left_align {
            widths[c].round()
        } else if flags.right_align {
            (widths[c + 1] - (bb.ur.x - bb.ll.x)).round()
        } else {
            ((widths[c] + widths[c + 1] - bb.ur.x - bb.ll.x) / 2.0).round()
        };
        places[idx].y = if flags.top_align {
            (heights[r] - (bb.ur.y - bb.ll.y)).round()
        } else if flags.bot_align {
            heights[r + 1].round()
        } else {
            ((heights[r] + heights[r + 1] - bb.ur.y - bb.ll.y) / 2.0).round()
        };
        at = inc(row_major, at, nc, nr);
    }
    places
}

/// Given a collection of graphs, reposition them in the plane to not overlap but pack "nicely". Returns the points to which
/// graphs should be translated.
fn poly_graphs(
    gv: &mut Gv,
    gs: &[GraphId],
    root: GraphId,
    pinfo: &PackInfo,
    bbs: &[Boxf],
) -> GvResult<Option<Vec<Pointf>>> {
    // calculate grid size
    let Some(step) = compute_step(bbs, pinfo.margin) else {
        return Ok(None);
    };

    // generate polyomino cover for the graphs
    let mut info = Vec::with_capacity(gs.len());
    for (i, &g) in gs.iter().enumerate() {
        info.push(if pinfo.mode == PackMode::Graph {
            gen_box(&bbs[i], i, step, pinfo.margin)?
        } else {
            gen_poly(gv, root, g, i, step, pinfo)?
        });
    }
    // descending, by perimeter
    info.sort_by_key(|info| std::cmp::Reverse(info.perim));

    let mut plane = Plane {
        ps: PointSet::new(),
        step,
        margin: pinfo.margin,
        bbs,
    };
    let mut places = vec![Pointf::default(); gs.len()];
    for (i, info) in info.iter().enumerate() {
        places[info.index] = plane.place_graph(i, info, &|| gv.poll())?;
    }
    Ok(Some(places))
}

/// `putGraphs`; `None` when the mode does not say where to put graphs.
fn put_graphs(
    gv: &mut Gv,
    gs: &[GraphId],
    root: GraphId,
    pinfo: &PackInfo,
) -> GvResult<Option<Vec<Pointf>>> {
    if gs.is_empty() {
        return Ok(None);
    }
    for &g in gs {
        compute_bb(gv, g);
    }
    let bbs: Vec<Boxf> = gs.iter().map(|&g| gv[g].bb).collect();
    match pinfo.mode {
        PackMode::Aspect => Ok(None),
        PackMode::Array => {
            let sort_value = |&g: &GraphId| {
                let (value, len) = gv.agget(g, "sortv").map_or((0, 0), strtol);
                if len > 0 {
                    u32::try_from(value as i32).unwrap_or(0)
                } else {
                    0
                }
            };
            let vals = pinfo
                .flags
                .user_vals
                .then(|| gs.iter().map(sort_value).collect::<Vec<_>>());
            Ok(Some(array_rects(&bbs, pinfo, vals.as_deref())))
        }
        _ => poly_graphs(gv, gs, root, pinfo, &bbs),
    }
}

/// Translate all of the edge components by the given offset.
fn shift_edge(gv: &mut Gv, e: EdgeId, d: Pointf) {
    let info = &mut gv[e];
    for bz in info.spl.iter_mut().flat_map(|spl| &mut spl.list) {
        for p in &mut bz.list {
            *p = p.add(d);
        }
        if bz.sflag != 0 {
            bz.sp = bz.sp.add(d);
        }
        if bz.eflag != 0 {
            bz.ep = bz.ep.add(d);
        }
    }
    for l in [info.label, info.xlabel, info.head_label, info.tail_label]
        .into_iter()
        .flatten()
    {
        gv[l].pos = gv[l].pos.add(d);
    }
}

fn shift_graph(gv: &mut Gv, g: GraphId, d: Pointf) {
    let bb = &mut gv[g].bb;
    *bb = Boxf {
        ll: bb.ll.add(d),
        ur: bb.ur.add(d),
    };
    if let Some(l) = gv[g].label.filter(|&l| gv[l].set) {
        gv[l].pos = gv[l].pos.add(d);
    }
    for subg in gv[g].clust.clone() {
        shift_graph(gv, subg, d);
    }
}

/// The function takes graphs gs and a similar number of points pp and translates each graph so that the lower left corner of the
/// bounding box of graph gs\[i\] is at point pp\[i\]. To do this, it assumes the bb field accurately reflects the current graph
/// layout. The graph is repositioned by translating the pos and coord fields of each node appropriately.
fn shift_graphs(gv: &mut Gv, gs: &[GraphId], pp: &[Pointf], root: GraphId, do_splines: bool) {
    for (&g, &d) in gs.iter().zip(pp) {
        let (fx, fy) = (ps2inch(d.x), ps2inch(d.y));
        for n in gv.agnodes(g) {
            let info = &mut gv[n];
            if let Some([x, y]) = &mut info.pos {
                *x += fx;
                *y += fy;
            }
            info.coord = info.coord.add(d);
            if let Some(l) = info.xlabel {
                gv[l].pos = gv[l].pos.add(d);
            }
            if do_splines {
                for e in gv.agoutedges(root, n) {
                    shift_edge(gv, e, d);
                }
            }
        }
        shift_graph(gv, g, d);
    }
}

/// Packs subgraphs of given root graph, then recalculates root's bounding box. Note that it does not recompute subgraph bounding
/// boxes. Cluster bounding boxes are recomputed in shift_graphs.
pub(crate) fn pack_subgraphs(
    gv: &mut Gv,
    gs: &[GraphId],
    root: GraphId,
    info: &PackInfo,
) -> GvResult<()> {
    let Some(pp) = put_graphs(gv, gs, root, info)? else {
        return Ok(());
    };
    shift_graphs(gv, gs, &pp, root, info.do_splines);
    compute_bb(gv, root);
    let mut bb = gv[root].bb;
    for cl in gs.iter().flat_map(|&g| &gv[g].clust) {
        expandbb(&mut bb, gv[*cl].bb);
    }
    gv[root].bb = bb;
    Ok(())
}

/// `parsePackModeInfo` for the attribute "packmode"; `Undef` when it names no mode. The margin is not set.
pub(crate) fn get_pack_mode_info(gv: &Gv, g: GraphId) -> PackInfo {
    let mut info = PackInfo::default();
    let Some(p) = gv.agget(g, "packmode").map(|p| p.as_str()) else {
        return info;
    };
    if let Some(p) = p.strip_prefix("array") {
        info.mode = PackMode::Array;
        let rest = check_flags(p, &mut info.flags);
        info.sz = (strtol(rest).0 as i32).max(0);
        return info;
    }
    info.mode = match p {
        "cluster" => PackMode::Clust,
        "graph" => PackMode::Graph,
        "node" => PackMode::Node,
        _ if p.starts_with("aspect") => PackMode::Aspect,
        _ => PackMode::Undef,
    };
    info
}

/// `chkFlags`: reads the letters after `_` and gives the rest.
fn check_flags<'a>(p: &'a str, flags: &mut ArrayFlags) -> &'a str {
    let Some(letters) = p.strip_prefix('_') else {
        return p;
    };
    for (i, c) in letters.bytes().enumerate() {
        match c {
            b'c' => flags.col_major = true,
            b'i' => flags.input_order = true,
            b'u' => flags.user_vals = true,
            b't' => flags.top_align = true,
            b'b' => flags.bot_align = true,
            b'l' => flags.left_align = true,
            b'r' => flags.right_align = true,
            _ => return letters.get(i..).unwrap_or(""),
        }
    }
    ""
}

/// `getPack`: the attribute "pack" of g. `None` if not defined or negative; `default` if defined but not a number.
pub(crate) fn get_pack(gv: &Gv, g: GraphId, default: i32) -> Option<i32> {
    let p = gv.agget(g, "pack")?;
    let (value, len) = strtol(p);
    if len > 0 && value as i32 >= 0 {
        return Some(value as i32);
    }
    p.starts_with(['t', 'T']).then_some(default)
}
