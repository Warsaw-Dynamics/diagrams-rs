/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, dotgen/compound.c: clips splines to cluster boxes. Also the map of cluster names of
//! common/utils.c.

use std::collections::HashMap;
use std::collections::hash_map::Entry;

use crate::arrows::{arrow_end_clip, arrow_start_clip};
use crate::graph::{Gv, GvError, GvResult};
use crate::model::{Bezier, Boxf, EdgeId, GraphId, Pointf, c_min};
use crate::shapes::geom::{inside, mid_pointf};
use crate::shapes::utils::bezier;

/// Return point where line segment [pp,cp] intersects the box bp. Assume cp is outside the box, and pp is on or in the box.
/// `None` when they do not meet, where C stops the program.
fn box_intersectf(pp: Pointf, cp: Pointf, bp: &Boxf) -> Option<Pointf> {
    let (ll, ur) = (bp.ll, bp.ur);
    let at_x = |x: f64| {
        Pointf::new(
            x,
            pp.y + ((x - pp.x) * (pp.y - cp.y) / (pp.x - cp.x)).round(),
        )
    };
    let at_y = |y: f64| {
        Pointf::new(
            pp.x + ((y - pp.y) * (pp.x - cp.x) / (pp.y - cp.y)).round(),
            y,
        )
    };
    let in_y = |p: &Pointf| p.y >= ll.y && p.y <= ur.y;
    let in_x = |p: &Pointf| p.x >= ll.x && p.x <= ur.x;
    let left = (cp.x < ll.x).then(|| at_x(ll.x)).filter(in_y);
    let right = || (cp.x > ur.x).then(|| at_x(ur.x)).filter(in_y);
    let bottom = || (cp.y < ll.y).then(|| at_y(ll.y)).filter(in_x);
    let top = || (cp.y > ur.y).then(|| at_y(ur.y)).filter(in_x);
    left.or_else(right).or_else(bottom).or_else(top)
}

/// Clusters by name: `mkClustMap`. Used as cgraph does not support a flat namespace of clusters.
type ClusterMap = HashMap<String, GraphId>;

fn fill_map(gv: &mut Gv, g: GraphId, map: &mut ClusterMap) {
    for cl in gv[g].clust.clone() {
        let name = gv.agnameof_graph(cl).as_str().to_owned();
        match map.entry(name) {
            Entry::Occupied(first) => {
                let name = first.key();
                gv.warn(format!(
                    "Two clusters named {name} - the second will be ignored"
                ));
            }
            Entry::Vacant(place) => {
                place.insert(cl);
            }
        }
        fill_map(gv, cl, map);
    }
}

/// Returns the cluster that the attribute `name` of `e` names, if there is one.
fn get_cluster(gv: &mut Gv, e: EdgeId, name: &str, map: &ClusterMap) -> Option<GraphId> {
    let cluster_name = gv
        .agget(e, name)
        .filter(|value| !value.is_empty())?
        .as_str()
        .to_owned();
    let found = map.get(&cluster_name).copied();
    if found.is_none() {
        gv.warn(format!("cluster named {cluster_name} not found"));
    }
    found
}

/// The lines that `Crossing` looks for.
#[derive(Clone, Copy)]
enum Axis {
    /// a vertical line, `findVertical`
    X,
    /// a horizontal line, `findHorizontal`
    Y,
}

/// A side of a box: the line `coord` between `min` and `max` on the other axis.
#[derive(Clone, Copy)]
struct Side {
    axis: Axis,
    coord: f64,
    min: f64,
    max: f64,
}

impl Side {
    /// The coordinates across and along the line.
    fn split(&self, p: Pointf) -> (f64, f64) {
        match self.axis {
            Axis::X => (p.x, p.y),
            Axis::Y => (p.y, p.x),
        }
    }

    /* The following functions are derived from pp. 411-415 (pp. 791-795)
     * of Graphics Gems. In the code there, they use a SGN function to
     * count crossings. This doesn't seem to handle certain special cases,
     * as when the last point is on the line. It certainly didn't work
     * for us when we used int values; see bug 145. We needed to use `fcmp` instead.
     *
     * Possibly unnecessary with double values, but harmless.
     */

