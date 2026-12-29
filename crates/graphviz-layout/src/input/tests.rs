/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
use super::*;
use crate::output::Outline;
use crate::shapes::draw::DrawOp;
use crate::testing::{Sketch, centers};

#[test]
fn should_name_the_engine_it_does_not_have() {
    // given
    let sketch = Sketch::new(&[("layout", "neato")]).with_edge("a", "b", &[]);
    // when
    let result = sketch.graph.lay_out();
    // then
    let error = result.unwrap_err();
    assert_eq!(error, GvError::Engine("neato".to_owned()));
    assert!(error.to_string().contains("neato"), "{error}");
}

#[test]
fn should_stop_when_asked_to() {
    // given
    let mut sketch = Sketch::new(&[]).with_edge("a", "b", &[]);
    sketch.graph.set_cancel(|| true);
    // when
    let result = sketch.graph.lay_out();
    // then
    assert_eq!(result.unwrap_err(), GvError::Cancelled);
}

#[test]
fn should_refuse_a_node_of_another_graph() {
    // given
    let mut other = Sketch::new(&[]).with_nodes(&["a", "b"]).graph;
    let stranger = other.add_node(other.root(), "c").unwrap();
    let mut graph = Sketch::new(&[]).with_nodes(&["a"]).graph;
    // when
    let result = graph.set(stranger, "label", "x");
    // then
    assert!(matches!(result, Err(GvError::Unknown(_))));
}

#[test]
fn should_lay_out_an_empty_graph() {
    // given
    let graph = Graph::new("g", GraphKind::Undirected).unwrap();
    // when
    let layout = graph.lay_out().unwrap();
    // then
    assert!(layout.nodes.is_empty() && layout.edges.is_empty() && layout.clusters.is_empty());
}

#[test]
fn should_give_the_corners_of_a_box_and_the_cells_of_a_table() {
    // given
    let mut graph = Sketch::new(&[]).with_nodes(&["plain", "table"]).graph;
    let table = graph.add_node(graph.root(), "table").unwrap();
    let html = "<table><tr><td port=\"p\">x</td><td>y</td></tr></table>";
    graph.set(table, "label", Value::Html(html)).unwrap();
    // when
    let layout = graph.lay_out().unwrap();
    // then
    let Outline::Polygon(corners) = &layout.nodes[0].peripheries[0] else {
        panic!("a box is a polygon")
    };
    let c = layout.nodes[0].center;
    let at = |x: f64, y: f64| crate::Pointf::new(c.x + x, c.y + y);
    assert_eq!(
        corners,
        &[
            at(27.0, 18.0),
            at(-27.0, 18.0),
            at(-27.0, -18.0),
            at(27.0, -18.0)
        ]
    );
    let cells = &layout.nodes[1].label.as_ref().unwrap().cells;
    let places: Vec<_> = cells
        .iter()
        .map(|cell| (cell.place, cell.port.as_deref()))
        .collect();
    assert_eq!(
        places,
        [
            (None, None),
            (Some((0, 0)), Some("p")),
            (Some((0, 1)), None)
        ]
    );
}

#[test]
fn should_read_characters_as_bytes_with_latin1() {
    // given
    let sketch = Sketch::new(&[("charset", "latin1"), ("label", "\u{e9}")]).with_nodes(&["a"]);
    // when
    let layout = sketch.lay_out();
    // then
    assert_eq!(layout.label.unwrap().text, "\u{e9}");
    assert_eq!(
        centers(&Sketch::new(&[]).with_nodes(&["a"]).lay_out()),
        [(27.0, 18.0)]
    );
}

#[test]
fn should_move_the_arrow_back_by_the_width_of_the_line() {
    // given
    let styles: [&[(&str, &str)]; 4] = [
        &[],
        &[("style", "bold")],
        &[("style", "setlinewidth(2)")],
        &[("style", "bold"), ("penwidth", "1")],
    ];
    // when
    let tips = styles.map(|attrs| {
        let layout = Sketch::new(&[]).with_edge("a", "b", attrs).lay_out();
        let arrow = layout.edges[0].pieces[0].end_arrow.clone().unwrap();
        let Some(DrawOp::Polygon(corners, _)) = arrow
            .drawing
            .ops
            .into_iter()
            .find(|op| matches!(op, DrawOp::Polygon(..)))
        else {
            panic!("an arrow is a polygon")
        };
        corners[1].y.min(corners[2].y)
    });
    // then
    let printed = tips.map(|tip| format!("{tip:.2}"));
    assert_eq!(printed, ["37.62", "39.13", "39.13", "37.62"]);
}

#[test]
fn should_join_a_decorated_label_to_its_edge() {
    // given
    let sketch = Sketch::new(&[]).with_edge("a", "b", &[("label", "x"), ("decorate", "true")]);
    // when
    let layout = sketch.lay_out();
    // then
    let label = layout.edges[0].label.as_ref().unwrap();
    let Some(DrawOp::Polyline(line)) = label.drawing.ops.last() else {
        panic!("the line comes last")
    };
    let printed: Vec<_> = line
        .iter()
        .map(|p| format!("{:.2},{:.2}", p.x, p.y))
        .collect();
    assert_eq!(printed, ["34.00,54.00", "27.00,54.00", "27.00,62.48"]);
}

#[test]
fn should_pass_over_the_edge_that_a_strict_graph_refuses() {
    // given
    let mut graph = Graph::new_strict("g", GraphKind::Directed).unwrap();
    let root = graph.root();
    let [a, b] = ["a", "b"].map(|name| graph.add_node(root, name).unwrap());
    let first = graph.add_edge(root, a, b, Some("one")).unwrap();
    // when
    let other_key = graph.try_add_edge(root, a, b, Some("two")).unwrap();
    let no_key = graph.try_add_edge(root, a, b, None).unwrap();
    // then
    assert_eq!((other_key, no_key), (None, Some(first)));
    assert!(matches!(
        graph.add_edge(root, a, b, Some("two")),
        Err(GvError::Unknown(_))
    ));
}
