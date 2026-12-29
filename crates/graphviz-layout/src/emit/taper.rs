/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, common/taper.c: the outline of an edge that gets thinner on its way.

use crate::model::Pointf;
use crate::shapes::geom::pointf;
use crate::shapes::utils::bezier;
use std::f64::consts::PI;

const BEZIERSUBDIVISION: i32 = 20;
const MITERLIMIT: f64 = 10.0;

fn d2r(degrees: f64) -> f64 {
    PI * degrees / 180.0
}

/// `myatan`
fn natural_direction(y: f64, x: f64) -> f64 {
    if x == 0.0 && y == 0.0 {
        return 0.0;
    }
    let v = y.atan2(x);
    if v >= 0.0 { v } else { v + 2.0 * PI }
}

/// `mod` that accepts floats and makes negatives positive.
fn mymod(original: f64, modulus: f64) -> f64 {
    if original < 0.0 || original >= modulus {
        let v = -(original / modulus).floor();
        return v * modulus + original;
    }
    original
}

#[derive(Clone, Copy, Default)]
struct PathPoint {
    x: f64,
    y: f64,
    length_so_far: f64,
    dir: f64,
    lout: f64,
    bevel: bool,
    dir2: f64,
}

/// Turns all curves into lines.
fn path_to_lines(points: &[Pointf]) -> Vec<PathPoint> {
    let Some((&first, rest)) = points.split_first() else {
        return Vec::new();
    };
    let at = |p: Pointf, length_so_far: f64| PathPoint {
        x: p.x,
        y: p.y,
        length_so_far,
        ..PathPoint::default()
    };
    let mut path = vec![at(first, 0.0)];
    let mut length = 0.0;
    let mut start = first;
    for piece in rest.as_chunks::<3>().0 {
        let v = [start, piece[0], piece[1], piece[2]];
        let mut p0 = start;
        for step in 1..=BEZIERSUBDIVISION {
            let (p1, ..) = bezier(&v, f64::from(step) / f64::from(BEZIERSUBDIVISION));
            length += (p0.x - p1.x).hypot(p0.y - p1.y);
            path.push(at(p1, length));
            p0 = p1;
        }
        start = piece[2];
    }
    path
}

/// The width of one side at a part of the length, for the whole length and the width at the start.
pub(super) type HalfWidth = fn(f64, f64, f64) -> f64;

/// Miter and bevel points and directions.
fn find_joints(path: &mut [PathPoint], half_width: HalfWidth, width: f64) {
    let count = path.len();
    let whole = path.last().map_or(0.0, |last| last.length_so_far);
    for i in 0..count {
        let (last, next) = (path[(i + count - 1) % count], path[(i + 1) % count]);
        let cur = &mut path[i];
        let ndir = natural_direction(next.y - cur.y, next.x - cur.x);
        let ldir = natural_direction(last.y - cur.y, last.x - cur.x);
        let line_radius = half_width(cur.length_so_far, whole, width);
        if i == 0 || i == count - 1 {
            cur.lout = line_radius;
            cur.dir = if i == 0 {
                ndir + d2r(90.0)
            } else {
                ldir - d2r(90.0)
            };
            cur.dir2 = cur.dir;
            continue;
        }
        let mut theta = ndir - ldir;
        if theta < 0.0 {
            theta += d2r(360.0);
        }
        let phi = d2r(90.0) - theta / 2.0;
        // distance and direction to the junction point
        cur.lout = if phi.cos() == 0.0 {
            0.0
        } else {
            line_radius / phi.cos()
        };
        cur.dir = ndir + d2r(90.0) + phi;
        cur.dir2 = cur.dir;
        if cur.lout > MITERLIMIT * line_radius {
            cur.bevel = true;
            cur.lout = line_radius;
            cur.dir = mymod(ldir - d2r(90.0), d2r(360.0));
            cur.dir2 = mymod(ndir + d2r(90.0), d2r(360.0));
        }
    }
}

/// The outline of the curves with this width.
pub(super) fn taper(points: &[Pointf], half_width: HalfWidth, width: f64) -> Vec<Pointf> {
    let mut path = path_to_lines(points);
    find_joints(&mut path, half_width, width);
    let place =
        |p: &PathPoint, dir: f64| pointf(p.x + dir.cos() * p.lout, p.y + dir.sin() * p.lout);
    // The original has x in both coordinates.
    let bevel =
        |p: &PathPoint, dir: f64| pointf(p.x + p.lout * dir.cos(), p.x + p.lout * dir.sin());
    let mut outline = Vec::with_capacity(2 * path.len() + 1);
    for p in &path {
        outline.push(place(p, p.dir));
        if p.bevel {
            outline.push(bevel(p, p.dir2));
        }
    }
    let Some((end, others)) = path.split_last() else {
        return outline;
    };
    outline.push(place(end, end.dir + d2r(180.0)));
    for p in others.iter().rev() {
        outline.push(place(p, p.dir2 + d2r(180.0)));
        if p.bevel {
            outline.push(bevel(p, p.dir + d2r(180.0)));
        }
    }
    outline
}
