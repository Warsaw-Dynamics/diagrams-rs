/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Small inputs of our own. The expected numbers are those of the original functions for the same input.

use super::*;
use crate::graph::{Agdesc, AttrKind};
use crate::model::{AgStr, VIRTUAL};
use crate::shapes::{common_init_edge, common_init_node};

const INFO: SplineInfo = SplineInfo {
    swap_ends: |_, _| false,
    spline_merge: |_, _| false,
    ignore_swap: false,
    is_ortho: false,
};

const fn pt(x: f64, y: f64) -> Pointf {
    Pointf::new(x, y)
}

fn bx(llx: f64, lly: f64, urx: f64, ury: f64) -> Boxf {
    Boxf {
        ll: pt(llx, lly),
        ur: pt(urx, ury),
    }
}

struct Case {
    gv: Gv,
    g: GraphId,
    a: NodeId,
    b: NodeId,
}

impl Case {
    /// A box above an ellipse, both of 1 by 0.5 inches.
    fn new() -> Self {
        let mut gv = Gv::new();
        let g = gv.agopen("g", Agdesc::DIRECTED).unwrap();
        for (name, value) in [
            ("width", "1"),
            ("height", "0.5"),
            ("label", ""),
            ("shape", "box"),
        ] {
            gv.agattr(g, AttrKind::Node, name, &AgStr::text(value));
        }
        for name in [
            "tailport",
            "headport",
            "label",
            "headlabel",
            "labelangle",
            "labeldistance",
        ] {
            gv.agattr(g, AttrKind::Edge, name, &AgStr::text(""));
        }
        let [a, b] = ["a", "b"].map(|name| gv.agnode(g, Some(name)).unwrap());
        gv.agset(b, "shape", &AgStr::text("ellipse"));
        crate::dotgen::init::graph_init(&mut gv, g).unwrap();
        gv[g].bb = bx(-76.0, 0.0, 86.0, 109.0);
        let mut case = Self { gv, g, a, b };
        case.place(a, pt(-40.0, 91.0), 0);
        case.place(b, pt(-4.0, 18.0), 1);
        case
    }

    fn place(&mut self, n: NodeId, coord: Pointf, rank: i32) {
        common_init_node(&mut self.gv, n).unwrap();
        let info = &mut self.gv[n];
        info.coord = coord;
        info.rank = rank;
        (info.lw, info.rw, info.ht) = (36.0, 36.0, 36.0);
    }

    fn edge(&mut self, tail: NodeId, head: NodeId, attrs: &[(&str, &str)]) -> EdgeId {
        let e = self
            .gv
            .agedge(self.g, tail, head, None)
            .unwrap()
            .unwrap()
            .out_half();
        for (name, value) in attrs {
            self.gv.agset(e, name, &AgStr::text(value));
        }
        common_init_edge(&mut self.gv, e).unwrap();
        e
    }

    /// The one curve of an edge.
    fn curve(&self, e: EdgeId) -> &Bezier {
        let [curve] = &self.gv[e].spl.as_ref().unwrap().list[..] else {
            panic!("not one curve")
        };
        curve
    }
}

fn assert_close(found: &[Pointf], expected: &[Pointf]) {
    assert_eq!(found.len(), expected.len(), "{found:?}");
    for (p, q) in found.iter().zip(expected) {
        assert!(dist2(*p, *q) < 1e-18, "{found:?} is not {expected:?}");
    }
}