    /// Return the number of times the Bézier control polygon crosses the line.
    fn count_cross(&self, pts: &[Pointf; 4]) -> i32 {
        let fcmp = |p| {
            let (across, _) = self.split(p);
            i32::from(across > self.coord) - i32::from(across < self.coord)
        };
        let mut sign = fcmp(pts[0]);
        let mut num_crossings = i32::from(sign == 0);
        for &p in &pts[1..] {
            let old_sign = sign;
            sign = fcmp(p);
            if sign != old_sign && old_sign != 0 {
                num_crossings += 1;
            }
        }
        num_crossings
    }

    /// Given 4 Bézier control points pts, corresponding to the portion of an initial spline with path parameter in the range
    /// 0.0 <= tmin <= t <= tmax <= 1.0, return t where the spline first crosses the side, -1 if not found. This is done by
    /// binary subdivision.
    fn find(&self, pts: &[Pointf; 4], tmin: f64, tmax: f64) -> GvResult<f64> {
        /// C has no limit; coordinates that are not numbers would take forever.
        const MAX_PARTS: usize = 100_000;
        let mut todo = vec![(*pts, tmin, tmax)];
        for _ in 0..MAX_PARTS {
            let Some((pts, tmin, tmax)) = todo.pop() else {
                return Ok(-1.0);
            };
            if tmin == tmax {
                return Ok(tmin);
            }
            let no_cross = self.count_cross(&pts);
            if no_cross == 0 {
                continue;
            }
            // if 1 crossing and on the line (within 0.005 point)
            let (across, along) = self.split(pts[3]);
            if no_cross == 1 && (across - self.coord).abs() <= 0.005 {
                if self.min <= along && along <= self.max {
                    return Ok(tmax);
                }
                continue;
            }
            // split the Bézier into halves, trying the first half first.
            let (_, left, right) = bezier(&pts, 0.5);
            let middle = (tmin + tmax) / 2.0;
            todo.push((right, middle, tmax));
            todo.push((left, tmin, middle));
        }
        Err(GvError::Failed(
            "the crossing of an edge and a cluster cannot be found".into(),
        ))
    }
}

/// Given four spline control points and a box, find the shortest portion of the spline from pts[0] to the intersection with the
/// box, if any. If an intersection is found, the four points are stored in pts[0..3] with pts[3] being on the box, and true is
/// returned. Otherwise, pts is left unchanged and false is returned.
fn spline_intersectf(pts: &mut [Pointf; 4], bb: &Boxf) -> GvResult<bool> {
    let mut tmin = 2.0;
    let origpts = *pts;
    let (ll, ur) = (bb.ll, bb.ur);
    let sides = [
        Side {
            axis: Axis::X,
            coord: ll.x,
            min: ll.y,
            max: ur.y,
        },
        Side {
            axis: Axis::X,
            coord: ur.x,
            min: ll.y,
            max: ur.y,
        },
        Side {
            axis: Axis::Y,
            coord: ll.y,
            min: ll.x,
            max: ur.x,
        },
        Side {
            axis: Axis::Y,
            coord: ur.y,
            min: ll.x,
            max: ur.x,
        },
    ];
    for side in sides {
        let t = side.find(pts, 0.0, c_min(1.0, tmin))?;
        if t >= 0.0 && t < tmin {
            *pts = bezier(&origpts, t).1;
            tmin = t;
        }
    }
    Ok(tmin < 2.0)
}

/// Four control points of a longer list.
fn four(list: &[Pointf], at: usize) -> [Pointf; 4] {
    [list[at], list[at + 1], list[at + 2], list[at + 3]]
}

/// An edge while it is clipped.
struct Compound<'a> {
    e: EdgeId,
    /// original Bézier for e; its points change
    bez: Bezier,
    /// new Bézier
    nbez: Bezier,
    /// first control point
    starti: usize,
    /// last control point
    endi: usize,
    names: &'a str,
}

/// The arrow of an edge and a cluster do not fit together; C stops the program with an assertion.
struct Impossible;

