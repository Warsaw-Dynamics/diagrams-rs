/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, dotgen/decomp.c: decompose finds the connected components of a graph.
//!
//! It searches the temporary edges and ignores non-root nodes. The roots of the search are the real nodes of the graph, but
//! any virtual nodes discovered are also included in the component.

use crate::graph::Gv;
use crate::model::{GraphId, NodeId};

fn add_to_component(gv: &mut Gv, g: GraphId, last_node: Option<NodeId>, n: NodeId) {
    gv[n].mark = gv.cmark;
    gv[n].prev = last_node;
    match last_node {
        Some(last) => gv[last].next = Some(n),
        None => gv[g].nlist = Some(n),
    }
    gv[n].next = None;
}

/// The nodes on the other end of the edges of `n`, in the order in which the original pushes them.
fn neighbours(gv: &Gv, n: NodeId) -> Vec<NodeId> {
    let info = &gv[n];
    let lists = [&info.flat_in, &info.flat_out, &info.in_, &info.out];
    let edges = lists.into_iter().flat_map(|list| list.iter().rev());
    edges
        .map(|&e| {
            if gv.aghead(e) == n {
                gv.agtail(e)
            } else {
                gv.aghead(e)
            }
        })
        .collect()
}

/// iterative dfs for components. We process the edges in reverse order of the recursive version to maintain the processing
/// order of the nodes. Since we are using a stack, we need to indicate nodes on the stack. Nodes unprocessed in this call to
/// decompose will have mark < Cmark; processed nodes will have mark=Cmark; so we use mark = Cmark+1 to indicate nodes on the
/// stack.
fn search_component(gv: &mut Gv, g: GraphId, n: NodeId) {
    let cmark = gv.cmark;
    let mut last_node = None;
    gv[n].mark = cmark + 1;
    let mut stk = vec![n];
    while let Some(n) = stk.pop() {
        if gv[n].mark == cmark {
            continue;
        }
        add_to_component(gv, g, last_node, n);
        last_node = Some(n);
        for other in neighbours(gv, n) {
            if gv[other].mark != cmark && other == gv.uf_find(other) {
                gv[other].mark = cmark + 1;
                stk.push(other);
            }
        }
    }
}

pub fn decompose(gv: &mut Gv, g: GraphId, pass: i32) {
    gv.cmark += 1;
    gv[g].comp.clear();
    for n in gv.agnodes(g) {
        let clust = gv[n].clust.filter(|_| pass > 0);
        let v = match clust {
            Some(subg) => gv[subg]
                .rankleader
                .get(gv[n].rank as usize)
                .copied()
                .flatten()
                .unwrap_or(n),
            None if n != gv.uf_find(n) => continue,
            None => n,
        };
        if gv[v].mark != gv.cmark {
            gv[g].nlist = None;
            search_component(gv, g, v);
            let first = gv[g].nlist;
            gv[g].comp.push(first);
        }
    }
}
