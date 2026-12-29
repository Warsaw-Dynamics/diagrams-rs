/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, lib/pathplan/route.c: fits a spline to a path within barriers.

use super::solvers::{EVERYWHERE, solve3};
use super::{PathplanError, Pedge, Ppoint};

const EPSILON1: f64 = 1E-3;
const EPSILON2: f64 = 1E-6;

struct Tna {
    t: f64,
    a: [Ppoint; 2],
}

/// The roots `splineintersectsline` found. Two triple roots can combine to nine; the original has room for four.
struct Roots {
    values: [f64; 9],
    count: usize,
}

fn distsq(a: Ppoint, b: Ppoint) -> f64 {
    ((a.x - b.x) * (a.x - b.x)) + ((a.y - b.y) * (a.y - b.y))
}

/// Given a set of barrier segments as obstacles, a template path `inps`, and endpoint vectors `endpoint_slopes`,
/// constructs a spline fitting the path and the endpoint vectors.
pub(crate) fn proutespline(
    barriers: &[Pedge],
    inps: &[Ppoint],
    endpoint_slopes: [Ppoint; 2],
) -> Result<Vec<Ppoint>, PathplanError> {
    let first = *inps.first().ok_or(PathplanError::Degenerate)?;
    let mut ops = vec![first];
    let mut pending = vec![(
        0,
        inps.len(),
        normv(endpoint_slopes[0]),
        normv(endpoint_slopes[1]),
    )];
    /* the original calls itself for the two halves of a path it cannot fit */
    while let Some((start, inpn, ev0, ev1)) = pending.pop() {
        let part = &inps[start..start + inpn];
        if let Some((spliti, splitv)) = reallyroutespline(barriers, part, ev0, ev1, &mut ops)? {
            pending.push((start + spliti, inpn - spliti, splitv, ev1));
            pending.push((start, spliti + 1, ev0, splitv));
        }
    }
    Ok(ops)
}

/// Appends the spline for `inps` to `ops`, or returns where to split the path and the direction there.
fn reallyroutespline(
    edges: &[Pedge],
    inps: &[Ppoint],
    ev0: Ppoint,
    ev1: Ppoint,
    ops: &mut Vec<Ppoint>,
) -> Result<Option<(usize, Ppoint)>, PathplanError> {
    let inpn = inps.len();
    let mut tnas: Vec<Tna> = Vec::with_capacity(inpn);
    let mut t = 0.0;
    for i in 0..inpn {
        if i > 0 {
            t += dist(inps[i], inps[i - 1]);
        }
        tnas.push(Tna {
            t,
            a: [Ppoint::default(); 2],
        });
    }
    /* the last division is by the last value itself, as in the original */
    for i in 1..inpn {
        tnas[i].t /= tnas[inpn - 1].t;
    }
    for tna in &mut tnas {
        tna.a[0] = scale(ev0, b1(tna.t));
        tna.a[1] = scale(ev1, b2(tna.t));
    }
    let (p1, v1, p2, v2) = mkspline(inps, &tnas, ev0, ev1);
    if splinefits(edges, p1, v1, p2, v2, inps, ops) {
        return Ok(None);
    }
    let cp1 = add(p1, scale(v1, 1.0 / 3.0));
    let cp2 = sub(p2, scale(v2, 1.0 / 3.0));
    let mut maxi = None;
    let mut maxd = -1.0;
    for i in 1..inpn.saturating_sub(1) {
        let t = tnas[i].t;
        let p = Ppoint {
            x: b0(t) * p1.x + b1(t) * cp1.x + b2(t) * cp2.x + b3(t) * p2.x,
            y: b0(t) * p1.y + b1(t) * cp1.y + b2(t) * cp2.y + b3(t) * p2.y,
        };
        let d = dist(p, inps[i]);
        if d > maxd {
            maxd = d;
            maxi = Some(i);
        }
    }
    let spliti = maxi.ok_or(PathplanError::Degenerate)?;
    let splitv1 = normv(sub(inps[spliti], inps[spliti - 1]));
    let splitv2 = normv(sub(inps[spliti + 1], inps[spliti]));
    Ok(Some((spliti, normv(add(splitv1, splitv2)))))
}