impl Compound<'_> {
    /// Finds the first Bézier crossing the head cluster, and truncates the spline to the box edge. False leaves the end alone.
    fn clip_head(&mut self, gv: &mut Gv, lh: GraphId) -> GvResult<Result<bool, Impossible>> {
        let bb = gv[lh].bb;
        let (tail, head) = (gv[gv.agtail(self.e)].coord, gv[gv.aghead(self.e)].coord);
        let bez = &mut self.bez;
        if !inside(head, bb) {
            let name = gv
                .agget(self.e, "lhead")
                .map_or("", |name| name.as_str())
                .to_owned();
            gv.warn(format!(
                "{}: head not inside head cluster {name}",
                self.names
            ));
            return Ok(Ok(false));
        }
        /* If first control point is in bb, degenerate case. Spline
         * reduces to four points between the arrow head and the point
         * where the segment between the first control point and arrow head
         * crosses box.
         */
        if inside(bez.list[0], bb) {
            if inside(tail, bb) {
                let name = gv
                    .agget(self.e, "lhead")
                    .map_or("", |name| name.as_str())
                    .to_owned();
                gv.warn(format!(
                    "{}: tail is inside head cluster {name}",
                    self.names
                ));
                return Ok(Ok(false));
            }
            if inside(bez.sp, bb) {
                return Ok(Ok(false));
            }
            // must be arrowhead on tail
            let crossing = box_intersectf(bez.list[0], bez.sp, &bb).filter(|_| bez.sflag != 0);
            let Some(p) = crossing else {
                return Ok(Err(Impossible));
            };
            bez.list[3] = p;
            bez.list[1] = mid_pointf(p, bez.sp);
            bez.list[0] = mid_pointf(bez.list[1], bez.sp);
            bez.list[2] = mid_pointf(bez.list[1], p);
            if bez.eflag != 0 {
                self.endi = arrow_end_clip(
                    gv,
                    self.e,
                    &mut bez.list,
                    self.starti,
                    0,
                    &mut self.nbez,
                    bez.eflag,
                );
            }
            self.endi += 3;
            return Ok(Ok(true));
        }
        let last = bez.list.len() - 1;
        self.endi = 0;
        while self.endi < last {
            let mut pts = four(&bez.list, self.endi);
            let found = spline_intersectf(&mut pts, &bb)?;
            bez.list[self.endi..self.endi + 4].copy_from_slice(&pts);
            if found {
                break;
            }
            self.endi += 3;
        }
        if self.endi == last {
            // no intersection
            let crossing = box_intersectf(bez.ep, bez.list[last], &bb).filter(|_| bez.eflag != 0);
            let Some(p) = crossing else {
                return Ok(Err(Impossible));
            };
            self.nbez.ep = p;
            return Ok(Ok(true));
        }
        if bez.eflag != 0 {
            self.endi = arrow_end_clip(
                gv,
                self.e,
                &mut bez.list,
                self.starti,
                self.endi,
                &mut self.nbez,
                bez.eflag,
            );
        }
        self.endi += 3;
        Ok(Ok(true))
    }

    /// Finds the last Bézier crossing the tail cluster, and truncates the spline to the box edge. False leaves the end alone.
    fn clip_tail(&mut self, gv: &mut Gv, lt: GraphId) -> GvResult<Result<bool, Impossible>> {
        let bb = gv[lt].bb;
        let (tail, head) = (gv[gv.agtail(self.e)].coord, gv[gv.aghead(self.e)].coord);
        let bez = &mut self.bez;
        if !inside(tail, bb) {
            let name = gv
                .agget(self.e, "ltail")
                .map_or("", |name| name.as_str())
                .to_owned();
            gv.warn(format!(
                "{}: tail not inside tail cluster {name}",
                self.names
            ));
            return Ok(Ok(false));
        }
        /* If last control point is in bb, degenerate case. Spline
         * reduces to four points between arrow head, and the point
         * where the segment between the last control point and the
         * arrow head crosses box.
         */
        let end = bez.list[self.endi];
        if inside(end, bb) {
            if inside(head, bb) {
                let name = gv
                    .agget(self.e, "ltail")
                    .map_or("", |name| name.as_str())
                    .to_owned();
                gv.warn(format!(
                    "{}: head is inside tail cluster {name}",
                    self.names
                ));
                return Ok(Ok(false));
            }
            let tip = self.nbez.ep;
            if bez.eflag == 0 || inside(tip, bb) {
                return Ok(Ok(false));
            }
            let Some(p) = box_intersectf(end, tip, &bb) else {
                return Ok(Err(Impossible));
            };
            let starti = self.endi - 3;
            bez.list[starti] = p;
            bez.list[starti + 2] = mid_pointf(p, tip);
            bez.list[starti + 3] = mid_pointf(bez.list[starti + 2], tip);
            bez.list[starti + 1] = mid_pointf(bez.list[starti + 2], p);
            self.starti = starti;
            self.clip_tail_arrow(gv);
            return Ok(Ok(true));
        }
        self.starti = self.endi;
        while self.starti > 0 {
            let at = self.starti - 3;
            let mut pts = four(&bez.list, at);
            pts.reverse();
            if spline_intersectf(&mut pts, &bb)? {
                pts.reverse();
                bez.list[at..at + 4].copy_from_slice(&pts);
                break;
            }
            self.starti = at;
        }
        if self.starti != 0 {
            self.starti -= 3;
            self.clip_tail_arrow(gv);
        } else if bez.sflag != 0 {
            let Some(p) = box_intersectf(bez.sp, bez.list[0], &bb) else {
                return Ok(Err(Impossible));
            };
            self.nbez.sp = p;
        }
        Ok(Ok(true))
    }

    fn clip_tail_arrow(&mut self, gv: &Gv) {
        let bez = &mut self.bez;
        if bez.sflag != 0 {
            let endp = self.endi - 3;
            self.starti = arrow_start_clip(
                gv,
                self.e,
                &mut bez.list,
                self.starti,
                endp,
                &mut self.nbez,
                bez.sflag,
            );
        }
    }
}

