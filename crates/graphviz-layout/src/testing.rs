/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Graphs for the tests of the finished layout. Their expected values are those of the original `dot` for the same DOT text.

use crate::{EdgeId, Graph, GraphKind, Layout, Pointf};

/// A digraph of boxes without labels.
pub(crate) struct Sketch {
    pub(crate) graph: Graph,
}

impl Sketch {
    pub(crate) fn new(attrs: &[(&str, &str)]) -> Self {
        let mut graph = Graph::new("g", GraphKind::Directed).unwrap();
        let root = graph.root();
        for &(name, value) in attrs {
            graph.set(root, name, value).unwrap();
        }
        graph.set_node_default(root, "shape", "box").unwrap();
        graph.set_node_default(root, "label", "").unwrap();
        Self { graph }
    }

    pub(crate) fn with_nodes(mut self, names: &[&str]) -> Self {
        let root = self.graph.root();
        for name in names {
            self.graph.add_node(root, name).unwrap();
        }
        self
    }

    pub(crate) fn with_subgraph(
        mut self,
        name: &str,
        attrs: &[(&str, &str)],
        nodes: &[&str],
    ) -> Self {
        let subgraph = self
            .graph
            .add_subgraph(self.graph.root(), Some(name))
            .unwrap();
        for &(name, value) in attrs {
            self.graph.set(subgraph, name, value).unwrap();
        }
        for name in nodes {
            self.graph.add_node(subgraph, name).unwrap();
        }
        self
    }

    pub(crate) fn edge(&mut self, tail: &str, head: &str) -> EdgeId {
        let root = self.graph.root();
        let [tail, head] = [tail, head].map(|name| self.graph.add_node(root, name).unwrap());
        self.graph.add_edge(root, tail, head, None).unwrap()
    }

    pub(crate) fn with_edge(mut self, tail: &str, head: &str, attrs: &[(&str, &str)]) -> Self {
        let edge = self.edge(tail, head);
        for &(name, value) in attrs {
            self.graph.set(edge, name, value).unwrap();
        }
        self
    }

    pub(crate) fn lay_out(self) -> Layout {
        self.graph.lay_out().unwrap()
    }
}

pub(crate) fn centers(layout: &Layout) -> Vec<(f64, f64)> {
    layout
        .nodes
        .iter()
        .map(|node| (node.center.x, node.center.y))
        .collect()
}

pub(crate) fn size(layout: &Layout) -> (f64, f64) {
    assert_eq!(layout.bounds.ll, Pointf::new(0.0, 0.0));
    (layout.bounds.ur.x, layout.bounds.ur.y)
}
