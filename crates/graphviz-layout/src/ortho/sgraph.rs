/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, lib/ortho/sgraph.c and fPQ.c: the search graph and shortest paths in it.

use crate::graph::{GvError, GvResult};
use crate::pathplan::cmath::to_int;

const UNSEEN: i32 = i32::MIN;

/// `snode`: a border between two cells. The two after the last are for the ends of the edge that is routed.
#[derive(Clone, Default)]
pub(super) struct Snode {
    pub n_val: i32,
    pub n_idx: usize,
    pub n_dad: Option<usize>,
    pub n_edge: usize,
    /// left or bottom, then top or right cell
    pub cells: [Option<usize>; 2],
    /// the place in `Sgraph::adj` of the list of edges incident on this node
    adj_edge_list: usize,
    n_adj: usize,
    save_n_adj: usize,
    /// true if node corresponds to vertical segment
    pub is_vert: bool,
}

/// `sedge`
#[derive(Clone)]
pub(super) struct Sedge {
    pub weight: f64,
    /// paths using edge
    pub cnt: i32,
    pub v1: usize,
    pub v2: usize,
}

/// `sgraph`
#[derive(Default)]
pub(super) struct Sgraph {
    pub nnodes: usize,
    pub nodes: Vec<Snode>,
    pub edges: Vec<Sedge>,
    nedges: usize,
    /// The lists of incident edges of all nodes, one after the other. C reserves 6 places for each, which are too few for
    /// some borders of input nodes that touch: a longer list goes on in the place of the next, and the two overwrite each
    /// other. Paths depend on it.
    adj: Vec<usize>,
    save_nnodes: usize,
    save_nedges: usize,
}

impl Sgraph {
    /// `gsave`
    pub fn gsave(&mut self) {
        self.save_nnodes = self.nnodes;
        self.save_nedges = self.nedges;
        for node in &mut self.nodes {
            node.save_n_adj = node.n_adj;
        }
    }

    /// `reset`
    pub fn reset(&mut self) {
        self.nnodes = self.save_nnodes;
        self.nedges = self.save_nedges;
        for (i, node) in self.nodes.iter_mut().enumerate() {
            node.n_adj = if i < self.nnodes { node.save_n_adj } else { 0 };
        }
    }

    /// `initSEdges`
    pub fn init_sedges(&mut self, maxdeg: usize) {
        for (i, node) in self.nodes.iter_mut().enumerate() {
            node.adj_edge_list = 6 * i.min(self.nnodes) + maxdeg * i.saturating_sub(self.nnodes);
        }
        self.adj = vec![0; 6 * self.nnodes + 2 * maxdeg];
    }

    /// `addEdgeToNode`
    fn add_edge_to_node(&mut self, np: usize, idx: usize) -> GvResult<()> {
        let node = &mut self.nodes[np];
        let Some(place) = self.adj.get_mut(node.adj_edge_list + node.n_adj) else {
            // C writes outside of the array.
            return Err(GvError::Failed(format!(
                "ortho: too many edges at search node {np}"
            )));
        };
        *place = idx;
        node.n_adj += 1;
        Ok(())
    }

    /// `createSNode`
    pub fn create_snode(&mut self, is_vert: bool) -> usize {
        self.nodes.push(Snode {
            is_vert,
            ..Snode::default()
        });
        self.nnodes += 1;
        self.nnodes - 1
    }

    /// `createSEdge`
    pub fn create_sedge(&mut self, v1: usize, v2: usize, weight: f64) -> GvResult<usize> {
        let idx = self.nedges;
        self.nedges += 1;
        // Edges after the last stay readable, for the lists that overwrite each other.
        let edge = Sedge {
            weight,
            cnt: 0,
            v1,
            v2,
        };
        match self.edges.get_mut(idx) {
            Some(place) => *place = edge,
            None => self.edges.push(edge),
        }
        self.add_edge_to_node(v1, idx)?;
        self.add_edge_to_node(v2, idx)?;
        Ok(idx)
    }

