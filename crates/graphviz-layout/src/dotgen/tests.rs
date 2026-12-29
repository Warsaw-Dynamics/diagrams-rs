/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Small graphs through all phases. The expected values are those of the original ´dot´ for the same DOT text.

use super::init::graph_init;
use super::{MAX_DEPTH, dot_layout};
use crate::graph::{Agdesc, AttrKind, Gv, GvError, GvResult};
use crate::model::{AgStr, GraphId, Pointf};
use crate::output::{Arrow, PlacedEdge};
use crate::testing::Sketch;

/// Lays out a graph of boxes of 0.75 by 0.5 inches without labels.
struct Case {
    gv: Gv,
    g: GraphId,
}

impl Case {
    /// `nodes` gives the order in which DOT text would create them.
    fn new(nodes: &str, edges: &[(&str, &str)]) -> Self {
        let mut gv = Gv::new();
        let g = gv.agopen("g", Agdesc::DIRECTED).unwrap();
        for (name, value) in [("width", "0.75"), ("height", "0.5"), ("label", "")] {
            gv.agattr(g, AttrKind::Node, name, &AgStr::text(value));
        }
        for name in nodes.split(' ') {
            gv.agnode(g, Some(name)).unwrap();
        }
        for (tail, head) in edges {
            let [tail, head] = [tail, head].map(|name| gv.agfindnode(g, name).unwrap());
            gv.agedge(g, tail, head, None).unwrap();
        }
        Self { gv, g }
    }

    fn with(mut self, name: &str, value: &str) -> Self {
        self.gv
            .agattr(self.g, AttrKind::Graph, name, &AgStr::text(value));
        self
    }

    fn with_subgraph(mut self, name: &str, rank: &str, nodes: &[&str]) -> Self {
        let gv = &mut self.gv;
        gv.agattr(self.g, AttrKind::Graph, "rank", &AgStr::text(""));
        let sub = gv.agsubg(self.g, Some(name)).unwrap();
        gv.agset(sub, "rank", &AgStr::text(rank));
        for name in nodes {
            let n = gv.agfindnode(self.g, name).unwrap();
            gv.agsubnode(sub, n);
        }
        self
    }

    fn lay_out(&mut self) -> GvResult<()> {
        graph_init(&mut self.gv, self.g)?;
        dot_layout(&mut self.gv, self.g, &mut |_, _, _| {})
    }

    fn positions(&self) -> Vec<[f64; 2]> {
        let nodes = self.gv.agnodes(self.g);
        nodes
            .iter()
            .map(|&n| self.gv[n].coord)
            .map(|p| [p.x, p.y])
            .collect()
    }

    fn bounds(&self, g: GraphId) -> [f64; 4] {
        let bb = self.gv[g].bb;
        [bb.ll.x, bb.ll.y, bb.ur.x, bb.ur.y]
    }
}

#[test]
fn should_keep_a_cluster_together_and_apart_from_a_passing_edge() {
    // given
    let edges = [
        ("a", "b"),
        ("a", "c"),
        ("b", "d"),
        ("c", "d"),
        ("a", "d"),
        ("d", "e"),
    ];
    let mut case = Case::new("b c a d e", &edges).with_subgraph("cluster_x", "", &["b", "c"]);
    // when
    case.lay_out().unwrap();
    // then
    assert_eq!(
        case.positions(),
        [
            [43.0, 162.0],
            [115.0, 162.0],
            [115.0, 234.0],
            [115.0, 90.0],
            [115.0, 18.0]
        ]
    );
    assert_eq!(case.bounds(case.g), [0.0, 0.0, 160.05812915811993, 252.0]);
    assert_eq!(
        case.bounds(case.gv[case.g].clust[0]),
        [8.0, 136.0, 150.0, 188.0]
    );
}

#[test]
fn should_place_flat_edges_and_loops_in_a_rotated_graph() {
    // given
    let edges = [
        ("a", "b"),
        ("b", "c"),
        ("a", "c"),
        ("b", "d"),
        ("c", "a"),
        ("d", "d"),
    ];
    let mut case = Case::new("a b c d", &edges)
        .with("rankdir", "LR")
        .with_subgraph("s", "same", &["b", "d"]);
    // when
    case.lay_out().unwrap();
    // then
    assert_eq!(
        case.positions(),
        [[27.0, 18.0], [117.0, 145.0], [207.0, 18.0], [117.0, 73.0]]
    );
    assert_eq!(case.bounds(case.g), [0.0, 0.0, 234.0, 163.0]);
}

#[test]
fn should_merge_edges_when_concentrating() {
    // given
    let edges = [
        ("a", "c"),
        ("b", "c"),
        ("a", "d"),
        ("b", "d"),
        ("c", "e"),
        ("d", "e"),
        ("a", "e"),
    ];
    let mut case = Case::new("a c b d e", &edges).with("concentrate", "true");
    // when
    case.lay_out().unwrap();
    // then
    let (left, right) = (39.52709487088148, 111.52709487088147);
    assert_eq!(
        case.positions(),
        [
            [left, 162.0],
            [right, 90.0],
            [right, 162.0],
            [left, 90.0],
            [left, 18.0]
        ]
    );
}

#[test]
fn should_carry_a_reversed_tail_to_the_next_edge_with_newrank() {
    // given
    let edges = [("n0", "n5"), ("n0", "n3")];
    let mut case = Case::new("n3 n0 n5 n2", &edges)
        .with("newrank", "true")
        .with_subgraph("s", "min", &["n3", "n2"]);
    // when
    case.lay_out().unwrap();
    // then
    assert_eq!(
        case.positions(),
        [[27.0, 90.0], [27.0, 18.0], [99.0, 18.0], [99.0, 90.0]]
    );
}

