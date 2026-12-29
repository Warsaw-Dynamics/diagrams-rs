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
use crate::dotgen::init::init_symbols;
use crate::graph::{Agdesc, AttrKind};
use crate::html::{HtmlChild, HtmlLabel};

fn new_graph() -> (Gv, GraphId) {
    let mut gv = Gv::new();
    let g = gv.agopen("g", Agdesc::DIRECTED).unwrap();
    (gv, g)
}

fn add_node(gv: &mut Gv, g: GraphId, name: &str, attrs: &[(&str, AgStr)]) -> NodeId {
    let n = gv.agnode(g, Some(name)).unwrap();
    for (attr, value) in attrs {
        gv.agattr(g, AttrKind::Node, attr, &AgStr::text(""));
        gv.agset(n, attr, value);
    }
    init_symbols(gv, g);
    common_init_node(gv, n).unwrap();
    gv_nodesize(gv, n, false);
    n
}

fn make_node(attrs: &[(&str, &str)]) -> (Gv, NodeId) {
    let (mut gv, g) = new_graph();
    let attrs: Vec<_> = attrs
        .iter()
        .map(|&(name, value)| (name, AgStr::text(value)))
        .collect();
    let n = add_node(&mut gv, g, "n", &attrs);
    (gv, n)
}

fn polygon(gv: &Gv, n: NodeId) -> &Polygon {
    match &gv[n].shape_info {
        ShapeInfo::Polygon(polygon) => polygon,
        _ => panic!("not a polygon"),
    }
}

fn assert_close(found: &[f64], expected: &[f64]) {
    assert_eq!(found.len(), expected.len(), "{found:?}");
    for (a, b) in found.iter().zip(expected) {
        assert!((a - b).abs() < 1e-9, "{found:?} is not {expected:?}");
    }
}

fn corners(b: Boxf) -> [f64; 4] {
    [b.ll.x, b.ll.y, b.ur.x, b.ur.y]
}

#[test]
fn should_keep_the_smallest_size_of_a_box() {
    // given
    let attrs = [("shape", "box"), ("label", "Hello")];
    // when
    let (gv, n) = make_node(&attrs);
    // then
    assert_close(&[gv[n].lw, gv[n].rw, gv[n].ht], &[27.0, 27.0, 36.0]);
    let label = &gv[gv[n].label.unwrap()];
    assert_close(
        &[label.dimen.x, label.dimen.y, label.space.x, label.space.y],
        &[31.103515625, 16.8, 38.0, 36.0],
    );
}

#[test]
fn should_add_the_pen_to_the_outline_of_a_double_circle() {
    // given
    let attrs = [
        ("shape", "doublecircle"),
        ("label", "Hi"),
        ("penwidth", "2"),
    ];
    // when
    let (gv, n) = make_node(&attrs);
    // then
    assert_close(
        &[gv[n].width, gv[n].outline_width],
        &[0.6859292418782665, 0.7137070196560443],
    );
    let radii: Vec<_> = polygon(&gv, n).vertices.iter().map(|p| p.x).collect();
    assert_close(
        &radii[..4],
        &[
            -20.693452707617595,
            20.693452707617595,
            -24.693452707617595,
            24.693452707617595,
        ],
    );
}

#[test]
fn should_give_an_ellipse_without_peripheries_the_corners_of_its_outline() {
    // given
    let attrs = [
        ("shape", "ellipse"),
        ("label", ""),
        ("peripheries", "0"),
        ("penwidth", "2"),
    ];
    // when
    let (gv, n) = make_node(&attrs);
    // then
    assert_close(&[gv[n].lw, polygon(&gv, n).vertices[1].x], &[27.0, 28.0]);
}

