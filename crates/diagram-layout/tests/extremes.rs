//! Graphs at the edges of what is accepted: a drawing or an error, never a panic.

mod support;

use diagram_layout::{Cluster, Edge, Graph, LayoutError, Node, RankGroup, RankKind, Size, layout};
use support::invariants::sample;

const COUNT: usize = 300;

fn name(index: usize) -> String {
    format!("n{index}")
}

fn make_nodes(size: Size) -> Vec<Node> {
    (0..COUNT)
        .map(|index| Node::new(name(index), size))
        .collect()
}

fn connect(index: usize, (tail, head): (usize, usize)) -> Edge {
    Edge::new(format!("e{index}"), name(tail), name(head))
}

fn is_finite(graph: &Graph) -> bool {
    let drawing = layout(graph, &|| false).unwrap();
    let mut points = drawing
        .edges
        .iter()
        .flat_map(|edge| sample(&edge.route.path));
    points.all(|at| at.x.is_finite() && at.y.is_finite()) && drawing.bounds.width.is_finite()
}

#[test]
fn should_draw_a_star_a_chain_and_a_bundle() {
    // given
    let star = |index| connect(index, (0, index % COUNT));
    let chain = |index| connect(index, (index % COUNT, (index + 1) % COUNT));
    let bundle = |index| connect(index, (index % 2, 1 - index % 2));
    let shapes: [&dyn Fn(usize) -> Edge; 3] = [&star, &chain, &bundle];
    // when
    let graphs = shapes.map(|shape| Graph {
        nodes: make_nodes(Size::new(40.0, 20.0)),
        edges: (0..COUNT).map(shape).collect(),
        ..Graph::default()
    });
    // then
    assert!(graphs.iter().all(is_finite));
}

#[test]
fn should_draw_many_edges_within_one_rank() {
    // given
    let graph = Graph {
        nodes: make_nodes(Size::new(40.0, 20.0)),
        edges: (0..COUNT)
            .map(|index| connect(index, (index, index * 7 % COUNT)))
            .collect(),
        rank_groups: vec![RankGroup {
            kind: RankKind::Same,
            nodes: (0..COUNT).map(name).collect(),
        }],
        ..Graph::default()
    };
    // when
    let is_drawn = is_finite(&graph);
    // then
    assert!(is_drawn);
}

#[test]
fn should_draw_or_refuse_huge_nodes() {
    for side in [1e5, 1e6, 1e9, 1e15, 1e300, f64::MAX] {
        // given
        let graph = Graph {
            nodes: make_nodes(Size::new(side, side)),
            edges: (0..COUNT)
                .map(|index| connect(index, (index / 3, index)))
                .collect(),
            ..Graph::default()
        };
        // when
        let result = layout(&graph, &|| false);
        // then
        assert!(result.is_err() || is_finite(&graph), "nodes of {side}");
    }
}

#[test]
fn should_refuse_clusters_nested_too_deep() {
    // given
    let nest = |index: usize| Cluster {
        parent: index.checked_sub(1).map(|outer| format!("c{outer}")),
        ..Cluster::new(format!("c{index}"))
    };
    let graph = |depth: usize| Graph {
        clusters: (0..depth).map(nest).collect(),
        ..Graph::default()
    };
    // when
    let (deepest, too_deep) = (
        layout(&graph(100), &|| false),
        layout(&graph(101), &|| false),
    );
    // then
    assert!(deepest.is_ok());
    assert!(matches!(
        too_deep,
        Err(LayoutError::TooLarge {
            count: 101,
            limit: 100,
            ..
        })
    ));
}