/// If edge e has a cluster head and/or cluster tail, clip spline to outside of cluster.
/// Requirement: spline is composed of only one part, with n control points where n >= 4 and n (mod 3) = 1.
/// If edge has arrowheads, reposition them.
fn make_compound_edge(gv: &mut Gv, e: EdgeId, clust_map: &ClusterMap) -> GvResult<()> {
    // find head and tail target clusters, if defined
    let lh = get_cluster(gv, e, "lhead", clust_map);
    let lt = get_cluster(gv, e, "ltail", clust_map);
    if lh.is_none() && lt.is_none() {
        return Ok(());
    }
    let names = format!(
        "{} -> {}",
        gv.agnameof(gv.agtail(e)).as_str(),
        gv.agnameof(gv.aghead(e)).as_str()
    );
    let bez = match gv[e].spl.as_deref().map(|spl| spl.list.as_slice()) {
        None | Some([]) => return Ok(()),
        Some([bez]) => bez.clone(),
        // at present, we only handle single spline case
        Some(_) => {
            gv.warn(format!("{names}: spline size > 1 not supported"));
            return Ok(());
        }
    };
    if bez.list.len() < 4 {
        return Ok(());
    }
    let nbez = Bezier {
        eflag: bez.eflag,
        sflag: bez.sflag,
        ..Bezier::default()
    };
    let mut edge = Compound {
        e,
        bez,
        nbez,
        starti: 0,
        endi: 0,
        names: &names,
    };

    let head = match lh {
        Some(lh) => edge.clip_head(gv, lh)?,
        None => Ok(false),
    };
    if let Ok(false) = head {
        // if no lh, or something went wrong, use original head
        edge.endi = edge.bez.list.len() - 1;
        if edge.bez.eflag != 0 {
            edge.nbez.ep = edge.bez.ep;
        }
    }
    let tail = match lt {
        Some(lt) if head.is_ok() => edge.clip_tail(gv, lt)?,
        _ => Ok(false),
    };
    if head.is_err() || tail.is_err() {
        gv.warn(format!(
            "{names}: the edge does not cross the box of its cluster and is not clipped"
        ));
        return Ok(());
    }
    if let Ok(false) = tail {
        // if no lt, or something went wrong, use original tail. Note: starti == 0
        if edge.bez.sflag != 0 {
            edge.nbez.sp = edge.bez.sp;
        }
    }

    // complete Bézier and attach new Bézier to edge
    let Compound {
        bez,
        mut nbez,
        starti,
        endi,
        ..
    } = edge;
    nbez.list = bez
        .list
        .get(starti..=endi)
        .map(<[Pointf]>::to_vec)
        .unwrap_or_default();
    if let Some(slot) = gv[e]
        .spl
        .as_deref_mut()
        .and_then(|spl| spl.list.first_mut())
    {
        *slot = nbez;
    }
    Ok(())
}

pub fn dot_compound_edges(gv: &mut Gv, g: GraphId) -> GvResult<()> {
    let mut clust_map = ClusterMap::new();
    fill_map(gv, g, &mut clust_map);
    for n in gv.agnodes(g) {
        for e in gv.agoutedges(g, n) {
            make_compound_edge(gv, e, &clust_map)?;
        }
    }
    Ok(())
}