#[test]
fn should_place_the_fields_of_a_record() {
    // given
    let attrs = [("shape", "record"), ("label", "{<p>one|two}|<q>three")];
    // when
    let (gv, n) = make_node(&attrs);
    // then
    let ShapeInfo::Record(record) = &gv[n].shape_info else {
        panic!("not a record")
    };
    assert_close(
        &corners(record.b),
        &[-40.48974609375, -24.8, 40.48974609375, 24.8],
    );
    assert_close(
        &corners(record.fld[0].fld[1].b),
        &[-40.48974609375, -24.8, -3.48974609375, 0.0],
    );
    assert_close(
        &corners(record.fld[1].b),
        &[-3.48974609375, -24.8, 40.48974609375, 24.8],
    );
}

#[test]
fn should_place_the_cells_of_a_table() {
    // given
    let label = AgStr::html(
        "<TABLE CELLSPACING=\"2\"><TR><TD PORT=\"x\" ROWSPAN=\"2\">ab</TD><TD>c</TD></TR>\
         <TR><TD WIDTH=\"50\">d<BR/><B>e</B></TD></TR></TABLE>",
    );
    let (mut gv, g) = new_graph();
    // when
    let n = add_node(
        &mut gv,
        g,
        "n",
        &[("shape", AgStr::text("plain")), ("label", label)],
    );
    // then
    assert_close(
        &[gv[n].lw, gv[n].rw, gv[n].ht],
        &[38.60693359375, 38.60693359375, 64.8],
    );
    let LabelBody::Html(html) = &gv[gv[n].label.unwrap()].u else {
        panic!("not an HTML-like label")
    };
    let HtmlLabel::Table(table) = &**html else {
        panic!("not a table")
    };
    assert_close(
        &corners(table.cells[0].data.boxf),
        &[-35.60693359375, -29.4, -16.39306640625, 29.4],
    );
    assert_close(
        &corners(table.cells[2].data.boxf),
        &[-14.39306640625, -29.4, 35.60693359375, 4.6],
    );
    assert!(matches!(&table.cells[2].child, HtmlChild::Text(text) if text.spans.len() == 2));
}

#[test]
fn should_name_a_node_whose_html_label_is_broken() {
    // given
    let (mut gv, g) = new_graph();
    // when
    let n = add_node(&mut gv, g, "n", &[("label", AgStr::html("<TABLE><TR>"))]);
    // then
    assert!(matches!(
        &gv[gv[n].label.unwrap()].u,
        LabelBody::Html(_) | LabelBody::Text(_)
    ));
    assert!(gv[n].ht >= 36.0);
}

#[test]
fn should_find_ports_of_records_and_compass_points() {
    // given
    let (mut gv, g) = new_graph();
    let label = AgStr::text("{<p>one|two}|<q>three");
    let r = add_node(
        &mut gv,
        g,
        "r",
        &[("shape", AgStr::text("record")), ("label", label)],
    );
    let b = add_node(&mut gv, g, "b", &[("shape", AgStr::text("box"))]);
    let e = gv.agedge(g, r, b, None).unwrap().unwrap();
    for (name, value) in [("tailport", "p:w"), ("headport", "nw")] {
        gv.agattr(g, AttrKind::Edge, name, &AgStr::text(""));
        gv.agset(e, name, &AgStr::text(value));
    }
    // when
    init_symbols(&mut gv, g);
    common_init_edge(&mut gv, e).unwrap();
    // then
    let (tail, head) = (&gv[e].tail_port, &gv[e].head_port);
    assert_close(
        &[tail.p.x, tail.p.y, tail.theta],
        &[-40.48974609375, 12.4, std::f64::consts::PI],
    );
    assert_eq!((tail.side, tail.order, tail.clip), (8, 51, false));
    assert_close(&[head.p.x, head.p.y], &[-27.0, 18.0]);
    assert_eq!((head.side, head.order), (12, 40));
}

#[test]
fn should_tell_inside_from_outside() {
    // given
    let (gv, n) = make_node(&[("shape", "diamond"), ("label", "")]);
    let view = NodeView::new(&gv, n).unwrap();
    let mut context = InsideContext::default();
    // when
    let found = [
        (0.0, 0.0),
        (26.0, 0.0),
        (20.0, 10.0),
        (0.0, 17.0),
        (40.0, 0.0),
    ]
    .map(|(x, y)| view.inside(&mut context, pointf(x, y)));
    // then
    assert_eq!(found, [true, true, false, true, false]);
}