fn mkspline(
    inps: &[Ppoint],
    tnas: &[Tna],
    ev0: Ppoint,
    ev1: Ppoint,
) -> (Ppoint, Ppoint, Ppoint, Ppoint) {
    let last = inps[inps.len() - 1];
    let mut scale0 = 0.0;
    let mut scale3 = 0.0;
    let mut c = [[0.0; 2]; 2];
    let mut x = [0.0; 2];
    for (tna, inp) in tnas.iter().zip(inps) {
        c[0][0] += dot(tna.a[0], tna.a[0]);
        c[0][1] += dot(tna.a[0], tna.a[1]);
        c[1][0] = c[0][1];
        c[1][1] += dot(tna.a[1], tna.a[1]);
        let tmp = sub(
            *inp,
            add(scale(inps[0], b01(tna.t)), scale(last, b23(tna.t))),
        );
        x[0] += dot(tna.a[0], tmp);
        x[1] += dot(tna.a[1], tmp);
    }
    let det01: f64 = c[0][0] * c[1][1] - c[1][0] * c[0][1];
    let det0x: f64 = c[0][0] * x[1] - c[0][1] * x[0];
    let detx1: f64 = x[0] * c[1][1] - x[1] * c[0][1];
    if det01.abs() >= 1e-6 {
        scale0 = detx1 / det01;
        scale3 = det0x / det01;
    }
    if det01.abs() < 1e-6 || scale0 <= 0.0 || scale3 <= 0.0 {
        let d01 = dist(inps[0], last) / 3.0;
        scale0 = d01;
        scale3 = d01;
    }
    (inps[0], scale(ev0, scale0), last, scale(ev1, scale3))
}

fn dist_n(p: &[Ppoint]) -> f64 {
    let mut rv = 0.0;
    for i in 1..p.len() {
        rv += (p[i].x - p[i - 1].x).hypot(p[i].y - p[i - 1].y);
    }
    rv
}

fn splinefits(
    edges: &[Pedge],
    pa: Ppoint,
    va: Ppoint,
    pb: Ppoint,
    vb: Ppoint,
    inps: &[Ppoint],
    ops: &mut Vec<Ppoint>,
) -> bool {
    let forceflag = inps.len() == 2;
    let mut first = true;
    let mut a = 4.0;
    loop {
        let sps = [
            pa,
            Ppoint {
                x: pa.x + a * va.x / 3.0,
                y: pa.y + a * va.y / 3.0,
            },
            Ppoint {
                x: pb.x - a * vb.x / 3.0,
                y: pb.y - a * vb.y / 3.0,
            },
            pb,
        ];

        /* shortcuts (paths shorter than the shortest path) not allowed -
         * they must be outside the constraint polygon.  this can happen
         * if the candidate spline intersects the constraint polygon exactly
         * on sides or vertices.  maybe this could be more elegant, but
         * it solves the immediate problem. we could also try jittering the
         * constraint polygon, or computing the candidate spline more carefully,
         * for example using the path. SCN */
        if first && dist_n(&sps) < dist_n(inps) - EPSILON1 {
            return false;
        }
        first = false;

        if splineisinside(edges, &sps) {
            ops.extend(&sps[1..]);
            return true;
        }
        // is `a` 0, accounting for the precision with which it was computed (on the
        // last loop iteration) below?
        if a < 0.005 {
            if forceflag {
                ops.extend(&sps[1..]);
            }
            return forceflag;
        }
        if a > 0.01 {
            a /= 2.0;
        } else {
            a = 0.0;
        }
    }
}

fn splineisinside(edges: &[Pedge], sps: &[Ppoint; 4]) -> bool {
    for edge in edges {
        let lps = [edge.a, edge.b];
        let Some(roots) = splineintersectsline(sps, &lps) else {
            continue;
        };
        for &t in &roots.values[..roots.count] {
            if !(EPSILON2..=1.0 - EPSILON2).contains(&t) {
                continue;
            }
            let td = t * t * t;
            let tc = 3.0 * t * t * (1.0 - t);
            let tb = 3.0 * t * (1.0 - t) * (1.0 - t);
            let ta = (1.0 - t) * (1.0 - t) * (1.0 - t);
            let ip = Ppoint {
                x: ta * sps[0].x + tb * sps[1].x + tc * sps[2].x + td * sps[3].x,
                y: ta * sps[0].y + tb * sps[1].y + tc * sps[2].y + td * sps[3].y,
            };
            if distsq(ip, lps[0]) < EPSILON1 || distsq(ip, lps[1]) < EPSILON1 {
                continue;
            }
            return false;
        }
    }
    true
}

