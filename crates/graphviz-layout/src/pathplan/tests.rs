/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Tests of the path planning functions; the expected numbers come from the original C code.

use super::*;

const L_SHAPE: [(f64, f64); 6] = [
    (0.0, 0.0),
    (0.0, 100.0),
    (60.0, 100.0),
    (60.0, 60.0),
    (20.0, 60.0),
    (20.0, 0.0),
];

fn points(xy: &[(f64, f64)]) -> Vec<Ppoint> {
    xy.iter().map(|&(x, y)| Ppoint { x, y }).collect()
}

#[test]
fn should_bend_the_shortest_path_at_the_inner_corner() {
    // given
    let polygon = points(&L_SHAPE);
    let ends = [Ppoint { x: 10.0, y: 0.0 }, Ppoint { x: 60.0, y: 80.0 }];
    // when
    let path = pshortestpath(&polygon, ends, &|| false);
    // then
    assert_eq!(path, Ok(points(&[(10.0, 0.0), (20.0, 60.0), (60.0, 80.0)])));
}

#[test]
fn should_fit_the_spline_the_original_fits() {
    // given
    let polygon = points(&L_SHAPE);
    let path = points(&[(10.0, 0.0), (20.0, 60.0), (60.0, 80.0)]);
    let slopes = [Ppoint { x: 0.0, y: 1.0 }, Ppoint { x: 1.0, y: 0.0 }];
    let next = polygon.iter().cycle().skip(1);
    let barriers: Vec<Pedge> = polygon
        .iter()
        .zip(next)
        .map(|(&a, &b)| Pedge { a, b })
        .collect();
    // when
    let spline = proutespline(&barriers, &path, slopes);
    // then
    let expected = points(&[
        (10.0, 0.0),
        (10.0, 27.034500134658757),
        (3.9387519224836574, 38.25372427923941),
        (20.0, 60.0),
        (31.808464435666075, 75.98817988598675),
        (40.123840200001865, 80.0),
        (60.0, 80.0),
    ]);
    assert_eq!(spline, Ok(expected));
}

#[test]
fn should_refuse_input_that_crashes_the_original() {
    // given
    let line = points(&[(1.0, 1.0), (1.0, 1.0), (2.0, 2.0)]);
    let nowhere = points(&[(f64::NAN, 0.0), (f64::NAN, 1.0), (f64::NAN, 2.0)]);
    let ends = [line[0], line[2]];
    // when
    let results =
        [&line, &nowhere, &Vec::new()].map(|polygon| pshortestpath(polygon, ends, &|| false));
    // then
    assert_eq!(results, [const { Err(PathplanError::Degenerate) }; 3]);
}