#[test]
fn should_route_a_spline_through_boxes() {
    // given
    let mut case = Case::new();
    let e = case.edge(case.a, case.b, &[]);
    let boxes = vec![
        bx(-124.0, 73.0, 5.0, 91.0),
        bx(-124.0, 55.0, 134.0, 73.0),
        bx(-18.0, 54.0, 36.0, 55.0),
        bx(-124.0, 36.0, 134.0, 54.0),
        bx(-124.0, 0.0, 134.0, 36.0),
    ];
    let mut path = Path {
        nbox: boxes.len(),
        boxes,
        data: Some(e),
        ..Path::default()
    };
    path.start = Port {
        p: pt(-3.0, 91.0),
        theta: 0.0,
        constrained: true,
        ..Port::default()
    };
    path.end = Port {
        p: pt(-4.0, 37.23769950866699),
        theta: PI / 2.0,
        constrained: true,
        ..Port::default()
    };
    // when
    let points = routesplines(&mut case.gv, &mut path).unwrap().unwrap();
    // then
    let expected = [
        pt(-3.0, 91.0),
        pt(9.22424225731117, 91.0),
        pt(-3.999999999999999, 48.22424225731117),
        pt(-4.0, 36.0),
    ];
    assert_close(&points, &expected);
    assert_close(
        &[path.boxes[2].ll, path.boxes[2].ur],
        &[pt(-1.204740689416726, 54.0), pt(-1.204740689416726, 55.0)],
    );
}

#[test]
fn should_leave_an_edge_without_boxes_unrouted() {
    // given
    let mut case = Case::new();
    let e = case.edge(case.a, case.b, &[]);
    let mut path = Path {
        data: Some(e),
        ..Path::default()
    };
    // when
    let points = routepolylines(&mut case.gv, &mut path);
    // then
    assert_eq!(points, Ok(None));
}

#[test]
fn should_clip_a_spline_to_its_nodes_and_make_room_for_the_arrow() {
    // given
    let mut case = Case::new();
    let e = case.edge(case.a, case.b, &[]);
    let mut points = [
        pt(-40.0, 90.0),
        pt(-40.0, 90.0),
        pt(-4.0, 19.0),
        pt(-4.0, 19.0),
    ];
    // when
    clip_and_install(&mut case.gv, e, case.b, &mut points, &INFO).unwrap();
    // then
    let curve = case.curve(e);
    assert_eq!((curve.sflag, curve.eflag), (0, 1));
    assert_close(&[curve.ep], &[pt(-12.386456202139016, 35.53995528755195)]);
    let expected = [
        pt(-31.285404205322266, 72.81288051605225),
        pt(-27.15738291759044, 64.67150519858114),
        pt(-22.132133489236594, 54.76059660377217),
        pt(-17.524612103892075, 45.67354053823159),
    ];
    assert_close(&curve.list, &expected);
}

#[test]
fn should_refuse_points_that_are_no_spline() {
    // given
    let mut case = Case::new();
    let e = case.edge(case.a, case.b, &[]);
    // when
    let result = clip_and_install(&mut case.gv, e, case.b, &mut [Pointf::default(); 5], &INFO);
    // then
    assert_eq!(
        result,
        Err(GvError::Failed("a spline has 5 control points".into()))
    );
}

#[test]
fn should_begin_a_path_beside_the_node_for_a_port_at_its_side() {
    // given
    let mut case = Case::new();
    let e = case.edge(case.a, case.b, &[]);
    case.gv[e].tail_port = Port {
        p: pt(36.0, 0.0),
        constrained: true,
        clip: true,
        side: RIGHT,
        ..Port::default()
    };
    let mut path = Path::default();
    let mut end = PathEnd {
        nb: bx(-124.0, 73.0, 5.0, 109.0),
        ..PathEnd::default()
    };
    // when
    beginpath(&mut case.gv, &mut path, e, REGULAREDGE, &mut end, false).unwrap();
    // then
    assert_close(&[path.start.p, end.np], &[pt(-3.0, 91.0), pt(-4.0, 91.0)]);
    let [b] = end.boxes() else {
        panic!("not one box")
    };
    assert_close(&[b.ll, b.ur], &[pt(-4.0, 73.0), pt(5.0, 91.0)]);
    assert_eq!(end.sidemask, i32::from(RIGHT));
    assert!(!case.gv[e].tail_port.clip);
}