#[test]
fn should_clip_a_curve_at_the_node() {
    // given
    let (mut gv, n) = make_node(&[("shape", "box"), ("label", "")]);
    gv[n].coord = pointf(100.0, 100.0);
    let mut curve = [100.0, 80.0, 60.0, 40.0].map(|x| pointf(x, 100.0));
    // when
    shape_clip(&gv, n, &mut curve);
    // then
    assert!((curve[0].x - 72.5).abs() < 0.6, "{curve:?}");
    assert_eq!(curve[3], pointf(40.0, 100.0));
}

#[test]
fn should_survive_absurd_attributes() {
    // given
    let absurd = ["1e308", "-1e308", "nan", "inf", "2147483647", "-1", "x"];
    let names = [
        "sides",
        "peripheries",
        "width",
        "height",
        "distortion",
        "skew",
        "orientation",
        "margin",
        "penwidth",
        "fontsize",
    ];
    for name in names {
        for value in absurd {
            // when
            let (gv, n) = make_node(&[("shape", "polygon"), (name, value)]);
            // then
            assert!(gv[n].label.is_some(), "{name}={value}");
        }
    }
}

#[test]
fn should_survive_deep_nesting() {
    // given
    let record = "{".repeat(100_000);
    let table = "<TABLE><TR><TD>".repeat(20_000);
    let (mut gv, g) = new_graph();
    // when
    let attrs = [
        ("shape", AgStr::text("record")),
        ("label", AgStr::text(&record)),
    ];
    let r = add_node(&mut gv, g, "r", &attrs);
    let t = add_node(&mut gv, g, "t", &[("label", AgStr::html(&table))]);
    // then
    assert!(gv[r].ht > 0.0 && gv[t].ht > 0.0);
}

#[test]
fn should_read_nested_labels_on_the_small_stack_of_a_thread() {
    // given
    let lay_out = || {
        let (mut gv, g) = new_graph();
        let nested = |depth: usize| AgStr::text(&("{".repeat(depth) + "x" + &"}".repeat(depth)));
        [100, 60_000].map(|depth| {
            let attrs = [("shape", AgStr::text("record")), ("label", nested(depth))];
            let n = add_node(&mut gv, g, "a node with a long name", &attrs);
            gv[n].lw > 40.0
        })
    };
    // when
    let is_named = std::thread::Builder::new()
        .stack_size(512 << 10)
        .spawn(lay_out)
        .unwrap()
        .join()
        .unwrap();
    // then
    assert_eq!(is_named, [false, true]);
}

#[test]
fn should_put_the_earlier_label_into_one_that_is_made_again() {
    // given
    let (mut gv, g) = new_graph();
    let [a, b] = ["a", "b"].map(|name| add_node(&mut gv, g, name, &[]));
    gv.agattr(g, AttrKind::Edge, "label", &AgStr::text("\\L\\T"));
    let e = gv.agedge(g, a, b, None).unwrap().unwrap().out_half();
    init_symbols(&mut gv, g);
    // when
    let texts = [(); 2].map(|()| {
        common_init_edge(&mut gv, e).unwrap();
        gv[gv[e].label.unwrap()].text.to_string()
    });
    // then
    assert_eq!(texts, ["\\La", "\\Laa"]);
}

#[test]
fn should_not_call_a_label_html_that_cannot_be_read() {
    // given
    let (mut gv, g) = new_graph();
    // when
    let labels = ["<TABLE><TR>", "<b>x</b>"]
        .map(|html| add_node(&mut gv, g, html, &[("label", AgStr::html(html))]));
    // then
    assert_eq!(labels.map(|n| gv[gv[n].label.unwrap()].html), [false, true]);
}
