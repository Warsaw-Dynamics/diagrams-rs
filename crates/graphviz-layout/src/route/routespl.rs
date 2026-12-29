/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, common/routespl.c.

use super::{MILLIPOINT, Path, SplineInfo, add_edge_labels, approxeqpt, clip_and_install};
use crate::graph::{Gv, GvError, GvResult};
use crate::model::{
    Boxf, EDGETYPE_CURVED, EDGETYPE_PLINE, EdgeId, GraphId, NORMAL, NodeId, Pointf, fmax, fmin,
};
use crate::pathplan::{PathplanError, Pedge, Ppoint, make_polyline, proutespline, pshortestpath};
use crate::shapes::geom::{add_pointf, dist, mid_pointf};

fn pp(p: Pointf) -> Ppoint {
    Ppoint { x: p.x, y: p.y }
}

fn from_pp(points: &[Ppoint]) -> Vec<Pointf> {
    points.iter().map(|p| Pointf::new(p.x, p.y)).collect()
}

/// The value, or `None` where C returns a negative number.
fn planned<T>(result: Result<T, PathplanError>) -> GvResult<Option<T>> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(PathplanError::Cancelled) => Err(GvError::Cancelled),
        Err(_) => Ok(None),
    }
}

fn shortest_path(gv: &Gv, poly: &[Ppoint], eps: [Ppoint; 2]) -> GvResult<Option<Vec<Ppoint>>> {
    planned(pshortestpath(poly, eps, &|| gv.poll().is_err()))
}

fn polygon_edges(poly: &[Ppoint]) -> Vec<Pedge> {
    (0..poly.len())
        .map(|i| Pedge {
            a: poly[i],
            b: poly[(i + 1) % poly.len()],
        })
        .collect()
}

/// `simpleSplineRoute`: given a simple (ccw) polygon, route an edge from tp to hp.
pub(crate) fn simple_spline_route(
    gv: &Gv,
    tp: Pointf,
    hp: Pointf,
    poly: &[Pointf],
    polyline: bool,
) -> GvResult<Option<Vec<Pointf>>> {
    let poly: Vec<Ppoint> = poly.iter().map(|&p| pp(p)).collect();
    let Some(pl) = shortest_path(gv, &poly, [pp(tp), pp(hp)])? else {
        return Ok(None);
    };
    if polyline {
        return Ok(Some(from_pp(&make_polyline(&pl))));
    }
    let spl = planned(proutespline(
        &polygon_edges(&poly),
        &pl,
        [Ppoint::default(); 2],
    ))?;
    Ok(spl.map(|spl| from_pp(&spl)))
}

const FUDGE: f64 = 0.0001;

fn limit_boxes(gv: &Gv, boxes: &mut [Boxf], pps: &[Pointf], delta: f64) -> GvResult<()> {
    let num_div = delta * boxes.len() as f64;
    let mut splinepi = 0;
    while splinepi + 3 < pps.len() {
        let mut si = 0.0;
        while si <= num_div {
            if si % 64.0 == 0.0 {
                gv.poll()?;
            }
            let t = si / num_div;
            let mut sp = [
                pps[splinepi],
                pps[splinepi + 1],
                pps[splinepi + 2],
                pps[splinepi + 3],
            ];
            sp[0].x += t * (sp[1].x - sp[0].x);
            sp[0].y += t * (sp[1].y - sp[0].y);
            sp[1].x += t * (sp[2].x - sp[1].x);
            sp[1].y += t * (sp[2].y - sp[1].y);
            sp[2].x += t * (sp[3].x - sp[2].x);
            sp[2].y += t * (sp[3].y - sp[2].y);
            sp[0].x += t * (sp[1].x - sp[0].x);
            sp[0].y += t * (sp[1].y - sp[0].y);
            sp[1].x += t * (sp[2].x - sp[1].x);
            sp[1].y += t * (sp[2].y - sp[1].y);
            sp[0].x += t * (sp[1].x - sp[0].x);
            sp[0].y += t * (sp[1].y - sp[0].y);
            for b in boxes.iter_mut() {
                // this tested ok on 64bit machines, but on 32bit we need this FUDGE
                // or graphs/directed/records.gv fails
                if sp[0].y <= b.ur.y + FUDGE && sp[0].y >= b.ll.y - FUDGE {
                    b.ll.x = fmin(b.ll.x, sp[0].x);
                    b.ur.x = fmax(b.ur.x, sp[0].x);
                }
            }
            si += 1.0;
        }
        splinepi += 3;
    }
    Ok(())
}

