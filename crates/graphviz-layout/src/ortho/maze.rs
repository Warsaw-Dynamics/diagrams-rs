/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, lib/ortho/maze.c: the channels between the nodes and the graph to search in.

use std::cmp::Ordering;

use super::partition::partition;
use super::sgraph::Sgraph;
use super::trapezoid::dfp_cmp;
use crate::cdt::DtTree;
use crate::graph::{GvError, GvResult};
use crate::model::{Boxf, Pointf};
use crate::pathplan::cmath::{fmax, fmin};

const MARGIN: f64 = 36.0;

pub(super) const M_RIGHT: usize = 0;
pub(super) const M_TOP: usize = 1;
pub(super) const M_LEFT: usize = 2;
pub(super) const M_BOTTOM: usize = 3;

/// `cell`
#[derive(Clone, Default)]
pub(super) struct Cell {
    /// `MZ_ISNODE`: cell corresponds to node
    pub is_node: bool,
    /// `MZ_VSCAN`: cell already inserted in vertical channel
    pub is_vscan: bool,
    /// `MZ_HSCAN`: cell already inserted in horizontal channel
    pub is_hscan: bool,
    /// `MZ_SMALLV`: cell has small height corresponding to a small height node
    is_small_v: bool,
    /// `MZ_SMALLH`: cell has small width corresponding to a small width node
    is_small_h: bool,
    /// links between the sides, bends first
    edges: Vec<usize>,
    /// right, top, left and bottom, or for a node all neighbours
    pub sides: Vec<Option<usize>>,
    pub bb: Boxf,
}

/// `maze` without the channels
pub(super) struct Maze {
    /// `cells` and after them `gcells`, the ones of the nodes
    pub cells: Vec<Cell>,
    /// number of cells not corresponding to graph nodes
    pub ncells: usize,
    pub sg: Sgraph,
}

const MU: f64 = 500.0; /* weight of bends */
const BIG: f64 = 16384.0;

/// `CHANSZ`
fn chansz(w: f64) -> f64 {
    (w - 3.0) / 2.0
}

/// `IS_SMALL`
fn is_small(v: f64) -> bool {
    chansz(v) < 2.0
}

/// `vcmpid`: compares points by X and then by Y
fn vcmpid(key1: Pointf, key2: Pointf) -> Ordering {
    dfp_cmp(key1.x, key2.x).then_with(|| dfp_cmp(key1.y, key2.y))
}

/// `hcmpid`: compares points by Y and then by X
fn hcmpid(key1: Pointf, key2: Pointf) -> Ordering {
    dfp_cmp(key1.y, key2.y).then_with(|| dfp_cmp(key1.x, key2.x))
}

/// Points with their search nodes (`snodeitem`), sorted by `vcmpid` or `hcmpid`.
struct Borders {
    dict: DtTree<(Pointf, usize)>,
    cmp: fn(Pointf, Pointf) -> Ordering,
    is_vert: bool,
}

impl Borders {
    /// `findSVert`: finds a search node by point or creates it
    fn find_svert(&mut self, g: &mut Sgraph, p: Pointf) -> usize {
        let cmp = self.cmp;
        if let Some(n) = self.dict.dtmatch(|item| cmp(p, item.0)) {
            return self.dict.item(n).1;
        }
        let np = g.create_snode(self.is_vert);
        self.dict.insert_in_set((p, np), |item| cmp(p, item.0));
        np
    }

    /// The nodes from the one at `p` on, as long as they are before `end`.
    fn run_from(&mut self, p: Pointf, is_inside: impl Fn(Pointf) -> bool) -> Vec<usize> {
        let cmp = self.cmp;
        let mut run = Vec::new();
        let mut np = self.dict.dtmatch(|item| cmp(p, item.0));
        while let Some(n) = np {
            let (at, node) = *self.dict.item(n);
            // With points closer than the tolerance C could go round in a circle.
            if !is_inside(at) || run.len() > 4 * self.dict.len() {
                break;
            }
            run.push(node);
            np = self.dict.dtnext(n, |item| cmp(at, item.0));
        }
        run
    }
}

impl Maze {
    /// `BEND`
    fn is_bend(&self, e: usize) -> bool {
        let edge = &self.sg.edges[e];
        self.sg.nodes[edge.v1].is_vert != self.sg.nodes[edge.v2].is_vert
    }

    /// `updateWt`: when a bound is reached, the weight becomes huge
    fn update_wt(&mut self, e: usize, sz: f64) {
        let ep = &mut self.sg.edges[e];
        ep.cnt += 1;
        if f64::from(ep.cnt) > sz {
            ep.cnt = 0;
            ep.weight += BIG;
        }
    }

