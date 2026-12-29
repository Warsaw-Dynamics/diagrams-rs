/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, common/emit.c: orthogonal edges with rounded corners.

use crate::model::Pointf;
use crate::shapes::draw::{Drawing, Fill};
use crate::shapes::ellipse::elliptic_wedge;
use crate::shapes::geom::pointf;
use std::f64::consts::PI;

const TOLERANCE: f64 = 0.01;

fn distance(p: Pointf, q: Pointf) -> f64 {
    (p.x - q.x).hypot(p.y - q.y)
}

struct Corner {
    idx: usize,
    at: Pointf,
    /// Where the line before it ends.
    trunc_prev: Pointf,
    /// Where the line after it starts.
    trunc_next: Pointf,
    wedge_center: Pointf,
    angles: (f64, f64),
}

/// `calculate_wedge_parameters`: on which side the center lies, and the angles.
fn find_wedge(
    (dx1, dy1): (f64, f64),
    (dx2, dy2): (f64, f64),
    is_first_horizontal: bool,
) -> (Pointf, (f64, f64)) {
    let right_down = (pointf(-1.0, -1.0), (0.0, PI / 2.0));
    let right_up = (pointf(-1.0, 1.0), (-PI / 2.0, 0.0));
    let left_down = (pointf(1.0, -1.0), (PI / 2.0, PI));
    let left_up = (pointf(1.0, 1.0), (PI, 3.0 * PI / 2.0));
    if is_first_horizontal {
        return match (dx1 > 0.0, dx1 < 0.0, dy2 < 0.0, dy2 > 0.0) {
            (true, _, true, _) => right_down,
            (true, _, _, true) => right_up,
            (_, true, true, _) => left_down,
            _ => left_up,
        };
    }
    match (dy1 < 0.0, dy1 > 0.0, dx2 > 0.0, dx2 < 0.0) {
        (true, _, true, _) => left_up,
        (true, _, _, true) => (pointf(-1.0, 1.0), (3.0 * PI / 2.0, 2.0 * PI)),
        (_, true, true, _) => left_down,
        _ => right_down,
    }
}

/// `find_ortho_corners`
fn find_corners(pts: &[Pointf], radius: f64) -> Vec<Corner> {
    const TOL: f64 = 0.1;
    let mut corners: Vec<Corner> = Vec::new();
    for (i, &curr) in pts.iter().enumerate() {
        let is_distinct = |p: &&Pointf| distance(**p, curr) > TOLERANCE;
        let prev = pts[..i].iter().rev().find(is_distinct);
        let next = pts[i + 1..].iter().find(is_distinct);
        let (Some(prev), Some(next)) = (prev, next) else {
            continue;
        };
        let (dx1, dy1) = (curr.x - prev.x, curr.y - prev.y);
        let (dx2, dy2) = (next.x - curr.x, next.y - curr.y);
        let is_horizontal = |dx: f64, dy: f64| dy.abs() < TOL && dx.abs() > TOL;
        let is_vertical = |dx: f64, dy: f64| dx.abs() < TOL && dy.abs() > TOL;
        let is_first_horizontal = is_horizontal(dx1, dy1) && is_vertical(dx2, dy2);
        let is_corner = is_first_horizontal || (is_vertical(dx1, dy1) && is_horizontal(dx2, dy2));
        if !is_corner
            || corners
                .iter()
                .any(|corner| distance(curr, corner.at) < TOLERANCE)
        {
            continue;
        }
        let (len1, len2) = (dx1.hypot(dy1), dx2.hypot(dy2));
        let (d1, d2) = ((dx1 / len1, dy1 / len1), (dx2 / len2, dy2 / len2));
        let (side, angles) = find_wedge(d1, d2, is_first_horizontal);
        corners.push(Corner {
            idx: i,
            at: curr,
            trunc_prev: pointf(curr.x - d1.0 * radius, curr.y - d1.1 * radius),
            trunc_next: pointf(curr.x + d2.0 * radius, curr.y + d2.1 * radius),
            wedge_center: pointf(curr.x + side.x * radius, curr.y + side.y * radius),
            angles,
        });
    }
    corners
}

/// Draws the lines between the corners, then the arcs in the gaps.
pub(super) fn emit_rounded(job: &mut Drawing, points: &[Pointf], radius: f64, color: &str) {
    let corners = find_corners(points, radius);
    let (Some(&first), Some(&last)) = (points.first(), points.last()) else {
        return;
    };
    if corners.is_empty() {
        job.beziercurve(points, Fill::None);
        return;
    }
    let is_at_corner = |p: Pointf| {
        corners
            .iter()
            .any(|corner| distance(p, corner.at) < TOLERANCE)
    };
    let ends = corners
        .iter()
        .map(|corner| (corner.idx, corner.trunc_prev, Some(corner)));
    let mut start = (0, first);
    for (end_idx, end, corner) in ends.chain([(points.len() - 1, last, None)]) {
        let between = points.get(start.0 + 1..end_idx).unwrap_or_default();
        let mut segment = vec![start.1];
        segment.extend(between.iter().copied().filter(|&p| !is_at_corner(p)));
        segment.push(end);
        job.polyline(&segment);
        if let Some(corner) = corner {
            let after = points.get(corner.idx + 1..).unwrap_or_default();
            let repeated = after.iter().take_while(|&&p| is_at_corner(p)).count();
            start = (corner.idx + 1 + repeated, corner.trunc_next);
        }
    }
    for corner in &corners {
        let wedge = elliptic_wedge(corner.wedge_center, (radius, radius), corner.angles);
        // without the center, and the ends of the arc that are there twice
        let arc = wedge
            .get(3..wedge.len().saturating_sub(3))
            .unwrap_or_default();
        if arc.len() >= 2 {
            job.set_pencolor(color);
            job.polyline(arc);
        }
    }
}