const INIT_DELTA: f64 = 10.0;
/// number of times to try to limiting boxes to regain space, using smaller divisions
const LOOP_TRIES: i32 = 15;

/// The box list as a polygon. `None` when the boxes do not follow each other.
fn boxes_to_polygon(boxes: &[Boxf]) -> Result<Vec<Ppoint>, (i32, i32)> {
    fn left_side(b: Boxf) -> [Ppoint; 2] {
        [
            Ppoint {
                x: b.ll.x,
                y: b.ur.y,
            },
            Ppoint {
                x: b.ll.x,
                y: b.ll.y,
            },
        ]
    }
    fn right_side(b: Boxf) -> [Ppoint; 2] {
        [
            Ppoint {
                x: b.ur.x,
                y: b.ll.y,
            },
            Ppoint {
                x: b.ur.x,
                y: b.ur.y,
            },
        ]
    }
    let boxn = boxes.len();
    let mut polypoints = Vec::with_capacity(boxn * 8);
    // I assume that the path goes either down only or up - right - down
    for bi in 0..boxn {
        let (mut prev, mut next) = (0, 0);
        if bi > 0 {
            prev = if boxes[bi].ll.y > boxes[bi - 1].ll.y {
                -1
            } else {
                1
            };
        }
        if bi + 1 < boxn {
            next = if boxes[bi + 1].ll.y > boxes[bi].ll.y {
                1
            } else {
                -1
            };
        }
        if prev != next {
            if next == -1 || prev == 1 {
                polypoints.extend(left_side(boxes[bi]));
            } else {
                polypoints.extend(right_side(boxes[bi]));
            }
        } else if prev == 0 {
            // single box
            polypoints.extend(left_side(boxes[bi]));
        } else if prev != -1 {
            return Err((prev, next));
        }
    }
    for bi in (0..boxn).rev() {
        let (mut prev, mut next) = (0, 0);
        if bi + 1 < boxn {
            prev = if boxes[bi].ll.y > boxes[bi + 1].ll.y {
                -1
            } else {
                1
            };
        }
        if bi > 0 {
            next = if boxes[bi - 1].ll.y > boxes[bi].ll.y {
                1
            } else {
                -1
            };
        }
        if prev != next {
            if next == -1 || prev == 1 {
                polypoints.extend(left_side(boxes[bi]));
            } else {
                polypoints.extend(right_side(boxes[bi]));
            }
        } else if prev == 0 {
            // single box
            polypoints.extend(right_side(boxes[bi]));
        } else if prev == -1 {
            polypoints.extend(right_side(boxes[bi]));
            polypoints.extend(left_side(boxes[bi]));
        } else {
            // it went badly, e.g. degenerate box in boxlist
            return Err((prev, next));
        }
    }
    Ok(polypoints)
}

fn flip_boxes(boxes: &mut [Boxf]) {
    for b in boxes {
        let v = b.ur.y;
        b.ur.y = -b.ll.y;
        b.ll.y = -v;
    }
}