    /// `updateWts`: always updates the bent edges belonging to a cell. A horizontal/vertical edge is updated only if the
    /// edge traversed is bent, or if it is the traversed edge.
    pub fn update_wts(&mut self, cp: usize, ep: usize) {
        let is_bend = self.is_bend(ep);
        let bb = self.cells[cp].bb;
        let hsz = chansz(bb.ur.y - bb.ll.y);
        let vsz = chansz(bb.ur.x - bb.ll.x);
        let minsz = fmin(hsz, vsz);
        /* Bend edges are added first */
        let mut is_in_bends = true;
        for i in 0..self.cells[cp].edges.len() {
            let e = self.cells[cp].edges[i];
            is_in_bends &= self.is_bend(e);
            if is_in_bends {
                self.update_wt(e, minsz);
            } else if is_bend || e == ep {
                let is_horz = self.sg.nodes[self.sg.edges[e].v1].is_vert;
                self.update_wt(e, if is_horz { hsz } else { vsz });
            }
        }
    }

    /// The cells on one side of the node's cell `cp`, up to the next node (part of `markSmall`).
    fn small_neighbours(&self, cp: usize, onp: usize) -> GvResult<Vec<usize>> {
        let node = &self.sg.nodes[onp];
        // onp on the right or the top of cp, or on the left or the bottom
        let ahead = usize::from(node.cells[0] == Some(cp));
        let side = match (node.is_vert, ahead) {
            (true, 1) => M_RIGHT,
            (true, _) => M_LEFT,
            (false, 1) => M_TOP,
            (false, _) => M_BOTTOM,
        };
        let mut marked = Vec::new();
        let mut next = node.cells[ahead];
        loop {
            let ocp = next.ok_or_else(|| missing_cell(onp))?;
            marked.push(ocp);
            if marked.len() > self.cells.len() {
                return Err(GvError::Failed(
                    "ortho: the cells go round in a circle".to_owned(),
                ));
            }
            // A cell of another node has a list of neighbours here; C takes the one at that place too.
            let Some(onp) = self.cells[ocp].sides.get(side).copied().flatten() else {
                break;
            };
            next = self.sg.nodes[onp].cells[ahead];
            if next.is_some_and(|cell| self.cells[cell].is_node) {
                break;
            }
        }
        Ok(marked)
    }

    /// `markSmall`: cp corresponds to a real node. If it is small, its associated cells should be marked as usable.
    fn mark_small(&mut self, cp: usize) -> GvResult<()> {
        let bb = self.cells[cp].bb;
        for (size, is_vert) in [(bb.ur.y - bb.ll.y, true), (bb.ur.x - bb.ll.x, false)] {
            if !is_small(size) {
                continue;
            }
            for onp in self.cells[cp].sides.clone().into_iter().flatten() {
                if self.sg.nodes[onp].is_vert != is_vert {
                    continue;
                }
                for ocp in self.small_neighbours(cp, onp)? {
                    if is_vert {
                        self.cells[ocp].is_small_v = true;
                    } else {
                        self.cells[ocp].is_small_h = true;
                    }
                }
            }
        }
        Ok(())
    }

    /// `createSEdges`
    fn create_sedges(&mut self, cp: usize) -> GvResult<()> {
        let cell = &mut self.cells[cp];
        let bb = cell.bb;
        let mut hwt = bb.ur.x - bb.ll.x;
        let mut vwt = bb.ur.y - bb.ll.y;
        let mut wt = (hwt + vwt) / 2.0 + MU;

        /* We automatically make small channels have high cost to guide routes to */
        /* more spacious channels. */
        if is_small(bb.ur.y - bb.ll.y) && !cell.is_small_v {
            hwt = BIG;
            wt = BIG;
        }
        if is_small(bb.ur.x - bb.ll.x) && !cell.is_small_h {
            vwt = BIG;
            wt = BIG;
        }
        let links = [
            (M_LEFT, M_TOP, wt),
            (M_TOP, M_RIGHT, wt),
            (M_LEFT, M_BOTTOM, wt),
            (M_BOTTOM, M_RIGHT, wt),
            (M_TOP, M_BOTTOM, vwt),
            (M_LEFT, M_RIGHT, hwt),
        ];
        for (from, to, weight) in links {
            if let (Some(v0), Some(v1)) = (cell.sides[from], cell.sides[to]) {
                cell.edges.push(self.sg.create_sedge(v0, v1, weight)?);
            }
        }
        Ok(())
    }

