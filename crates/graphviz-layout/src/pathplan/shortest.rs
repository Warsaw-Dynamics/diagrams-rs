/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, lib/pathplan/shortest.c: the shortest path between two points inside a polygon.

use std::collections::HashMap;

use super::triang::{Turn, ccw, isdiagonal};
use super::{PathplanError, Ppoint};

/// `tedge_t`: the ends are indices of points, `right_index` is the triangle on the other side.
#[derive(Clone, Copy)]
struct Tedge {
    pnl0p: usize,
    pnl1p: usize,
    right_index: Option<usize>,
}

struct Triangle {
    mark: u8,
    e: [Tedge; 3],
}

/// The points of the polygon followed by the two end points, with the links of `pointnlink_t`.
struct Points {
    pp: Vec<Ppoint>,
    link: Vec<Option<usize>>,
}

struct Deque {
    pnlps: Vec<usize>,
    fpnlpi: usize,
    lpnlpi: usize,
    apex: usize,
}

#[derive(Clone, Copy, PartialEq)]
enum Side {
    Front,
    Back,
}

/// Finds a shortest path contained in the polygon between the two points of `eps`.
pub(crate) fn pshortestpath(
    polyp: &[Ppoint],
    eps: [Ppoint; 2],
    cancel: &dyn Fn() -> bool,
) -> Result<Vec<Ppoint>, PathplanError> {
    let mut points = load_points(polyp)?;
    let pnll = points.pp.len();
    let mut tris = triangulate(&points.pp, cancel)?;
    connecttris(&mut tris);

    /* find first and last triangles */
    let find = |p: Ppoint| tris.iter().position(|t| pointintri(t, &points.pp, p));
    let ftrii = find(eps[0]).ok_or(PathplanError::SourceOutside)?;
    let ltrii = find(eps[1]).ok_or(PathplanError::DestinationOutside)?;

    /* mark the strip of triangles from eps[0] to eps[1] */
    if !marktripath(&mut tris, ftrii, ltrii) {
        /* a straight line is better than failing */
        return Ok(eps.to_vec());
    }

    /* if endpoints in same triangle, use a single line */
    if ftrii == ltrii {
        return Ok(eps.to_vec());
    }

    /* build funnel and shortest path linked list (in add2dq) */
    let epnls = [pnll, pnll + 1];
    points.pp.extend(eps);
    points.link.extend([None, None]);
    let mut dq = Deque {
        pnlps: vec![0; polyp.len() * 2],
        fpnlpi: polyp.len(),
        lpnlpi: polyp.len() - 1,
        apex: 0,
    };
    add2dq(&mut dq, Side::Front, epnls[0], &mut points)?;
    dq.apex = dq.fpnlpi;
    let mut next = Some(ftrii);
    while let Some(trii) = next {
        tris[trii].mark = 2;
        let e = tris[trii].e;
        let pp = |i: usize| points.pp[i];

        /* find the left and right points of the exiting edge */
        let exit = e
            .iter()
            .position(|edge| edge.right_index.is_some_and(|r| tris[r].mark == 1));
        let (lpnlp, rpnlp) = match exit {
            None => {
                /* in last triangle */
                let last = dq.pnlps[dq.lpnlpi];
                if ccw(eps[1], pp(dq.pnlps[dq.fpnlpi]), pp(last)) == Turn::Ccw {
                    (last, epnls[1])
                } else {
                    (epnls[1], last)
                }
            }
            Some(ei) => {
                let pnlp = e[(ei + 1) % 3].pnl1p;
                if ccw(pp(e[ei].pnl0p), pp(pnlp), pp(e[ei].pnl1p)) == Turn::Ccw {
                    (e[ei].pnl1p, e[ei].pnl0p)
                } else {
                    (e[ei].pnl0p, e[ei].pnl1p)
                }
            }
        };

        /* update deque */
        if trii == ftrii {
            add2dq(&mut dq, Side::Back, lpnlp, &mut points)?;
            add2dq(&mut dq, Side::Front, rpnlp, &mut points)?;
        } else if dq.pnlps[dq.fpnlpi] != rpnlp && dq.pnlps[dq.lpnlpi] != rpnlp {
            /* add right point to deque */
            let splitindex = finddqsplit(&dq, rpnlp, &points.pp);
            splitdq(&mut dq, Side::Back, splitindex);
            add2dq(&mut dq, Side::Front, rpnlp, &mut points)?;
            /* if the split is behind the apex, then reset apex */
            if splitindex > dq.apex {
                dq.apex = splitindex;
            }
        } else {
            /* add left point to deque */
            let splitindex = finddqsplit(&dq, lpnlp, &points.pp);
            splitdq(&mut dq, Side::Front, splitindex);
            add2dq(&mut dq, Side::Back, lpnlp, &mut points)?;
            /* if the split is in front of the apex, then reset apex */
            if splitindex < dq.apex {
                dq.apex = splitindex;
            }
        }
        next = exit.and_then(|ei| e[ei].right_index);
    }

    collect_path(&points, epnls[1])
}