/// `routesplines_`: routes a path using the path info in pp. This includes start and end points plus a collection of
/// contiguous boxes containing the terminal points. The boxes are converted into a containing polygon. A shortest path is
/// constructed within the polygon from between the terminal points. If polyline is true, this path is converted to a spline
/// representation. Otherwise, we call the path planner to convert the polyline into a smooth spline staying within the polygon.
/// In both cases, the function returns the computed control points.
///
/// During cleanup, the function determines the x-extent of the spline in the box, so the box can be shrunk to the minimum
/// width. The extra space can then be used by other edges.
///
/// `None` when the path cannot be routed; the reason is in the messages.
fn route(gv: &mut Gv, path: &mut Path, polyline: bool) -> GvResult<Option<Vec<Pointf>>> {
    let mut realedge = path.data;
    while let Some(e) = realedge.filter(|&e| gv[e].edge_type != NORMAL) {
        realedge = gv[e].to_orig;
    }
    let Some(realedge) = realedge else {
        gv.warn("in routesplines, cannot find NORMAL edge");
        return Ok(None);
    };
    let boxn = path.nbox;
    if !checkpath(gv, path) {
        return Ok(None);
    }
    let (tail, head) = (gv.agtail(realedge), gv.aghead(realedge));
    let boxes = &mut path.boxes[..boxn];
    let flip = boxn > 1 && boxes[0].ll.y > boxes[1].ll.y;
    if flip {
        flip_boxes(boxes);
    }
    if tail == head {
        let message = format!(
            "in routesplines, edge is a loop at {}",
            gv.agnameof(head).as_str()
        );
        gv.warn(message);
        return Ok(None);
    }
    let mut polypoints = match boxes_to_polygon(boxes) {
        Ok(polypoints) => polypoints,
        Err((prev, next)) => {
            gv.warn(format!(
                "in routesplines, illegal values of prev {prev} and next {next}"
            ));
            return Ok(None);
        }
    };
    if flip {
        flip_boxes(boxes);
        for p in &mut polypoints {
            p.y *= -1.0;
        }
    }

    for b in boxes.iter_mut() {
        b.ll.x = f64::MAX;
        b.ur.x = f64::MIN;
    }
    let Some(pl) = shortest_path(gv, &polypoints, [pp(path.start.p), pp(path.end.p)])? else {
        gv.warn("in routesplines, Pshortestpath failed");
        return Ok(None);
    };

    let spl = if polyline {
        make_polyline(&pl)
    } else {
        let mut evs = [Ppoint::default(); 2];
        if path.start.constrained {
            evs[0] = Ppoint {
                x: path.start.theta.cos(),
                y: path.start.theta.sin(),
            };
        }
        if path.end.constrained {
            evs[1] = Ppoint {
                x: -path.end.theta.cos(),
                y: -path.end.theta.sin(),
            };
        }
        let Some(spl) = planned(proutespline(&polygon_edges(&polypoints), &pl, evs))? else {
            gv.warn("in routesplines, Proutespline failed");
            return Ok(None);
        };
        spl
    };
    let ps = from_pp(&spl);
    let Some(&first) = ps.first() else {
        return Ok(None);
    };

    // if the spline is horizontal or vertical, the `limitBoxes` loop will not
    // converge, but we know the expected outcome trivially
    let is_horizontal = !ps.iter().any(|p| (first.y - p.y).abs() > FUDGE);
    let is_vertical = !ps.iter().any(|p| (first.x - p.x).abs() > FUDGE);
    let mut unbounded = true;
    if is_horizontal || is_vertical {
        for b in boxes.iter_mut() {
            b.ll.x = first.x;
            b.ur.x = first.x;
        }
        unbounded = false;
    }

    let mut delta = INIT_DELTA;
    for _ in 0..LOOP_TRIES {
        if !unbounded {
            break;
        }
        limit_boxes(gv, boxes, &ps, delta)?;
        /* The following check is necessary because if a box is not very
         * high, it is possible that the sampling above might miss it.
         * Therefore, we make the sample finer until all boxes have
         * valid values. cf. bug 456.
         */
        if boxes
            .iter()
            .any(|b| b.ll.x == f64::MAX || b.ur.x == f64::MIN)
        {
            delta *= 2.0; // try again with a finer interval
        } else {
            unbounded = false;
        }
    }
    if unbounded {
        /* Either an extremely short, even degenerate, box, or some failure with the path
         * planner causing the spline to miss some boxes. In any case, use the shortest path
         * to bound the boxes. This will probably mean a bad edge, but we avoid an infinite
         * loop and we can see the bad edge, and even use the showboxes scaffolding.
         */
        limit_boxes(gv, boxes, &from_pp(&make_polyline(&pl)), INIT_DELTA)?;
        let message = format!(
            "Unable to reclaim box space in spline routing for edge \"{}\" -> \"{}\". Something is probably seriously wrong.",
            gv.agnameof(tail).as_str(),
            gv.agnameof(head).as_str()
        );
        gv.warn(message);
    }
    Ok(Some(ps))
}

