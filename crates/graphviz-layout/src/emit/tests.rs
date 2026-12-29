/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! The expected values are those of the original `dot -Tsvg` for the same DOT text.

use crate::testing::Sketch;
use crate::{Figure, GvError, Picture, PlacedLine, Placement, Pointf, Subject};

fn curves(picture: &Picture) -> Vec<(String, Vec<Pointf>)> {
    let figures = picture.painted.iter().flat_map(|painted| &painted.figures);
    let curves = figures.filter_map(|figure| match figure {
        Figure::Curves(points, paint) => Some((paint.line.color.clone(), points.clone())),
        _ => None,
    });
    curves.collect()
}

fn round(point: Pointf) -> (f64, f64) {
    let round = |place: f64| (place * 100.0).round() / 100.0;
    (round(point.x), round(point.y))
}

#[test]
fn should_draw_a_line_for_each_colour_on_a_page_of_the_given_size() {
    // given
    let sketch = Sketch::new(&[("size", "1,1"), ("dpi", "144")]);
    // when
    let picture = sketch
        .with_edge("a", "b", &[("color", "red:blue")])
        .graph
        .draw()
        .unwrap();
    // then
    assert_eq!((picture.page.width, picture.page.height), (77, 144));
    assert_eq!(
        round(picture.page.place(Pointf::new(-4.0, 112.0))),
        (0.0, 0.0)
    );
    let starts: Vec<_> = curves(&picture)
        .into_iter()
        .map(|(color, points)| (color, round(points[0])))
        .collect();
    assert_eq!(
        starts,
        [
            ("red".to_owned(), (26.0, 71.7)),
            ("blue".to_owned(), (28.0, 71.7))
        ]
    );
}

#[test]
fn should_draw_each_layer_with_its_background() {
    // given
    let sketch = Sketch::new(&[("layers", "x:y"), ("bgcolor", "white")]);
    // when
    let picture = sketch
        .with_edge("a", "b", &[("layer", "y")])
        .graph
        .draw()
        .unwrap();
    // then
    let kinds: Vec<char> = picture
        .painted
        .iter()
        .map(|painted| match painted.subject {
            Subject::Graph => 'g',
            Subject::Cluster(_) => 'c',
            Subject::Node(_) => 'n',
            Subject::Edge(_) => 'e',
        })
        .collect();
    assert_eq!(kinds, ['g', 'g', 'n', 'n', 'e']);
}

#[test]
fn should_draw_nodes_where_another_layout_puts_them() {
    // given
    let sketch = Sketch::new(&[("layout", "neato")]).with_edge("a", "b", &[]);
    // when
    let picture = sketch.graph.draw_placed(|sketch| {
        assert_eq!(
            (
                sketch.nodes.len(),
                sketch.edges[0].tail,
                sketch.edges[0].head
            ),
            (2, 0, 1)
        );
        Ok::<_, GvError>(Placement {
            centers: vec![Pointf::new(0.0, 0.0), Pointf::new(200.0, 0.0)],
            clusters: Vec::new(),
            edges: vec![PlacedLine::default()],
        })
    });
    // then
    let picture = picture.unwrap();
    assert_eq!((picture.page.width, picture.page.height), (262, 44));
    let (_, line) = &curves(&picture)[0];
    // the drawing now starts at 0; the arrow takes the last 10 points up to the node
    assert!(
        (line[0].x - 54.0).abs() < 1.0 && (line[3].x - 189.0).abs() < 1.0,
        "{line:?}"
    );
}

#[test]
fn should_refuse_places_that_do_not_match() {
    // given
    let sketch = Sketch::new(&[]).with_nodes(&["a"]);
    // when
    let picture = sketch
        .graph
        .draw_placed(|_| Ok::<_, GvError>(Placement::default()));
    // then
    assert!(matches!(picture, Err(GvError::Failed(_))));
}

#[test]
fn should_bound_what_escapes_repeat() {
    // given
    let mut sketch = Sketch::new(&[]);
    let name = "x".repeat(100_000);
    let root = sketch.graph.root();
    let node = sketch.graph.add_node(root, &name).unwrap();
    sketch
        .graph
        .set(node, "label", "\\N".repeat(50_000).as_str())
        .unwrap();
    // when
    let picture = sketch.graph.draw();
    // then
    assert!(matches!(picture, Err(GvError::Limit(_))));
}
