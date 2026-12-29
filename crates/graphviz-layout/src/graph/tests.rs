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

fn names(gv: &Gv, nodes: &[NodeId]) -> Vec<String> {
    nodes.iter().map(|&n| gv.agnameof(n).to_string()).collect()
}

#[test]
fn should_order_edges_by_other_end_then_age() {
    // given
    let mut gv = Gv::new();
    let g = gv.agopen("g", Agdesc::DIRECTED).unwrap();
    let [a, b, c] = ["a", "b", "c"].map(|name| gv.agnode(g, Some(name)).unwrap());
    // when
    for (t, h) in [(a, c), (a, b), (a, c), (c, b)] {
        gv.agedge(g, t, h, None).unwrap();
    }
    // then
    let heads: Vec<_> = gv
        .agoutedges(g, a)
        .iter()
        .map(|&e| (gv.aghead(e), gv.edge_seq(e)))
        .collect();
    assert_eq!(heads, [(b, 2), (c, 1), (c, 3)]);
    let tails: Vec<_> = gv.aginedges(g, b).iter().map(|&e| gv.agtail(e)).collect();
    assert_eq!(tails, [a, c]);
}

#[test]
fn should_visit_loops_once_when_walking_all_edges() {
    // given
    let mut gv = Gv::new();
    let g = gv.agopen("g", Agdesc::DIRECTED).unwrap();
    let [a, b] = ["a", "b"].map(|name| gv.agnode(g, Some(name)).unwrap());
    let out = gv.agedge(g, a, b, None).unwrap().unwrap();
    let looped = gv.agedge(g, a, a, None).unwrap().unwrap();
    let back = gv.agedge(g, b, a, None).unwrap().unwrap();
    // when
    let mut seen = Vec::new();
    let mut next = gv.agfstedge(g, a);
    while let Some(e) = next {
        seen.push(e);
        next = gv.agnxtedge(g, e, a);
    }
    // then
    assert_eq!(seen, [looped, out, back.in_half()]);
}

#[test]
fn should_keep_creation_order_in_subgraphs_and_delete_from_nested_ones() {
    // given
    let mut gv = Gv::new();
    let g = gv.agopen("g", Agdesc::DIRECTED).unwrap();
    let [a, b, c] = ["a", "b", "c"].map(|name| gv.agnode(g, Some(name)).unwrap());
    let outer = gv.agsubg(g, Some("outer")).unwrap();
    let inner = gv.agsubg(outer, Some("inner")).unwrap();
    // when
    for n in [c, a, b] {
        gv.agsubnode(inner, n);
    }
    let e = gv.agedge(inner, a, b, None).unwrap().unwrap();
    gv.agdelnode(outer, b);
    // then
    let left = gv.agnodes(inner);
    assert_eq!(names(&gv, &left), ["a", "c"]);
    assert_eq!(gv.agnnodes(outer), 2);
    assert_eq!(gv.agnnodes(g), 3);
    assert!(gv.agcontains(g, e));
    assert!(!gv.agcontains(inner, e));
}

#[test]
fn should_have_one_edge_per_direction_in_strict_graphs() {
    // given
    let mut gv = Gv::new();
    let directed = gv.agopen("d", Agdesc::STRICT_DIRECTED).unwrap();
    let undirected = gv
        .agopen(
            "u",
            Agdesc {
                directed: false,
                strict: true,
            },
        )
        .unwrap();
    // when
    for g in [directed, undirected] {
        let [a, b] = ["a", "b"].map(|name| gv.agnode(g, Some(name)).unwrap());
        for (t, h) in [(a, b), (a, b), (b, a)] {
            gv.agedge(g, t, h, None).unwrap();
        }
    }
    // then
    let count = |g| {
        gv.agnodes(g)
            .into_iter()
            .map(|n| gv.agoutedges(g, n).len())
            .sum::<usize>()
    };
    assert_eq!((count(directed), count(undirected)), (2, 1));
}

#[test]
fn should_give_new_objects_the_defaults_of_their_subgraph() {
    // given
    let mut gv = Gv::new();
    let g = gv.agopen("g", Agdesc::DIRECTED).unwrap();
    let before = gv.agnode(g, Some("before")).unwrap();
    gv.agattr(g, AttrKind::Node, "shape", &AgStr::text("box"));
    let sub = gv.agsubg(g, Some("sub")).unwrap();
    gv.agattr(sub, AttrKind::Node, "shape", &AgStr::text("circle"));
    // when
    let inside = gv.agnode(sub, Some("inside")).unwrap();
    let after = gv.agnode(g, Some("after")).unwrap();
    // then
    let shapes = [before, inside, after].map(|n| gv.agget(n, "shape").unwrap().to_string());
    assert_eq!(shapes, ["box", "circle", "box"]);
    assert_eq!(gv.agget(before, "color"), None);
}

#[test]
fn should_keep_graph_attributes_of_existing_subgraphs() {
    // given
    let mut gv = Gv::new();
    let g = gv.agopen("g", Agdesc::DIRECTED).unwrap();
    gv.agattr(g, AttrKind::Graph, "label", &AgStr::text("one"));
    let early = gv.agsubg(g, Some("early")).unwrap();
    // when
    gv.agattr(g, AttrKind::Graph, "label", &AgStr::text("two"));
    let late = gv.agsubg(g, Some("late")).unwrap();
    gv.agset(late, "label", &AgStr::text("three"));
    let nested = gv.agsubg(late, Some("nested")).unwrap();
    // then
    let labels = [g, early, late, nested].map(|g| gv.agget(g, "label").unwrap().to_string());
    assert_eq!(labels, ["two", "one", "three", "three"]);
}

#[test]
fn should_read_numbers_like_c() {
    // given
    let numbers = [
        " 1.5x", ".5", "5.", "1e", "-2e-3", "0x1p4", "abc", "", "-", "inf", "+.e1",
    ];
    // when
    let read = numbers.map(strtod);
    // then
    let expected = [
        (1.5, 4),
        (0.5, 2),
        (5.0, 2),
        (1.0, 1),
        (-0.002, 5),
        (16.0, 5),
        (0.0, 0),
        (0.0, 0),
        (0.0, 0),
        (f64::INFINITY, 3),
        (0.0, 0),
    ];
    assert_eq!(read, expected);
    assert_eq!(strtol(" -12abc"), (-12, 4));
    assert_eq!(atoi("4294967297"), 1);
}

#[test]
fn should_sort_equal_items_stably() {
    // given
    let mut list: Vec<(i32, usize)> = [3, 1, 2, 1, 3, 2, 1].into_iter().zip(0..).collect();
    // when
    qsort(&mut list, &mut |a, b| a.0 - b.0);
    // then
    assert_eq!(
        list,
        [(1, 1), (1, 3), (1, 6), (2, 2), (2, 5), (3, 0), (3, 4)]
    );
}

#[test]
fn should_merge_sets_and_find_their_leader() {
    // given
    let mut gv = Gv::new();
    let g = gv.agopen("g", Agdesc::DIRECTED).unwrap();
    let [a, b, c] = ["a", "b", "c"].map(|name| gv.agnode(g, Some(name)).unwrap());
    // when
    gv.uf_union(b, c);
    gv.uf_union(a, b);
    // then
    assert_eq!([a, b, c].map(|n| gv.uf_find(n)), [a, a, a]);
    assert_eq!(gv[a].uf_size, 3);
}