    /// `mkMazeGraph`
    fn make_graph(&mut self, bb: &Boxf) -> GvResult<()> {
        let mut verts = Borders {
            dict: DtTree::new(),
            cmp: vcmpid,
            is_vert: true,
        };
        let mut hors = Borders {
            dict: DtTree::new(),
            cmp: hcmpid,
            is_vert: false,
        };
        let g = &mut self.sg;

        /* For each cell, create if necessary and attach a node in search */
        /* corresponding to each internal face. The node also gets */
        /* a pointer to the cell. */
        for (i, cp) in self.cells[..self.ncells].iter_mut().enumerate() {
            cp.sides = vec![None; 4];
            let faces = [
                (
                    cp.bb.ur.x < bb.ur.x,
                    true,
                    Pointf::new(cp.bb.ur.x, cp.bb.ll.y),
                    0,
                    M_RIGHT,
                ),
                (
                    cp.bb.ur.y < bb.ur.y,
                    false,
                    Pointf::new(cp.bb.ll.x, cp.bb.ur.y),
                    0,
                    M_TOP,
                ),
                (cp.bb.ll.x > bb.ll.x, true, cp.bb.ll, 1, M_LEFT),
                (cp.bb.ll.y > bb.ll.y, false, cp.bb.ll, 1, M_BOTTOM),
            ];
            for (is_internal, is_vert, pt, end, side) in faces {
                if is_internal {
                    let borders = if is_vert { &mut verts } else { &mut hors };
                    let np = borders.find_svert(g, pt);
                    g.nodes[np].cells[end] = Some(i);
                    cp.sides[side] = Some(np);
                }
            }
        }

        /* For each gcell, corresponding to a node in the input graph, */
        /* connect it to its corresponding search nodes. */
        for i in self.ncells..self.cells.len() {
            let cp = &mut self.cells[i];
            let bb = cp.bb;
            let is_left_of_end = |p: Pointf| p.x < bb.ur.x;
            let is_below_end = |p: Pointf| p.y < bb.ur.y;
            let runs = [
                (hors.run_from(bb.ll, is_left_of_end), 1),
                (verts.run_from(bb.ll, is_below_end), 1),
                (
                    hors.run_from(Pointf::new(bb.ll.x, bb.ur.y), is_left_of_end),
                    0,
                ),
                (
                    verts.run_from(Pointf::new(bb.ur.x, bb.ll.y), is_below_end),
                    0,
                ),
            ];
            for (run, end) in runs {
                for np in run {
                    cp.sides.push(Some(np));
                    g.nodes[np].cells[end] = Some(i);
                }
            }
        }

        /* Mark cells that are small because of a small node, not because of the close */
        /* alignment of two rectangles. */
        for i in self.ncells..self.cells.len() {
            self.mark_small(i)?;
        }

        /* two dummy nodes used for real nodes */
        self.sg
            .nodes
            .resize_with(self.sg.nnodes + 2, Default::default);
        let maxdeg = self.cells[self.ncells..]
            .iter()
            .map(|cp| cp.sides.len())
            .max()
            .unwrap_or(0);
        self.sg.init_sedges(maxdeg);

        for i in 0..self.ncells {
            self.create_sedges(i)?;
        }

        // `chkSgraph`
        let is_open = |node: &super::sgraph::Snode| node.cells.contains(&None);
        if let Some(np) = self.sg.nodes[..self.sg.nnodes].iter().position(is_open) {
            return Err(missing_cell(np));
        }
        /* save core graph state */
        self.sg.gsave();
        Ok(())
    }

    /// `mkMaze`: `nodes` are the sizes and centres of the nodes. `None` when the space cannot be divided.
    pub fn new(
        nodes: &[(Pointf, Pointf)],
        poll: &dyn Fn() -> GvResult<()>,
    ) -> GvResult<Option<Self>> {
        let mut bbs = Vec::with_capacity(nodes.len());
        let far = f64::MAX;
        let mut all = Boxf {
            ll: Pointf::new(far, far),
            ur: Pointf::new(-far, -far),
        };
        for &(size, coord) in nodes {
            let w2 = fmax(1.0, size.x / 2.0);
            let h2 = fmax(1.0, size.y / 2.0);
            let bb = Boxf {
                ll: Pointf::new(coord.x - w2, coord.y - h2),
                ur: Pointf::new(coord.x + w2, coord.y + h2),
            };
            all.ll.x = fmin(all.ll.x, bb.ll.x);
            all.ll.y = fmin(all.ll.y, bb.ll.y);
            all.ur.x = fmax(all.ur.x, bb.ur.x);
            all.ur.y = fmax(all.ur.y, bb.ur.y);
            bbs.push(bb);
        }
        all.ll.x -= MARGIN;
        all.ll.y -= MARGIN;
        all.ur.x += MARGIN;
        all.ur.y += MARGIN;
        let Some(rects) = partition(&bbs, &all, poll)? else {
            return Ok(None);
        };

        let ncells = rects.len();
        let rects = rects.into_iter().map(|bb| Cell {
            bb,
            ..Cell::default()
        });
        let gcells = bbs.into_iter().map(|bb| Cell {
            bb,
            is_node: true,
            ..Cell::default()
        });
        let mut mp = Self {
            cells: rects.chain(gcells).collect(),
            ncells,
            sg: Sgraph::default(),
        };
        mp.make_graph(&all)?;
        Ok(Some(mp))
    }
}

pub(super) fn missing_cell(node: usize) -> GvError {
    GvError::Failed(format!("ortho: no cell on one side of search node {node}"))
}