pub(crate) fn routesplines(gv: &mut Gv, path: &mut Path) -> GvResult<Option<Vec<Pointf>>> {
    route(gv, path, false)
}

pub(crate) fn routepolylines(gv: &mut Gv, path: &mut Path) -> GvResult<Option<Vec<Pointf>>> {
    route(gv, path, true)
}

fn overlap(i0: f64, i1: f64, j0: f64, j1: f64) -> f64 {
    if i1 <= j0 || i0 >= j1 {
        return 0.0;
    }
    // does the first interval subsume the second?
    if i0 <= j0 && i1 >= j1 {
        return i1 - i0;
    }
    // does the second interval subsume the first?
    if j0 <= i0 && j1 >= i1 {
        return j1 - j0;
    }
    if j0 <= i0 && i0 <= j1 {
        return j1 - i0;
    }
    i1 - j0
}

/// Repairs minor errors in the boxpath, such as boxes not joining or slightly intersecting. False on failure.
///
/// Boxes without an area are removed, but `nbox` stays: the places at the end keep what was there, as in C.
fn checkpath(gv: &mut Gv, path: &mut Path) -> bool {
    let boxes = &mut path.boxes[..path.nbox];
    let mut boxn = 0;
    for bi in 0..boxes.len() {
        let b = boxes[bi];
        if (b.ll.y - b.ur.y).abs() < 0.01 || (b.ll.x - b.ur.x).abs() < 0.01 {
            continue;
        }
        boxes[boxn] = b;
        boxn += 1;
    }
    if boxn == 0 {
        // C reads the memory before the boxes here, and finds no path if there was no box at all.
        gv.warn("in checkpath, an edge has no box to run through");
        return false;
    }
    let is_reversed = |b: &Boxf| b.ll.x > b.ur.x || b.ll.y > b.ur.y;
    if is_reversed(&boxes[0]) {
        gv.warn("in checkpath, box 0 has LL coord > UR coord");
        return false;
    }
    for bi in 0..boxn - 1 {
        let (mut ba, mut bb) = (boxes[bi], boxes[bi + 1]);
        if is_reversed(&bb) {
            gv.warn(format!(
                "in checkpath, box {} has LL coord > UR coord",
                bi + 1
            ));
            return false;
        }
        join_boxes(&mut ba, &mut bb);
        separate_boxes(&mut ba, &mut bb);
        (boxes[bi], boxes[bi + 1]) = (ba, bb);
    }

    let clamp = |p: &mut Pointf, b: &Boxf| {
        if p.x < b.ll.x || p.x > b.ur.x || p.y < b.ll.y || p.y > b.ur.y {
            p.x = fmax(p.x, b.ll.x);
            p.x = fmin(p.x, b.ur.x);
            p.y = fmax(p.y, b.ll.y);
            p.y = fmin(p.y, b.ur.y);
        }
    };
    clamp(&mut path.start.p, &boxes[0]);
    clamp(&mut path.end.p, &boxes[boxn - 1]);
    true
}

/// Makes boxes that do not touch meet.
fn join_boxes(ba: &mut Boxf, bb: &mut Boxf) {
    let mut l = ba.ur.x < bb.ll.x;
    let mut r = ba.ll.x > bb.ur.x;
    let mut d = ba.ur.y < bb.ll.y;
    let mut u = ba.ll.y > bb.ur.y;
    let errs = [l, r, d, u].iter().filter(|&&err| err).count();
    if errs == 0 {
        return;
    }
    if l {
        std::mem::swap(&mut ba.ur.x, &mut bb.ll.x);
        l = false;
    } else if r {
        std::mem::swap(&mut ba.ll.x, &mut bb.ur.x);
        r = false;
    } else if d {
        std::mem::swap(&mut ba.ur.y, &mut bb.ll.y);
        d = false;
    } else if u {
        std::mem::swap(&mut ba.ll.y, &mut bb.ur.y);
        u = false;
    }
    for _ in 0..errs - 1 {
        let (a, b) = if l {
            l = false;
            (&mut ba.ur.x, &mut bb.ll.x)
        } else if r {
            r = false;
            (&mut ba.ll.x, &mut bb.ur.x)
        } else if d {
            d = false;
            (&mut ba.ur.y, &mut bb.ll.y)
        } else if u {
            u = false;
            (&mut ba.ll.y, &mut bb.ur.y)
        } else {
            return;
        };
        let xy = (*a + *b) / 2.0 + 0.5;
        *a = xy;
        *b = xy;
    }
}

