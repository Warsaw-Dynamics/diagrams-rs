/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! The expected numbers come from Graphviz 16.1.0.

use super::*;
use crate::graph::{Agdesc, AttrKind};
use crate::model::AgStr;
use crate::shapes::draw::DrawOp;

type Case = (&'static [(&'static str, &'static str)], (u32, u32));

fn make_edge(attrs: &[(&str, &str)]) -> (Gv, EdgeId) {
    let mut gv = Gv::new();
    let g = gv.agopen("g", Agdesc::DIRECTED).unwrap();
    let [a, b] = ["a", "b"].map(|name| gv.agnode(g, Some(name)).unwrap());
    let e = gv.agedge(g, a, b, None).unwrap().unwrap();
    for &(name, value) in attrs {
        gv.agattr(g, AttrKind::Edge, name, &AgStr::text(""));
        gv.agset(e, name, &AgStr::text(value));
    }
    (gv, e)
}

fn draw(p: Pointf, u: Pointf, arrowsize: f64, flag: u32) -> Vec<DrawOp> {
    let mut job = Drawing::default();
    arrow_gen(&mut job, p, u, arrowsize, 1.0, flag);
    job.ops
}

#[test]
fn should_read_the_names_of_arrows() {
    // given
    let cases: [Case; 5] = [
        (&[], (0, 1)),
        (&[("dir", "both"), ("arrowtail", "odot")], (22, 1)),
        (&[("dir", "back"), ("arrowhead", "dot")], (1, 0)),
        (&[("dir", "none")], (0, 0)),
        (&[("arrowhead", "nosuch")], (0, 0)),
    ];
    for (attrs, expected) in cases {
        // when
        let (gv, e) = make_edge(attrs);
        // then
        assert_eq!(arrow_flags(&gv, e), expected, "{attrs:?}");
    }
}

#[test]
fn should_draw_an_arrowhead() {
    // given
    let p = Pointf {
        x: 19.36317449392365,
        y: 57.238128383829455,
    };
    let u = Pointf {
        x: 15.094205347537184,
        y: 78.05121267680865,
    };
    // when
    let ops = draw(p, u, 2.0, 1);
    // then
    let Some(DrawOp::Polygon(points, _)) = ops.last() else {
        panic!("{ops:?}")
    };
    let expected = [
        (21.89768809827857, 79.71944603469879),
        (19.059057276386014, 58.720804695277025),
        (8.183199466689343, 76.90641658896735),
    ];
    for (point, (x, y)) in points.iter().zip(expected) {
        assert!(
            (point.x - x).abs() < 1e-9 && (point.y - y).abs() < 1e-9,
            "{points:?}"
        );
    }
}

#[test]
fn should_shorten_a_curve_by_the_arrow() {
    // given
    let (gv, e) = make_edge(&[]);
    let mut curve = [0.0, 30.0, 60.0, 90.0].map(|x| Pointf { x, y: 0.0 });
    let mut bezier = Bezier::default();
    // when
    arrow_end_clip(&gv, e, &mut curve, 0, 0, &mut bezier, 1);
    // then
    assert_eq!((bezier.eflag, bezier.ep), (1, Pointf { x: 90.0, y: 0.0 }));
    let length = arrow_length(&gv, e, 1);
    assert!((90.0 - curve[3].x - length).abs() < 0.5, "{curve:?}");
}

#[test]
fn should_survive_curves_that_are_not_numbers() {
    // given
    let (gv, e) = make_edge(&[("arrowsize", "1e308"), ("penwidth", "inf")]);
    for x in [f64::NAN, f64::INFINITY, 1e308] {
        let mut curve = [Pointf { x, y: -x }; 4];
        let mut bezier = Bezier::default();
        // when
        arrow_end_clip(&gv, e, &mut curve, 0, 0, &mut bezier, 1);
        let ops = draw(curve[0], curve[3], x, 1);
        // then
        assert_eq!(bezier.eflag, 1);
        assert!(ops.len() < 100);
    }
}