#[test]
fn should_end_a_path_above_the_node() {
    // given
    let mut case = Case::new();
    let e = case.edge(case.a, case.b, &[]);
    let mut path = Path::default();
    let mut end = PathEnd {
        nb: bx(-124.0, 0.0, 134.0, 36.0),
        ..PathEnd::default()
    };
    // when
    endpath(&mut case.gv, &mut path, e, REGULAREDGE, &mut end, false).unwrap();
    // then
    assert_close(&[path.end.p, end.np], &[pt(-4.0, 19.0), pt(-4.0, 18.0)]);
    let [b] = end.boxes() else {
        panic!("not one box")
    };
    assert_close(&[b.ll, b.ur], &[pt(-124.0, 18.0), pt(134.0, 36.0)]);
}

#[test]
fn should_draw_a_loop_at_the_right_side() {
    // given
    let mut case = Case::new();
    let e = case.edge(case.b, case.b, &[]);
    case.gv[case.b].coord = pt(-4.0, 18.0);
    // when
    make_self_edge(&mut case.gv, &[e], 18.0, 18.25, &INFO).unwrap();
    // then
    let curve = case.curve(e);
    let expected = [
        pt(29.75, 11.15625),
        pt(29.75, 24.84375),
        pt(41.0, 24.84375),
        pt(50.0, 22.5625),
        pt(50.0, 18.0),
        pt(50.0, 15.1484375),
        pt(46.484375, 13.18798828125),
        pt(41.10107421875, 12.11865234375),
    ];
    assert_close(&curve.list, &expected[1..]);
    assert_close(&[curve.ep], &expected[..1]);
}

#[test]
fn should_place_a_head_label_at_an_angle() {
    // given
    let mut case = Case::new();
    let attrs = [
        ("headlabel", "h"),
        ("labelangle", "30"),
        ("labeldistance", "2"),
    ];
    let e = case.edge(case.a, case.b, &attrs);
    let list = vec![
        pt(36.9281063079834, 72.81288051605225),
        pt(30.373214282095432, 64.19441137090325),
        pt(22.310122537979623, 53.592938892528764),
        pt(15.078743512118876, 44.08501461778593),
    ];
    let ep = pt(8.211265482583258, 35.055552764137246);
    push_bezier(
        &mut case.gv,
        e,
        Bezier {
            list,
            eflag: 1,
            ep,
            ..Bezier::default()
        },
    );
    // when
    add_edge_labels(&mut case.gv, e);
    // then
    let label = &case.gv[case.gv[e].head_label.unwrap()];
    assert!(label.set);
    assert_close(&[label.pos], &[pt(10.737076460350785, 54.89541866349728)]);
}

#[test]
fn should_give_the_points_of_the_original_for_a_virtual_edge() {
    // given
    let mut case = Case::new();
    let e = case.edge(case.a, case.b, &[]);
    let virt = case.gv.new_loose_edge(case.a, case.b, 7).unwrap();
    case.gv[virt].edge_type = VIRTUAL;
    case.gv[virt].to_orig = Some(e);
    // when
    let before = getsplinepoints(&mut case.gv, virt);
    push_bezier(
        &mut case.gv,
        virt,
        Bezier {
            list: vec![Pointf::default(); 4],
            ..Bezier::default()
        },
    );
    let after = getsplinepoints(&mut case.gv, virt);
    // then
    assert_eq!((before, after), (None, Some(e)));
}

#[test]
fn should_continue_a_spline_of_one_point_with_zeros() {
    // given
    let list = vec![Bezier {
        list: vec![pt(3.0, 4.0)],
        ..Bezier::default()
    }];
    // when
    let found = dotneato_closest(
        &Splines {
            list,
            ..Splines::default()
        },
        pt(9.0, 9.0),
    );
    // then
    assert_eq!(found, Ok(pt(1.125, 1.5)));
}