/// Makes sure the polygon is CCW and drops repeated points.
fn load_points(polyp: &[Ppoint]) -> Result<Points, PathplanError> {
    let pn = polyp.len();
    let mut minx = f64::INFINITY;
    let mut minpi = None;
    for (pi, p) in polyp.iter().enumerate() {
        if minx > p.x {
            minx = p.x;
            minpi = Some(pi);
        }
    }
    let minpi = minpi.ok_or(PathplanError::Degenerate)?;
    let p2 = polyp[minpi];
    let p1 = polyp[if minpi == 0 { pn - 1 } else { minpi - 1 }];
    let p3 = polyp[(minpi + 1) % pn];
    let mut pp: Vec<Ppoint> = Vec::with_capacity(pn + 2);
    if (p1.x == p2.x && p2.x == p3.x && p3.y > p2.y) || ccw(p1, p2, p3) != Turn::Ccw {
        for pi in (0..pn).rev() {
            if pi < pn - 1 && polyp[pi].x == polyp[pi + 1].x && polyp[pi].y == polyp[pi + 1].y {
                continue;
            }
            pp.push(polyp[pi]);
        }
    } else {
        for pi in 0..pn {
            if pi > 0 && polyp[pi].x == polyp[pi - 1].x && polyp[pi].y == polyp[pi - 1].y {
                continue;
            }
            pp.push(polyp[pi]);
        }
    }
    if pp.len() < 3 {
        return Err(PathplanError::Degenerate);
    }
    /* the original links each point to itself until it enters the deque */
    let link = (0..pp.len()).map(Some).collect();
    Ok(Points { pp, link })
}

fn triangulate(pp: &[Ppoint], cancel: &dyn Fn() -> bool) -> Result<Vec<Triangle>, PathplanError> {
    let mut tris = Vec::with_capacity(pp.len());
    let mut points: Vec<usize> = (0..pp.len()).collect();
    while points.len() > 3 {
        if cancel() {
            return Err(PathplanError::Cancelled);
        }
        let point_count = points.len();
        let ear = (0..point_count).find(|&pnli| {
            isdiagonal(pnli, (pnli + 2) % point_count, point_count, |k| {
                pp[points[k]]
            })
        });
        let Some(pnli) = ear else {
            /* "triangulation failed": the original goes on with the triangles it has */
            return Ok(tris);
        };
        let pnlip1 = (pnli + 1) % point_count;
        loadtriangle(
            &mut tris,
            points[pnli],
            points[pnlip1],
            points[(pnli + 2) % point_count],
        );
        points.remove(pnlip1);
    }
    loadtriangle(&mut tris, points[0], points[1], points[2]);
    Ok(tris)
}

fn loadtriangle(tris: &mut Vec<Triangle>, pnlap: usize, pnlbp: usize, pnlcp: usize) {
    let edge = |pnl0p, pnl1p| Tedge {
        pnl0p,
        pnl1p,
        right_index: None,
    };
    tris.push(Triangle {
        mark: 0,
        e: [edge(pnlap, pnlbp), edge(pnlbp, pnlcp), edge(pnlcp, pnlap)],
    });
}