/// Where the spline meets the segment, or `None` when it runs along it.
fn splineintersectsline(sps: &[Ppoint; 4], lps: &[Ppoint; 2]) -> Option<Roots> {
    let xs = [sps[0].x, sps[1].x, sps[2].x, sps[3].x];
    let ys = [sps[0].y, sps[1].y, sps[2].y, sps[3].y];
    let xcoeff = [lps[0].x, lps[1].x - lps[0].x];
    let ycoeff = [lps[0].y, lps[1].y - lps[0].y];
    let mut roots = Roots {
        values: [0.0; 9],
        count: 0,
    };
    let mut xroots = [0.0; 3];
    let mut yroots = [0.0; 3];
    if xcoeff[1] == 0.0 {
        let mut scoeff = points2coeff(xs);
        scoeff[0] -= xcoeff[0];
        let xrootn = solve3(&scoeff, &mut xroots);
        if ycoeff[1] == 0.0 {
            scoeff = points2coeff(ys);
            scoeff[0] -= ycoeff[0];
            let yrootn = solve3(&scoeff, &mut yroots);
            match (xrootn == EVERYWHERE, yrootn == EVERYWHERE) {
                (true, true) => return None,
                (true, false) => yroots[..yrootn]
                    .iter()
                    .for_each(|&y| addroot(y, &mut roots)),
                (false, true) => xroots[..xrootn]
                    .iter()
                    .for_each(|&x| addroot(x, &mut roots)),
                (false, false) => {
                    for &x in &xroots[..xrootn] {
                        for _ in yroots[..yrootn].iter().filter(|&&y| x == y) {
                            addroot(x, &mut roots);
                        }
                    }
                }
            }
            return Some(roots);
        }
        if xrootn == EVERYWHERE {
            return None;
        }
        add_roots_on_segment(&xroots[..xrootn], points2coeff(ys), ycoeff, &mut roots);
        return Some(roots);
    }
    let rat = ycoeff[1] / xcoeff[1];
    let mut scoeff = points2coeff([
        sps[0].y - rat * sps[0].x,
        sps[1].y - rat * sps[1].x,
        sps[2].y - rat * sps[2].x,
        sps[3].y - rat * sps[3].x,
    ]);
    scoeff[0] += rat * xcoeff[0] - ycoeff[0];
    let xrootn = solve3(&scoeff, &mut xroots);
    if xrootn == EVERYWHERE {
        return None;
    }
    add_roots_on_segment(&xroots[..xrootn], points2coeff(xs), xcoeff, &mut roots);
    Some(roots)
}

fn add_roots_on_segment(candidates: &[f64], scoeff: [f64; 4], coeff: [f64; 2], roots: &mut Roots) {
    for &tv in candidates {
        if (0.0..=1.0).contains(&tv) {
            let mut sv = scoeff[0] + tv * (scoeff[1] + tv * (scoeff[2] + tv * scoeff[3]));
            sv = (sv - coeff[0]) / coeff[1];
            if (0.0..=1.0).contains(&sv) {
                addroot(tv, roots);
            }
        }
    }
}

fn points2coeff(v: [f64; 4]) -> [f64; 4] {
    let [v0, v1, v2, v3] = v;
    [
        v0,
        3.0 * (v1 - v0),
        3.0 * v0 + 3.0 * v2 - 6.0 * v1,
        v3 + 3.0 * v1 - (v0 + 3.0 * v2),
    ]
}

fn addroot(root: f64, roots: &mut Roots) {
    if (0.0..=1.0).contains(&root) {
        roots.values[roots.count] = root;
        roots.count += 1;
    }
}

fn normv(mut v: Ppoint) -> Ppoint {
    let mut d = v.x * v.x + v.y * v.y;
    if d > 1e-6 {
        d = d.sqrt();
        v.x /= d;
        v.y /= d;
    }
    v
}

fn add(p1: Ppoint, p2: Ppoint) -> Ppoint {
    Ppoint {
        x: p1.x + p2.x,
        y: p1.y + p2.y,
    }
}

fn sub(p1: Ppoint, p2: Ppoint) -> Ppoint {
    Ppoint {
        x: p1.x - p2.x,
        y: p1.y - p2.y,
    }
}

fn dist(p1: Ppoint, p2: Ppoint) -> f64 {
    let dx = p2.x - p1.x;
    let dy = p2.y - p1.y;
    dx.hypot(dy)
}

fn scale(p: Ppoint, c: f64) -> Ppoint {
    Ppoint {
        x: p.x * c,
        y: p.y * c,
    }
}

fn dot(p1: Ppoint, p2: Ppoint) -> f64 {
    p1.x * p2.x + p1.y * p2.y
}

fn b0(t: f64) -> f64 {
    let tmp = 1.0 - t;
    tmp * tmp * tmp
}

fn b1(t: f64) -> f64 {
    let tmp = 1.0 - t;
    3.0 * t * tmp * tmp
}

fn b2(t: f64) -> f64 {
    let tmp = 1.0 - t;
    3.0 * t * t * tmp
}

fn b3(t: f64) -> f64 {
    t * t * t
}

fn b01(t: f64) -> f64 {
    let tmp = 1.0 - t;
    tmp * tmp * (tmp + 3.0 * t)
}

fn b23(t: f64) -> f64 {
    let tmp = 1.0 - t;
    t * t * (3.0 * tmp + t)
}