#[test]
fn should_continue_when_rank_sets_contradict_each_other() {
    // given
    let mut case = Case::new("n70 n0", &[])
        .with_subgraph("s", "max", &["n0"])
        .with_subgraph("t", "source", &["n0"]);
    // when
    case.lay_out().unwrap();
    // then
    assert_eq!(case.positions(), [[27.0, 18.0], [99.0, 18.0]]);
}

#[test]
fn should_refuse_subgraphs_nested_too_deep() {
    // given
    let nest = |depth: usize| {
        let mut case = Case::new("a b", &[("a", "b")]);
        let a = case.gv.agfindnode(case.g, "a").unwrap();
        let mut parent = case.g;
        for i in 0..depth {
            parent = case
                .gv
                .agsubg(parent, Some(&format!("cluster_{i}")))
                .unwrap();
            case.gv.agsubnode(parent, a);
        }
        case
    };
    // when
    let deepest = nest(MAX_DEPTH).lay_out();
    let too_deep = nest(MAX_DEPTH + 1).lay_out();
    // then
    assert_eq!(deepest, Ok(()));
    assert!(matches!(too_deep, Err(GvError::Limit(_))));
}

#[test]
fn should_lay_out_a_long_chain_without_deep_recursion() {
    // given
    let names: Vec<String> = (0..3000).map(|i| format!("n{i}")).collect();
    let edges: Vec<(&str, &str)> = names
        .windows(2)
        .map(|pair| (&*pair[0], &*pair[1]))
        .collect();
    let mut case = Case::new(&names.join(" "), &edges);
    // when
    case.lay_out().unwrap();
    // then
    assert_eq!(case.positions()[0], [27.0, 18.0 + 2999.0 * 72.0]);
}

#[test]
fn should_refuse_a_minlen_that_needs_too_many_ranks() {
    // given
    let mut case = Case::new("a b", &[("a", "b")]);
    case.gv
        .agattr(case.g, AttrKind::Edge, "minlen", &AgStr::text("2000000000"));
    // when
    let result = case.lay_out();
    // then
    assert!(matches!(result, Err(GvError::Limit(_))));
}

/// The start, the end without the arrows, and the tips of the arrows.
fn ends(edge: &PlacedEdge) -> [Option<Pointf>; 4] {
    let piece = &edge.pieces[0];
    let tip = |arrow: &Option<Arrow>| arrow.as_ref().map(|arrow| arrow.tip);
    [
        piece.points.first().copied(),
        piece.points.last().copied(),
        tip(&piece.start_arrow),
        tip(&piece.end_arrow),
    ]
}

#[test]
fn should_end_an_edge_at_the_border_of_a_cluster() {
    // given
    let sketch = Sketch::new(&[("compound", "true")]).with_subgraph("cluster_x", &[], &["b", "c"]);
    // when
    let layout = sketch
        .with_edge("a", "b", &[("lhead", "cluster_x")])
        .lay_out();
    // then
    let at = |y| Some(Pointf::new(43.0, y));
    assert_eq!(
        ends(&layout.edges[0]),
        [at(87.69662499427795), at(63.535711707834), None, at(60.0)]
    );
}

#[test]
fn should_give_the_arrows_of_an_opposite_edge_to_the_one_it_is_merged_with() {
    // given
    let sketch = Sketch::new(&[("concentrate", "true")]);
    // when
    let layout = sketch
        .with_edge("a", "b", &[])
        .with_edge("a", "b", &[])
        .with_edge("b", "a", &[])
        .lay_out();
    // then
    let at = |y| Some(Pointf::new(27.0, y));
    let expected = [
        at(60.240143863793705),
        at(47.43751763517609),
        at(71.69662499427795),
        at(36.10433368267388),
    ];
    assert_eq!(ends(&layout.edges[0]), expected);
    assert!(layout.edges[1..].iter().all(|edge| edge.pieces.is_empty()));
}

#[test]
fn should_lead_parallel_flat_edges_around_a_label() {
    // given
    let sketch = Sketch::new(&[]).with_subgraph("s", &[("rank", "same")], &["a", "b"]);
    // when
    let layout = sketch
        .with_edge("a", "b", &[("label", "x")])
        .with_edge("a", "b", &[])
        .lay_out();
    // then
    let [labelled, plain] = [0, 1].map(|i| ends(&layout.edges[i]));
    assert_eq!(labelled[3], Some(Pointf::new(89.67635588028497, 18.0)));
    assert_eq!(
        plain[3],
        Some(Pointf::new(89.74825210517568, 15.416778830211259))
    );
    assert_eq!(
        layout.edges[0].label.as_ref().unwrap().center,
        Pointf::new(72.0, 29.4)
    );
}

#[test]
fn should_route_orthogonal_edges() {
    // given
    let sketch = Sketch::new(&[("splines", "ortho")]);
    // when
    let layout = sketch
        .with_edge("a", "b", &[])
        .with_edge("a", "c", &[])
        .lay_out();
    // then
    let tips = [0, 1].map(|i| ends(&layout.edges[i])[3]);
    assert_eq!(
        tips,
        [45.0, 81.0].map(|x| Some(Pointf::new(x, 36.413266740128165)))
    );
}
