/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, common/geom.h, geomprocs.h, geom.c, arith.h.

pub use crate::model::{Boxf, Pointf};
pub(crate) use crate::model::{
    c_int as to_int, c_max as max_macro, c_min as min_macro, fmax, fmin, inch2ps, ps2inch,
    round_int as round,
};

pub const POINTS_PER_INCH: f64 = 72.0;

pub const fn pointf(x: f64, y: f64) -> Pointf {
    Pointf { x, y }
}

pub(crate) fn sqr(a: f64) -> f64 {
    a * a
}

/// Bitwise, so -0.0 is not zero.
pub(crate) fn is_exactly_zero(v: f64) -> bool {
    v.to_bits() == 0
}

pub(crate) fn is_exactly_equal(a: f64, b: f64) -> bool {
    a.to_bits() == b.to_bits()
}

pub(crate) fn between(a: f64, b: f64, c: f64) -> bool {
    a <= b && b <= c
}

pub(crate) fn inside(p: Pointf, b: Boxf) -> bool {
    between(b.ll.x, p.x, b.ur.x) && between(b.ll.y, p.y, b.ur.y)
}

pub(crate) fn dist2(p: Pointf, q: Pointf) -> f64 {
    sqr(p.x - q.x) + sqr(p.y - q.y)
}

pub(crate) fn dist(p: Pointf, q: Pointf) -> f64 {
    dist2(p, q).sqrt()
}

pub(crate) fn add_pointf(p: Pointf, q: Pointf) -> Pointf {
    pointf(p.x + q.x, p.y + q.y)
}

pub(crate) fn sub_pointf(p: Pointf, q: Pointf) -> Pointf {
    pointf(p.x - q.x, p.y - q.y)
}

pub(crate) fn mid_pointf(p: Pointf, q: Pointf) -> Pointf {
    pointf((p.x + q.x) / 2., (p.y + q.y) / 2.)
}

pub(crate) fn interpolate_pointf(t: f64, p: Pointf, q: Pointf) -> Pointf {
    pointf(p.x + t * (q.x - p.x), p.y + t * (q.y - p.y))
}

fn exch_xyf(p: Pointf) -> Pointf {
    pointf(p.y, p.x)
}

pub(crate) fn perp(p: Pointf) -> Pointf {
    pointf(-p.y, p.x)
}

pub(crate) fn scale(c: f64, p: Pointf) -> Pointf {
    pointf(c * p.x, c * p.y)
}

/// Rotates clockwise by 0, 90, 180 or 270 degrees; 180 and 270 mirror, as in the original.
pub(crate) fn cwrotatepf(p: Pointf, cwrot: i32) -> Pointf {
    match cwrot {
        90 => pointf(p.y, -p.x),
        180 => pointf(p.x, -p.y),
        270 => exch_xyf(p),
        _ => p,
    }
}

/// The inverse of "cwrotatepf".
pub(crate) fn ccwrotatepf(p: Pointf, ccwrot: i32) -> Pointf {
    match ccwrot {
        90 => perp(p),
        180 => pointf(p.x, -p.y),
        270 => exch_xyf(p),
        _ => p,
    }
}

pub(crate) fn flip_rec_boxf(b: Boxf, p: Pointf) -> Boxf {
    Boxf {
        ll: add_pointf(exch_xyf(b.ll), p),
        ur: add_pointf(exch_xyf(b.ur), p),
    }
}
