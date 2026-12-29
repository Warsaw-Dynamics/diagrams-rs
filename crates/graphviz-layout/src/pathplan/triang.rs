/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, lib/pathplan/triang.c: triangulation of simple polygons.

use super::Ppoint;

/// The return values of the C `ccw`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Turn {
    /// `ISCCW`
    Ccw,
    /// `ISCW`
    Cw,
    /// `ISON`
    On,
}

/// Are the given points counter-clockwise, clockwise, or co-linear?
pub(crate) fn ccw(p1: Ppoint, p2: Ppoint, p3: Ppoint) -> Turn {
    let d = (p1.y - p2.y) * (p3.x - p2.x) - (p3.y - p2.y) * (p1.x - p2.x);
    if d > 0.0 {
        Turn::Cw
    } else if d < 0.0 {
        Turn::Ccw
    } else {
        Turn::On
    }
}

/// Is pb between pa and pc?
fn between(pa: Ppoint, pb: Ppoint, pc: Ppoint) -> bool {
    let pba = Ppoint {
        x: pb.x - pa.x,
        y: pb.y - pa.y,
    };
    let pca = Ppoint {
        x: pc.x - pa.x,
        y: pc.y - pa.y,
    };
    if ccw(pa, pb, pc) != Turn::On {
        return false;
    }
    pca.x * pba.x + pca.y * pba.y >= 0.0
        && pca.x * pca.x + pca.y * pca.y <= pba.x * pba.x + pba.y * pba.y
}

/// Line to line intersection.
fn intersects(pa: Ppoint, pb: Ppoint, pc: Ppoint, pd: Ppoint) -> bool {
    let (abc, abd) = (ccw(pa, pb, pc), ccw(pa, pb, pd));
    let (cda, cdb) = (ccw(pc, pd, pa), ccw(pc, pd, pb));
    if abc == Turn::On || abd == Turn::On || cda == Turn::On || cdb == Turn::On {
        return between(pa, pb, pc)
            || between(pa, pb, pd)
            || between(pc, pd, pa)
            || between(pc, pd, pb);
    }
    ((abc == Turn::Ccw) ^ (abd == Turn::Ccw)) && ((cda == Turn::Ccw) ^ (cdb == Turn::Ccw))
}

/// Is (i, i + 2) a diagonal of the polygon of `pointn` points that `indexer` returns?
pub(crate) fn isdiagonal(
    i: usize,
    ip2: usize,
    pointn: usize,
    indexer: impl Fn(usize) -> Ppoint,
) -> bool {
    /* neighborhood test */
    let ip1 = (i + 1) % pointn;
    let im1 = (i + pointn - 1) % pointn;
    let (pi, pip2) = (indexer(i), indexer(ip2));
    /* If P[i] is a convex vertex [ i+1 left of (i-1,i) ]. */
    let res = if ccw(indexer(im1), pi, indexer(ip1)) == Turn::Ccw {
        ccw(pi, pip2, indexer(im1)) == Turn::Ccw && ccw(pip2, pi, indexer(ip1)) == Turn::Ccw
    } else {
        /* Assume (i - 1, i, i + 1) not collinear. */
        ccw(pi, pip2, indexer(ip1)) == Turn::Cw
    };
    if !res {
        return false;
    }

    /* check against all other edges */
    for j in 0..pointn {
        let jp1 = (j + 1) % pointn;
        if !(j == i || jp1 == i || j == ip2 || jp1 == ip2)
            && intersects(pi, pip2, indexer(j), indexer(jp1))
        {
            return false;
        }
    }
    true
}
