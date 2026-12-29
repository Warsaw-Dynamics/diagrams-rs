/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
use crate::testing::{Sketch, centers, size};
use crate::{PlacedLabel, Pointf};

fn center(label: &Option<PlacedLabel>) -> Pointf {
    let label = label.as_ref().unwrap();
    assert!(label.is_placed);
    label.center
}

#[test]
fn should_turn_a_drawing_to_the_right_and_put_its_label_on_top() {
    // given
    let sketch = Sketch::new(&[("rankdir", "LR"), ("label", "Title"), ("labelloc", "t")]);
    // when
    let layout = sketch
        .with_edge("a", "b", &[("label", "go"), ("taillabel", "t")])
        .lay_out();
    // then
    assert_eq!(centers(&layout), [(27.0, 18.0), (131.0, 18.0)]);
    assert_eq!(size(&layout), (158.0, 60.8));
    assert_eq!(center(&layout.label), Pointf::new(79.0, 48.4));
    assert_eq!(center(&layout.edges[0].label), Pointf::new(79.0, 26.4));
    assert_eq!(
        center(&layout.edges[0].tail_label),
        Pointf::new(56.212358713150024, 9.6)
    );
}

#[test]
fn should_place_an_external_label_beside_its_node() {
    // given
    let mut sketch = Sketch::new(&[]);
    let edge = sketch.edge("a", "b");
    let a = sketch.graph.add_node(sketch.graph.root(), "a").unwrap();
    sketch.graph.set(a, "xlabel", "note").unwrap();
    sketch.graph.set(edge, "dir", "none").unwrap();
    // when
    let layout = sketch.lay_out();
    // then
    assert_eq!(
        centers(&layout),
        [(51.103515625, 90.0), (51.103515625, 18.0)]
    );
    assert_eq!(size(&layout), (78.103515625, 124.80000000000001));
    assert_eq!(
        center(&layout.nodes[0].xlabel),
        Pointf::new(12.0517578125, 116.4)
    );
}