/// Takes the space that two boxes share from one of them.
fn separate_boxes(ba: &mut Boxf, bb: &mut Boxf) {
    let xoverlap = overlap(ba.ll.x, ba.ur.x, bb.ll.x, bb.ur.x);
    let yoverlap = overlap(ba.ll.y, ba.ur.y, bb.ll.y, bb.ur.y);
    if !(xoverlap > 0.0 && yoverlap > 0.0) {
        return;
    }
    if xoverlap < yoverlap {
        if ba.ur.x - ba.ll.x > bb.ur.x - bb.ll.x {
            // take space from ba
            if ba.ur.x < bb.ur.x {
                ba.ur.x = bb.ll.x;
            } else {
                ba.ll.x = bb.ur.x;
            }
        } else if ba.ur.x < bb.ur.x {
            // take space from bb
            bb.ll.x = ba.ur.x;
        } else {
            bb.ur.x = ba.ll.x;
        }
    } else if ba.ur.y - ba.ll.y > bb.ur.y - bb.ll.y {
        // symmetric for y coords: take space from ba
        if ba.ur.y < bb.ur.y {
            ba.ur.y = bb.ll.y;
        } else {
            ba.ll.y = bb.ur.y;
        }
    } else if ba.ur.y < bb.ur.y {
        // take space from bb
        bb.ll.y = ba.ur.y;
    } else {
        bb.ur.y = ba.ll.y;
    }
}

fn get_centroid(gv: &Gv, g: GraphId) -> Pointf {
    let bb = gv[g].bb;
    Pointf::new((bb.ll.x + bb.ur.x) / 2.0, (bb.ll.y + bb.ur.y) / 2.0)
}

fn cycle_contains_edge(gv: &Gv, cycle: &[NodeId], edge: EdgeId) -> bool {
    let (start, end) = (gv.agtail(edge), gv.aghead(edge));
    let before = cycle.iter().cycle().skip(cycle.len().saturating_sub(1));
    before
        .zip(cycle)
        .any(|(&c_start, &c_end)| c_start == start && c_end == end)
}

fn is_cycle_unique(cycles: &[Vec<NodeId>], cycle: &[NodeId]) -> bool {
    // if all the items match in equal length cycles then we're not unique
    !cycles
        .iter()
        .any(|cur| cur.len() == cycle.len() && cur.iter().all(|item| cycle.contains(item)))
}

/// `find_all_cycles`, with `dfs` as a loop. The time grows exponentially with the size of the graph, as in C; here the work
/// has a limit.
fn find_all_cycles(gv: &Gv, g: GraphId) -> GvResult<Vec<Vec<NodeId>>> {
    const MAX_STEPS: usize = 100_000_000;
    let mut cycles: Vec<Vec<NodeId>> = vec![];
    let mut steps = 0;
    for end in gv.agnodes(g) {
        let mut visited = vec![end];
        let mut pending = vec![gv.agfstout(g, end)];
        while let Some(next) = pending.last_mut() {
            let Some(e) = *next else {
                pending.pop();
                visited.pop();
                continue;
            };
            *next = gv.agnxtout(g, e);
            steps += 1 + visited.len() / 16;
            if steps > MAX_STEPS {
                return Err(GvError::Limit(
                    "splines=curved: too many cycles in the graph".into(),
                ));
            }
            if steps & 0xfff == 0 {
                gv.poll()?;
            }
            let search = gv.aghead(e);
            if visited.contains(&search) {
                if search == end && is_cycle_unique(&cycles, &visited) {
                    steps += cycles.len();
                    cycles.push(visited.clone());
                }
            } else {
                visited.push(search);
                pending.push(gv.agfstout(g, search));
            }
        }
    }
    Ok(cycles)
}