/// Connects all pairs of triangles that share an edge. The original compares every pair of triangles; an edge is in two
/// triangles at most, so looking the other one up gives the same connections.
fn connecttris(tris: &mut [Triangle]) {
    let mut open: HashMap<(usize, usize), (usize, usize)> = HashMap::with_capacity(tris.len() * 2);
    for tri2 in 0..tris.len() {
        for ej in 0..3 {
            let e = tris[tri2].e[ej];
            let key = (e.pnl0p.min(e.pnl1p), e.pnl0p.max(e.pnl1p));
            if let Some((tri1, ei)) = open.insert(key, (tri2, ej)) {
                tris[tri1].e[ei].right_index = Some(tri2);
                tris[tri2].e[ej].right_index = Some(tri1);
            }
        }
    }
}

/// Finds and marks the path from trii to trij.
fn marktripath(tris: &mut [Triangle], trii: usize, trij: usize) -> bool {
    tris[trii].mark = 1;
    let mut path = vec![(trii, 0)];
    while let Some((tri, ei)) = path.last_mut() {
        if *tri == trij {
            return true;
        }
        if *ei == 3 {
            tris[*tri].mark = 0;
            path.pop();
            continue;
        }
        let right = tris[*tri].e[*ei].right_index;
        *ei += 1;
        if let Some(right) = right.filter(|&r| tris[r].mark == 0) {
            tris[right].mark = 1;
            path.push((right, 0));
        }
    }
    false
}

/// Adds a new point to the deque, either front or back.
fn add2dq(
    dq: &mut Deque,
    side: Side,
    pnlp: usize,
    points: &mut Points,
) -> Result<(), PathplanError> {
    let occupied = dq.lpnlpi >= dq.fpnlpi;
    if side == Side::Front {
        if occupied {
            points.link[pnlp] = Some(dq.pnlps[dq.fpnlpi]); /* shortest path links */
        }
        dq.fpnlpi = dq.fpnlpi.checked_sub(1).ok_or(PathplanError::Degenerate)?;
        dq.pnlps[dq.fpnlpi] = pnlp;
    } else {
        if occupied {
            points.link[pnlp] = Some(dq.pnlps[dq.lpnlpi]); /* shortest path links */
        }
        dq.lpnlpi += 1;
        *dq.pnlps
            .get_mut(dq.lpnlpi)
            .ok_or(PathplanError::Degenerate)? = pnlp;
    }
    Ok(())
}

fn splitdq(dq: &mut Deque, side: Side, index: usize) {
    if side == Side::Front {
        dq.lpnlpi = index;
    } else {
        dq.fpnlpi = index;
    }
}

fn finddqsplit(dq: &Deque, pnlp: usize, pp: &[Ppoint]) -> usize {
    let at = |index: usize| pp[dq.pnlps[index]];
    for index in dq.fpnlpi..dq.apex {
        if ccw(at(index + 1), at(index), pp[pnlp]) == Turn::Ccw {
            return index;
        }
    }
    let mut index = dq.lpnlpi;
    while index > dq.apex {
        if ccw(at(index - 1), at(index), pp[pnlp]) == Turn::Cw {
            return index;
        }
        index -= 1;
    }
    dq.apex
}

fn pointintri(tri: &Triangle, pp: &[Ppoint], p: Ppoint) -> bool {
    let sum = tri
        .e
        .iter()
        .filter(|e| ccw(pp[e.pnl0p], pp[e.pnl1p], p) != Turn::Cw)
        .count();
    sum == 3 || sum == 0
}

/// Follows the links from the destination back to the source.
fn collect_path(points: &Points, last: usize) -> Result<Vec<Ppoint>, PathplanError> {
    let mut path = Vec::new();
    let mut pnlp = Some(last);
    while let Some(i) = pnlp {
        if path.len() == points.pp.len() {
            /* the links of a degenerate polygon can form a ring, which the original would follow for ever */
            return Err(PathplanError::Degenerate);
        }
        path.push(points.pp[i]);
        pnlp = points.link[i];
    }
    path.reverse();
    Ok(path)
}
