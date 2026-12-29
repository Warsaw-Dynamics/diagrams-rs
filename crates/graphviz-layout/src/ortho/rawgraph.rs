/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, lib/ortho/rawgraph.c.

/// `rawgraph`: a directed graph of the segments in a channel
#[derive(Default)]
pub(super) struct RawGraph {
    /// `adj_list` of every vertex
    adj: Vec<Vec<usize>>,
}

impl RawGraph {
    /// `make_graph`
    pub fn new(n: usize) -> Self {
        Self {
            adj: vec![Vec::new(); n],
        }
    }

    /// `insert_edge`: inserts edge FROM v1 to v2
    pub fn insert_edge(&mut self, v1: usize, v2: usize) {
        if !self.edge_exists(v1, v2) {
            self.adj[v1].push(v2);
        }
    }

    /// `remove_redge`: removes any edge between v1 to v2 -- irrespective of direction
    pub fn remove_redge(&mut self, v1: usize, v2: usize) {
        self.adj[v1].retain(|&v| v != v2);
        self.adj[v2].retain(|&v| v != v1);
    }

    /// `edge_exists`: tests if there is an edge FROM v1 TO v2
    pub fn edge_exists(&self, v1: usize, v2: usize) -> bool {
        self.adj[v1].contains(&v2)
    }

    /// `top_sort`: the topological order of every vertex. The recursion of `DFS_visit` is a stack here.
    pub fn top_sort(&self) -> Vec<usize> {
        let n = self.adj.len();
        let mut is_scanned = vec![false; n];
        let mut finished = Vec::with_capacity(n);
        for start in 0..n {
            if is_scanned[start] {
                continue;
            }
            is_scanned[start] = true;
            let mut path = vec![(start, 0)];
            while let Some((v, i)) = path.last_mut() {
                let Some(&id) = self.adj[*v].get(*i) else {
                    finished.push(*v);
                    path.pop();
                    continue;
                };
                *i += 1;
                if !is_scanned[id] {
                    is_scanned[id] = true;
                    path.push((id, 0));
                }
            }
        }
        let mut order = vec![0; n];
        for (count, &v) in finished.iter().rev().enumerate() {
            order[v] = count;
        }
        order
    }
}
