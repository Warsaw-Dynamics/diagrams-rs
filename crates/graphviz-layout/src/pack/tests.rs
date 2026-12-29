/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
use crate::Pointf;
use crate::testing::{Sketch, centers, size};

#[test]
fn should_pack_components_closely() {
    // given
    let sketch = Sketch::new(&[("pack", "true")])
        .with_edge("a", "b", &[])
        .with_edge("c", "d", &[])
        .with_nodes(&["e"]);
    // when
    let layout = sketch.lay_out();
    // then
    assert_eq!(
        centers(&layout),
        [
            (27.0, 90.0),
            (27.0, 18.0),
            (117.0, 99.0),
            (117.0, 27.0),
            (27.0, 162.0)
        ]
    );
    assert_eq!(size(&layout), (144.0, 180.0));
}

#[test]
fn should_pack_components_into_an_array() {
    // given
    let sketch = Sketch::new(&[("packmode", "array_c2")])
        .with_edge("a", "b", &[])
        .with_edge("c", "d", &[])
        .with_nodes(&["e"]);
    // when
    let layout = sketch.lay_out();
    // then
    let top = 206.00000000000003;
    assert_eq!(
        centers(&layout),
        [
            (27.0, top),
            (27.0, 134.0),
            (27.0, 90.0),
            (27.0, 18.0),
            (89.0, 170.0)
        ]
    );
    assert_eq!(size(&layout), (116.0, 224.00000000000003));
}

#[test]
fn should_leave_nodes_with_a_percent_sign_out_of_the_clusters_of_components() {
    // given
    let sketch = Sketch::new(&[("packmode", "array_c2")])
        .with_subgraph("cluster_a", &[], &["%x", "b"])
        .with_edge("%x", "b", &[])
        .with_nodes(&["c"]);
    // when
    let layout = sketch.lay_out();
    // then
    assert_eq!(
        centers(&layout),
        [(35.0, 142.0), (35.0, 70.0), (35.0, 18.0)]
    );
    let bounds = layout.clusters[0].bounds;
    assert_eq!(
        (bounds.ll, bounds.ur),
        (Pointf::new(0.0, 44.0), Pointf::new(70.0, 96.0))
    );
}
