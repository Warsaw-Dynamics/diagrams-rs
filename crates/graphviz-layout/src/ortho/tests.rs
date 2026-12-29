/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Tests of the orthogonal routing; the expected numbers come from the original C code.

use super::*;

const SIZE: Pointf = Pointf { x: 54.0, y: 36.0 };

fn route(centres: &[(f64, f64)], edges: &[(usize, usize)]) -> GvResult<OrthoRoutes> {
    let nodes: Vec<_> = centres
        .iter()
        .map(|&(x, y)| (SIZE, Pointf::new(x, y)))
        .collect();
    let edges: Vec<_> = edges
        .iter()
        .map(|&(tail, head)| OrthoEdge {
            tail,
            head,
            p: nodes[tail].1,
            q: nodes[head].1,
        })
        .collect();
    route_edges(&nodes, &edges, &|| Ok(()))
}

/// The corners of a route, which has three equal points at each.
fn corners(route: &[Pointf]) -> Vec<(f64, f64)> {
    let mut corners: Vec<_> = route.iter().map(|p| (p.x, p.y)).collect();
    corners.dedup();
    corners
}

#[test]
fn should_route_around_nodes_like_the_original() {
    // given
    let nodes = [(27.0, 18.0), (99.0, 90.0), (27.0, 162.0)];
    // when
    let routes = route(&nodes, &[(0, 1), (1, 2), (0, 2)]);
    // then
    let Ok(OrthoRoutes::Routed(routes)) = routes else {
        panic!("no routes: {routes:?}")
    };
    let found: Vec<_> = routes.iter().map(|route| corners(route)).collect();
    let expected = [
        vec![(40.5, 18.0), (40.5, 84.0), (99.0, 84.0)],
        vec![(99.0, 96.0), (27.0, 96.0), (27.0, 162.0)],
        vec![(13.5, 18.0), (13.5, 162.0)],
    ];
    assert_eq!(found, expected);
}

#[test]
fn should_separate_the_tracks_of_a_loop_and_parallel_edges_like_the_original() {
    // given
    let nodes = [(27.0, 18.0), (99.0, 90.0)];
    // when
    let routes = route(&nodes, &[(1, 1), (0, 1), (0, 1)]);
    // then
    let Ok(OrthoRoutes::Routed(routes)) = routes else {
        panic!("no routes: {routes:?}")
    };
    let found: Vec<_> = routes.iter().map(|route| corners(route)).collect();
    let expected = [
        vec![
            (99.0, 90.0),
            (99.0, 126.0),
            (63.0, 126.0),
            (63.0, 54.0),
            (112.5, 54.0),
            (112.5, 90.0),
        ],
        vec![(27.0, 24.0), (85.5, 24.0), (85.5, 90.0)],
        vec![(27.0, 12.0), (99.0, 12.0), (99.0, 90.0)],
    ];
    assert_eq!(found, expected);
}

#[test]
fn should_report_nodes_without_borders_instead_of_aborting() {
    // given
    let nodes = [(27.0, 18.0), (27.0, 18.0)];
    // when
    let routes = route(&nodes, &[(0, 1)]);
    // then
    assert!(
        matches!(
            routes,
            Err(GvError::Failed(_)) | Ok(OrthoRoutes::NoMaze | OrthoRoutes::GaveUp)
        ),
        "{routes:?}"
    );
}