fn get_cycle_centroid(gv: &Gv, g: GraphId, edge: EdgeId) -> GvResult<Pointf> {
    let cycles = find_all_cycles(gv, g)?;
    // find the center of the shortest cycle containing this edge
    // cycles of length 2 do their own thing, we want 3 or
    let mut shortest: Option<&Vec<NodeId>> = None;
    for cycle in cycles.iter().filter(|cycle| cycle.len() >= 3) {
        if shortest.is_none_or(|shortest| shortest.len() > cycle.len())
            && cycle_contains_edge(gv, cycle, edge)
        {
            shortest = Some(cycle);
        }
    }
    let Some(cycle) = shortest else {
        return Ok(get_centroid(gv, g));
    };
    let mut sum = Pointf::default();
    for &n in cycle {
        sum.x += gv[n].coord.x;
        sum.y += gv[n].coord.y;
    }
    let cnt = cycle.len() as f64;
    Ok(Pointf::new(sum.x / cnt, sum.y / cnt))
}

fn bend(spl: &mut [Pointf; 4], centroid: Pointf) {
    let midpt = mid_pointf(spl[0], spl[3]);
    let r = dist(spl[3], spl[0]) / 5.0;
    let v_x = centroid.x - midpt.x;
    let v_y = centroid.y - midpt.y;
    let mag_v = v_x.hypot(v_y);
    if mag_v == 0.0 {
        return; // if midpoint == centroid, don't divide by zero
    }
    // + would be closest point
    let a = Pointf::new(midpt.x - v_x / mag_v * r, midpt.y - v_y / mag_v * r);
    // this can be improved
    spl[1] = a;
    spl[2] = a;
}

/// `makeStraightEdges`: routes edges between the same nodes; `edge_list` must not be empty.
pub(crate) fn make_straight_edges(
    gv: &mut Gv,
    g: GraphId,
    edge_list: &[EdgeId],
    et: u16,
    sinfo: &SplineInfo,
) -> GvResult<()> {
    let Some(&e) = edge_list.first() else {
        return Ok(());
    };
    let head = gv.aghead(e);
    let from = add_pointf(gv[gv.agtail(e)].coord, gv[e].tail_port.p);
    let to = add_pointf(gv[head].coord, gv[e].head_port.p);
    let mut dumb = [from, from, to, to];
    if edge_list.len() == 1 || gv.concentrate {
        if et == EDGETYPE_CURVED {
            bend(&mut dumb, get_cycle_centroid(gv, g, e)?);
        }
        clip_and_install(gv, e, head, &mut dumb, sinfo)?;
        add_edge_labels(gv, e);
        return Ok(());
    }

    let mut del = Pointf::default();
    // otherwise a degenerate case
    if !approxeqpt(dumb[0], dumb[3], MILLIPOINT) {
        let perp = Pointf::new(dumb[0].y - dumb[3].y, dumb[3].x - dumb[0].x);
        let l_perp = perp.x.hypot(perp.y);
        let xstep = gv[gv.agroot(g)].nodesep;
        let dx = f64::from(xstep.wrapping_mul((edge_list.len() - 1) as i32) / 2);
        dumb[1].x = dumb[0].x + dx * perp.x / l_perp;
        dumb[1].y = dumb[0].y + dx * perp.y / l_perp;
        dumb[2].x = dumb[3].x + dx * perp.x / l_perp;
        dumb[2].y = dumb[3].y + dx * perp.y / l_perp;
        del.x = -f64::from(xstep) * perp.x / l_perp;
        del.y = -f64::from(xstep) * perp.y / l_perp;
    }

    for &e0 in edge_list {
        let mut dumber = dumb;
        let head0 = gv.aghead(e0);
        if head0 != head {
            dumber.reverse();
        }
        if et == EDGETYPE_PLINE {
            let mut spl = from_pp(&make_polyline(&dumber.map(pp)));
            clip_and_install(gv, e0, head0, &mut spl, sinfo)?;
        } else {
            clip_and_install(gv, e0, head0, &mut dumber, sinfo)?;
        }
        add_edge_labels(gv, e0);
        dumb[1] = add_pointf(dumb[1], del);
        dumb[2] = add_pointf(dumb[2], del);
    }
    Ok(())
}