    /// `shortPath`: the path of least weight is `to`, `n_dad` of it, and so on to `from`. False when C gives up.
    pub fn short_path(&mut self, pq: &mut Pq, from: usize, to: usize) -> GvResult<bool> {
        for node in &mut self.nodes[..self.nnodes] {
            node.n_val = UNSEEN;
        }
        pq.heap.truncate(1);
        if !pq.insert(self, from)? {
            return Ok(false);
        }
        self.nodes[from].n_dad = None;
        self.nodes[from].n_val = 0;

        while let Some(n) = pq.remove(self)? {
            self.nodes[n].n_val = self.nodes[n].n_val.wrapping_neg();
            if n == to {
                return Ok(true);
            }
            for y in 0..self.nodes[n].n_adj {
                let idx = self.adj[self.nodes[n].adj_edge_list + y];
                let e = &self.edges[idx];
                let adjn = if e.v1 == n { e.v2 } else { e.v1 };
                let val = self.nodes[adjn].n_val;
                if val >= 0 {
                    continue;
                }
                let d = to_int(-(f64::from(self.nodes[n].n_val) + e.weight));
                if val == UNSEEN {
                    self.nodes[adjn].n_val = d;
                    if !pq.insert(self, adjn)? {
                        return Ok(false);
                    }
                } else if val < d {
                    self.nodes[adjn].n_val = d;
                    pq.upheap(self, self.nodes[adjn].n_idx)?;
                } else {
                    continue;
                }
                self.nodes[adjn].n_dad = Some(n);
                self.nodes[adjn].n_edge = idx;
            }
        }
        // There is no path to `to`. As in C, its `n_dad` is the one of an earlier search then, if there was any.
        Ok(true)
    }
}

/// The place of the guard in the heap, whose value is 0 and larger than all others
const GUARD: usize = usize::MAX;

/// `pq_t`
pub(super) struct Pq {
    /// place 0 is the guard's
    heap: Vec<usize>,
    size: usize,
}

impl Pq {
    /// `PQgen`
    pub fn new(size: usize) -> Self {
        Self {
            heap: vec![GUARD],
            size,
        }
    }

    fn val(&self, g: &Sgraph, k: usize) -> i32 {
        g.nodes.get(self.heap[k]).map_or(0, |node| node.n_val)
    }

    /// `PQupheap`
    fn upheap(&mut self, g: &mut Sgraph, mut k: usize) -> GvResult<()> {
        let x = self.heap[k];
        let v = g.nodes[x].n_val;
        if v > 0 {
            // Larger than the guard: C does not end.
            return Err(GvError::Failed(format!("ortho: a path is too long ({v})")));
        }
        let mut next = k / 2;
        while self.val(g, next) < v {
            self.heap[k] = self.heap[next];
            g.nodes[self.heap[k]].n_idx = k;
            k = next;
            next /= 2;
        }
        self.heap[k] = x;
        g.nodes[x].n_idx = k;
        Ok(())
    }

    /// `PQ_insert`: false when the heap is full.
    fn insert(&mut self, g: &mut Sgraph, np: usize) -> GvResult<bool> {
        if self.heap.len() > self.size {
            return Ok(false);
        }
        self.heap.push(np);
        self.upheap(g, self.heap.len() - 1)?;
        Ok(true)
    }

    /// `PQdownheap`
    fn downheap(&mut self, g: &mut Sgraph, mut k: usize) {
        let cnt = self.heap.len() - 1;
        let x = self.heap[k];
        let v = g.nodes[x].n_val;
        while k <= cnt / 2 {
            let mut j = k + k;
            if j < cnt && self.val(g, j) < self.val(g, j + 1) {
                j += 1;
            }
            if v >= self.val(g, j) {
                break;
            }
            self.heap[k] = self.heap[j];
            g.nodes[self.heap[k]].n_idx = k;
            k = j;
        }
        self.heap[k] = x;
        g.nodes[x].n_idx = k;
    }

    /// `PQremove`
    fn remove(&mut self, g: &mut Sgraph) -> GvResult<Option<usize>> {
        if self.heap.len() < 2 {
            return Ok(None);
        }
        let n = self.heap.swap_remove(1);
        if self.heap.len() > 1 {
            self.downheap(g, 1);
        }
        Ok(Some(n))
    }
}
