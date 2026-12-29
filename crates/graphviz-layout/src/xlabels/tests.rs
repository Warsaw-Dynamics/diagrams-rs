/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Tests of the label placement; the expected numbers come from the original C code.

use super::*;

fn object(pos: (f64, f64), sz: (f64, f64), label: (f64, f64)) -> Object {
    let lbl = Xlabel {
        sz: Pointf::new(label.0, label.1),
        ..Xlabel::default()
    };
    Object {
        pos: Pointf::new(pos.0, pos.1),
        sz: Pointf::new(sz.0, sz.1),
        lbl: Some(lbl),
    }
}

#[test]
fn should_place_labels_where_the_original_does() {
    // given
    let mut objs = [
        object((0.0, 0.0), (54.0, 36.0), (20.0, 10.0)),
        object((60.0, 0.0), (54.0, 36.0), (20.0, 10.0)),
        object((57.0, 40.0), (0.0, 0.0), (30.0, 12.0)),
    ];
    let bb = Boxf {
        ll: Pointf::new(0.0, 0.0),
        ur: Pointf::new(114.0, 60.0),
    };
    // when
    let result = place_labels(&mut objs, &LabelParams { bb, force: true }, &|| Ok(()));
    // then
    assert_eq!(result.ok(), Some(true));
    let places: Vec<_> = objs
        .iter()
        .filter_map(|o| o.lbl)
        .filter(|l| l.set)
        .map(|l| (l.pos.x, l.pos.y))
        .collect();
    assert_eq!(places, [(-20.0, 36.0), (40.0, -10.0), (27.0, 40.0)]);
}
