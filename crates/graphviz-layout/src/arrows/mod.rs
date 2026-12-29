/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, common/arrows.c..
#![allow(clippy::too_many_arguments)] // functions keep the parameters of the original

use std::f64::consts::PI;

use crate::graph::Gv;
use crate::model::{Bezier, EdgeId};
use crate::shapes::attrs_of;
use crate::shapes::draw::{Drawing, Fill};
use crate::shapes::geom::{Boxf, Pointf, add_pointf, dist, fmax, fmin, pointf, scale, sub_pointf};
use crate::shapes::utils::{Attrs, agget, bezier, bezier_clip, late_double};

const ARROW_LENGTH: f64 = 10.0;
const EPSILON: f64 = 0.0001;

/// Each arrow takes 8 bits of the flags.
const NUMB_OF_ARROW_HEADS: u32 = 4;
const BITS_PER_ARROW: u32 = 8;
const ARROW_MASK: u32 = (1 << BITS_PER_ARROW) - 1;
const BITS_PER_ARROW_TYPE: u32 = 4;
const TYPE_MASK: u32 = (1 << BITS_PER_ARROW_TYPE) - 1;

pub const ARR_NONE: u32 = 0;
const ARR_TYPE_NONE: u32 = ARR_NONE;
const ARR_TYPE_NORM: u32 = 1;
const ARR_TYPE_CROW: u32 = 2;
const ARR_TYPE_TEE: u32 = 3;
const ARR_TYPE_BOX: u32 = 4;
const ARR_TYPE_DIAMOND: u32 = 5;
const ARR_TYPE_DOT: u32 = 6;
const ARR_TYPE_CURVE: u32 = 7;
const ARR_TYPE_GAP: u32 = 8;

const ARR_MOD_OPEN: u32 = 1 << BITS_PER_ARROW_TYPE;
const ARR_MOD_INV: u32 = 1 << (BITS_PER_ARROW_TYPE + 1);
const ARR_MOD_LEFT: u32 = 1 << (BITS_PER_ARROW_TYPE + 2);
const ARR_MOD_RIGHT: u32 = 1 << (BITS_PER_ARROW_TYPE + 3);

type ArrowName = (&'static [u8], u32);

/// Checked before the other names, or "invempty" would be "inv" and "empty".
const ARROW_SYNONYMS: &[ArrowName] = &[(b"invempty", ARR_TYPE_NORM | ARR_MOD_INV | ARR_MOD_OPEN)];

const ARROW_MODS: &[ArrowName] = &[
    (b"o", ARR_MOD_OPEN),
    (b"r", ARR_MOD_RIGHT),
    (b"l", ARR_MOD_LEFT),
    // deprecated: for "ediamond" and "halfopen"
    (b"e", ARR_MOD_OPEN),
    (b"half", ARR_MOD_LEFT),
];

const ARROW_NAMES: &[ArrowName] = &[
    (b"normal", ARR_TYPE_NORM),
    (b"crow", ARR_TYPE_CROW),
    (b"tee", ARR_TYPE_TEE),
    (b"box", ARR_TYPE_BOX),
    (b"diamond", ARR_TYPE_DIAMOND),
    (b"dot", ARR_TYPE_DOT),
    (b"none", ARR_TYPE_GAP),
    (b"inv", ARR_TYPE_NORM | ARR_MOD_INV),
    (b"vee", ARR_TYPE_CROW | ARR_MOD_INV),
    // "open" and "empty" without the letter that is a modifier
    (b"pen", ARR_TYPE_CROW | ARR_MOD_INV),
    (b"mpty", ARR_TYPE_NORM),
    (b"curve", ARR_TYPE_CURVE),
    (b"icurve", ARR_TYPE_CURVE | ARR_MOD_INV),
];

fn arrow_match_name_frag<'a>(name: &'a [u8], names: &[ArrowName], flag: &mut u32) -> &'a [u8] {
    for (arrowname, value) in names {
        if let Some(rest) = name.strip_prefix(*arrowname) {
            *flag |= value;
            return rest;
        }
    }
    name
}

fn arrow_match_shape(name: &[u8]) -> (&[u8], u32) {
    let mut f = ARR_TYPE_NONE;
    let mut rest = arrow_match_name_frag(name, ARROW_SYNONYMS, &mut f);
    if rest.len() == name.len() {
        loop {
            let next = rest;
            rest = arrow_match_name_frag(next, ARROW_MODS, &mut f);
            if next.len() == rest.len() {
                break;
            }
        }
        rest = arrow_match_name_frag(rest, ARROW_NAMES, &mut f);
    }
    if f != 0 && f & TYPE_MASK == 0 {
        f |= ARR_TYPE_NORM;
    }
    (rest, f)
}

/// The part of the name of an arrow, or of several in a row, from the first unknown one.
pub(crate) fn find_unknown_arrow(name: &[u8]) -> Option<&[u8]> {
    let mut rest = name;
    for _ in 0..NUMB_OF_ARROW_HEADS {
        if rest.is_empty() {
            return None;
        }
        let (next, flag) = arrow_match_shape(rest);
        if flag == ARR_TYPE_NONE {
            return Some(rest);
        }
        rest = next;
    }
    None
}

fn arrow_match_name(name: &[u8]) -> u32 {
    let mut flag = 0;
    let mut rest = name;
    let mut i = 0;
    while i < NUMB_OF_ARROW_HEADS && !rest.is_empty() {
        let mut f;
        (rest, f) = arrow_match_shape(rest);
        if f == ARR_TYPE_NONE {
            // an unknown type and what follows it are ignored
            return flag;
        }
        if f == ARR_TYPE_GAP && (i == NUMB_OF_ARROW_HEADS - 1 || (i == 0 && rest.is_empty())) {
            f = ARR_TYPE_NONE;
        }
        if f != ARR_TYPE_NONE {
            flag |= f << (i * BITS_PER_ARROW);
            i += 1;
        }
    }
    flag
}

/// The flags of the arrows at the tail and at the head of an edge.
pub(crate) fn arrow_flags(gv: &Gv, e: EdgeId) -> (u32, u32) {
    let root = gv.edge_root(e);
    let own_flags = |e: EdgeId| read_arrow_flags(gv.agisdirected(root), &attrs_of(gv, e));
    let (sflag, eflag) = own_flags(e);
    let opposing = Some(e)
        .filter(|&e| gv[e].conc_opp_flag)
        .and_then(|e| gv.agfindedge(root, gv.aghead(e), gv.agtail(e)));
    let Some(opposing) = opposing else {
        return (sflag, eflag);
    };
    // the opposing edge is drawn as one with this edge
    let (s0, e0) = own_flags(opposing);
    (sflag | e0, eflag | s0)
}

fn read_arrow_flags(directed: bool, attrs: &dyn Attrs) -> (u32, u32) {
    let nonempty = |name: &str| agget(attrs, name).filter(|value| !value.is_empty());
    let default_eflag = if directed {
        ARR_TYPE_NORM
    } else {
        ARR_TYPE_NONE
    };
    let (mut sflag, mut eflag) = match nonempty("dir") {
        Some(b"forward") => (ARR_TYPE_NONE, ARR_TYPE_NORM),
        Some(b"back") => (ARR_TYPE_NORM, ARR_TYPE_NONE),
        Some(b"both") => (ARR_TYPE_NORM, ARR_TYPE_NORM),
        Some(b"none") => (ARR_TYPE_NONE, ARR_TYPE_NONE),
        _ => (ARR_TYPE_NONE, default_eflag),
    };
    if let Some(name) = nonempty("arrowhead").filter(|_| eflag == ARR_TYPE_NORM) {
        eflag = arrow_match_name(name);
    }
    if let Some(name) = nonempty("arrowtail").filter(|_| sflag == ARR_TYPE_NORM) {
        sflag = arrow_match_name(name);
    }
    (sflag, eflag)
}

/// "lenfact": the length of an arrow type relative to the standard arrow.
fn length_factor(arrow_type: u32) -> Option<f64> {
    match arrow_type {
        ARR_TYPE_NORM | ARR_TYPE_CROW | ARR_TYPE_BOX | ARR_TYPE_CURVE => Some(1.0),
        ARR_TYPE_TEE | ARR_TYPE_GAP => Some(0.5),
        ARR_TYPE_DIAMOND => Some(1.2),
        ARR_TYPE_DOT => Some(0.8),
        _ => None,
    }
}

/// How far the arrows with these flags reach along the edge.
pub(crate) fn arrow_length(gv: &Gv, e: EdgeId, flag: u32) -> f64 {
    let attrs = &attrs_of(gv, e);
    let penwidth = late_double(attrs, "penwidth", 1.0, 0.0);
    let arrowsize = late_double(attrs, "arrowsize", 1.0, 0.0);
    if arrowsize == 0.0 {
        return 0.0;
    }
    let mut length = 0.0;
    for i in 0..NUMB_OF_ARROW_HEADS {
        let arrow_flag = (flag >> (i * BITS_PER_ARROW)) & ARROW_MASK;
        let arrow_type = arrow_flag & TYPE_MASK;
        if let Some(lenfact) = length_factor(arrow_type) {
            length += match arrow_type {
                ARR_TYPE_NORM => arrow_length_normal(lenfact, arrowsize, penwidth, arrow_flag),
                ARR_TYPE_CROW => arrow_length_crow(lenfact, arrowsize, penwidth, arrow_flag),
                ARR_TYPE_TEE => arrow_length_tee(lenfact, arrowsize, penwidth),
                ARR_TYPE_BOX | ARR_TYPE_CURVE => {
                    lenfact * arrowsize * ARROW_LENGTH + penwidth / 2.0
                }
                ARR_TYPE_DIAMOND => arrow_length_diamond(lenfact, arrowsize, penwidth, arrow_flag),
                ARR_TYPE_DOT => lenfact * arrowsize * ARROW_LENGTH + penwidth,
                _ => lenfact * arrowsize * ARROW_LENGTH,
            };
        }
    }
    length
}

/// "arrowEndClip": shortens the spline at its end by the length of the arrow. Returns the start of the last curve.
pub(crate) fn arrow_end_clip(
    gv: &Gv,
    e: EdgeId,
    ps: &mut [Pointf],
    startp: usize,
    mut endp: usize,
    spl: &mut Bezier,
    eflag: u32,
) -> usize {
    let elen = arrow_length(gv, e, eflag);
    spl.eflag = eflag;
    spl.ep = ps[endp + 3];
    if endp > startp && dist(ps[endp], ps[endp + 3]) < elen {
        endp -= 3;
    }
    // the end point must start inside
    let mut sp = [spl.ep, ps[endp + 2], ps[endp + 1], ps[endp]];
    if elen > 0.0 {
        let ep = spl.ep;
        bezier_clip(&mut |p| dist(p, ep) <= elen, &mut sp, true);
    }
    sp.reverse();
    ps[endp..endp + 4].copy_from_slice(&sp);
    endp
}

/// "arrowStartClip": shortens the spline at its start by the length of the arrow. Returns the start of the first curve.
pub(crate) fn arrow_start_clip(
    gv: &Gv,
    e: EdgeId,
    ps: &mut [Pointf],
    mut startp: usize,
    endp: usize,
    spl: &mut Bezier,
    sflag: u32,
) -> usize {
    let slen = arrow_length(gv, e, sflag);
    spl.sflag = sflag;
    spl.sp = ps[startp];
    if endp > startp && dist(ps[startp], ps[startp + 3]) < slen {
        startp += 3;
    }
    // the end point must start inside
    let mut sp = [ps[startp + 3], ps[startp + 2], ps[startp + 1], spl.sp];
    if slen > 0.0 {
        let start = spl.sp;
        bezier_clip(&mut |p| dist(p, start) <= slen, &mut sp, false);
    }
    sp.reverse();
    ps[startp..startp + 4].copy_from_slice(&sp);
    startp
}

/// The point at this distance from "from" towards "to", on a horizontal or vertical segment.
fn step_along(from: Pointf, to: Pointf, length: f64) -> Pointf {
    let step = |a: f64, b: f64| if a < b { a + length } else { a - length };
    if from.y == to.y {
        pointf(step(from.x, to.x), from.y)
    } else {
        pointf(from.x, step(from.y, to.y))
    }
}

/// "step_along" from the end of the segment back. Separate from it, as the original decides ties the other way.
fn step_back(from: Pointf, to: Pointf, length: f64) -> Pointf {
    let step = |a: f64, b: f64| if a < b { b - length } else { b + length };
    if from.y == to.y {
        pointf(step(from.x, to.x), from.y)
    } else {
        pointf(from.x, step(from.y, to.y))
    }
}

/// "arrowOrthoClip": shortens an orthogonal spline for its arrows, which shrink if the segment is too short.
pub(crate) fn arrow_ortho_clip(
    gv: &Gv,
    e: EdgeId,
    ps: &mut [Pointf],
    startp: usize,
    endp: usize,
    spl: &mut Bezier,
    sflag: u32,
    eflag: u32,
) {
    if sflag != 0 && eflag != 0 && endp == startp {
        // two arrows on one segment
        let p = ps[endp];
        let q = ps[endp + 3];
        let mut tlen = arrow_length(gv, e, sflag);
        let mut hlen = arrow_length(gv, e, eflag);
        let d = dist(p, q);
        if hlen + tlen >= d {
            hlen = d / 3.0;
            tlen = hlen;
        }
        let s = step_along(p, q, tlen);
        let t = step_back(p, q, hlen);
        ps[endp..endp + 4].copy_from_slice(&[s, s, t, t]);
        spl.sflag = sflag;
        spl.sp = p;
        spl.eflag = eflag;
        spl.ep = q;
        return;
    }
    // an arrow that is too long
    let shorten = |length: f64, d: f64| {
        let maxd = 0.9 * d;
        if length >= maxd { maxd } else { length }
    };
    if eflag != 0 {
        let p = ps[endp];
        let q = ps[endp + 3];
        let hlen = shorten(arrow_length(gv, e, eflag), dist(p, q));
        let r = step_back(p, q, hlen);
        ps[endp + 1] = p;
        ps[endp + 2] = r;
        ps[endp + 3] = r;
        spl.eflag = eflag;
        spl.ep = q;
    }
    if sflag != 0 {
        let p = ps[startp];
        let q = ps[startp + 3];
        let tlen = shorten(arrow_length(gv, e, sflag), dist(p, q));
        let r = step_along(p, q, tlen);
        ps[startp] = r;
        ps[startp + 1] = r;
        ps[startp + 2] = q;
        spl.sflag = sflag;
        spl.sp = p;
    }
}

fn signed_acos(cos: f64, dy: f64) -> f64 {
    if dy > 0.0 { cos.acos() } else { -cos.acos() }
}

/// The corner of a stroked line: the tip, and the outer corners left and right of it.
///
/// See https://www.w3.org/TR/SVG2/painting.html#TermLineJoinShape for the terms.
fn miter_shape(base_left: Pointf, p: Pointf, base_right: Pointf, penwidth: f64) -> [Pointf; 3] {
    if base_left == p || base_right == p {
        // the stroke is a point, which SVG renderers do not extend
        return [p; 3];
    }
    let dx_a = p.x - base_left.x;
    let dy_a = p.y - base_left.y;
    let hypot_a = dx_a.hypot(dy_a);
    let cos_alpha = dx_a / hypot_a;
    let sin_alpha = dy_a / hypot_a;
    let alpha = signed_acos(cos_alpha, dy_a);
    let p1 = pointf(
        p.x - penwidth / 2.0 * sin_alpha,
        p.y + penwidth / 2.0 * cos_alpha,
    );

    let dx_b = base_right.x - p.x;
    let dy_b = base_right.y - p.y;
    let hypot_b = dx_b.hypot(dy_b);
    let cos_beta = dx_b / hypot_b;
    let beta = signed_acos(cos_beta, dy_b);

    // between the first segment and the second in the reverse direction
    let beta_rev = beta - PI;
    let turn = if beta_rev - alpha <= -PI {
        2.0 * PI
    } else {
        0.0
    };
    let theta = beta_rev - alpha + turn;

    const STROKE_MITERLIMIT: f64 = 4.0;
    let normalized_miter_length = 1.0 / (theta / 2.0).sin();

    let sin_beta_minus_pi = -(dy_b / hypot_b);
    let cos_beta_minus_pi = -cos_beta;
    let p2 = pointf(
        p.x + penwidth / 2.0 * sin_beta_minus_pi,
        p.y - penwidth / 2.0 * cos_beta_minus_pi,
    );
    if normalized_miter_length > STROKE_MITERLIMIT {
        // fall back to bevel
        return [pointf((p1.x + p2.x) / 2.0, (p1.y + p2.y) / 2.0), p1, p2];
    }
    let l = penwidth / 2.0 / (theta / 2.0).tan();
    [pointf(p1.x + l * cos_alpha, p1.y + l * sin_alpha), p1, p2]
}

/// The direction of an arrow.
#[derive(Clone, Copy)]
struct Direction {
    cos: f64,
    sin: f64,
}

impl Direction {
    fn new(p: Pointf) -> Self {
        Self {
            cos: p.x / p.x.hypot(p.y),
            sin: p.y / p.x.hypot(p.y),
        }
    }

    fn scaled(self, length: f64) -> Pointf {
        pointf(length * self.cos, length * self.sin)
    }

    /// Length along this direction, whose vector is "p", of the way from the tip to a corner of its stroke.
    fn project(self, p: Pointf, tip: Pointf, corner: Pointf) -> f64 {
        let phi = signed_acos(self.cos, p.y);
        let dx = corner.x - tip.x;
        let dy = corner.y - tip.y;
        let hypot = dx.hypot(dy);
        let alpha = signed_acos(dx / hypot, dy);
        let gamma = alpha - phi;
        hypot * gamma.cos()
    }
}

fn is_zero_vector(u: Pointf) -> bool {
    u.x == 0.0 && u.y == 0.0
}

fn negate(p: Pointf) -> Pointf {
    pointf(-p.x, -p.y)
}

/// The space that the pen takes at the tip of an arrow with the direction "u", zero for an arrow without length.
fn half_pen_delta(u: Pointf, penwidth: f64) -> Pointf {
    if is_zero_vector(u) {
        return Pointf::default();
    }
    Direction::new(negate(u)).scaled(penwidth / 2.0)
}

fn fill_unless_open(flag: u32) -> Fill {
    if flag & ARR_MOD_OPEN != 0 {
        Fill::None
    } else {
        Fill::Solid
    }
}

/// Where the next arrow starts, and the points of this one.
fn arrow_type_normal0(mut p: Pointf, u: Pointf, penwidth: f64, flag: u32) -> (Pointf, [Pointf; 5]) {
    let mut arrowwidth = 0.35;
    if penwidth > 4.0 {
        arrowwidth *= penwidth / 4.0;
    }
    let v = pointf(-u.y * arrowwidth, u.x * arrowwidth);
    let mut q = add_pointf(p, u);

    let origin = Pointf::default();
    let has = |modifier: u32| flag & modifier != 0;
    let normal_left = if has(ARR_MOD_RIGHT) {
        origin
    } else {
        negate(v)
    };
    let normal_right = if has(ARR_MOD_LEFT) { origin } else { v };
    let (base_left, base_right, tip) = if has(ARR_MOD_INV) {
        (normal_right, normal_left, u)
    } else {
        (normal_left, normal_right, negate(u))
    };

    let mut delta_base = origin;
    let mut delta_tip = origin;
    if !is_zero_vector(u) {
        let direction = Direction::new(tip);
        let [p3, p1, p2] = miter_shape(base_left, tip, base_right, penwidth);
        delta_tip = if has(ARR_MOD_LEFT) {
            direction.scaled(direction.project(tip, tip, p1))
        } else if has(ARR_MOD_RIGHT) {
            direction.scaled(direction.project(tip, tip, p2))
        } else {
            sub_pointf(p3, tip)
        };
        delta_base = direction.scaled(penwidth / 2.0);
    }

    if has(ARR_MOD_INV) {
        p = add_pointf(p, delta_base);
        q = add_pointf(q, delta_base);
        let a = [p, sub_pointf(p, v), q, add_pointf(p, v), p];
        (add_pointf(q, delta_tip), a)
    } else {
        p = sub_pointf(p, delta_tip);
        q = sub_pointf(q, delta_tip);
        let a = [q, sub_pointf(q, v), p, add_pointf(q, v), q];
        (sub_pointf(q, delta_base), a)
    }
}

fn arrow_type_normal(job: &mut Drawing, p: Pointf, u: Pointf, penwidth: f64, flag: u32) -> Pointf {
    let (q, a) = arrow_type_normal0(p, u, penwidth, flag);
    let first = if flag & ARR_MOD_LEFT != 0 {
        0
    } else if flag & ARR_MOD_RIGHT != 0 {
        2
    } else {
        1
    };
    job.polygon(&a[first..first + 3], fill_unless_open(flag));
    q
}

/// Where the next arrow starts, and the points of this one.
fn arrow_type_crow0(
    mut p: Pointf,
    u: Pointf,
    arrowsize: f64,
    penwidth: f64,
    flag: u32,
) -> (Pointf, [Pointf; 9]) {
    let has = |modifier: u32| flag & modifier != 0;
    let is_vee = has(ARR_MOD_INV);
    let mut arrowwidth = 0.45;
    if penwidth > 4.0 * arrowsize && is_vee {
        arrowwidth *= penwidth / (4.0 * arrowsize);
    }
    let mut shaftwidth = 0.0;
    if penwidth > 1.0 && is_vee {
        // the division cancels the arrowsize that is already in u
        shaftwidth = 0.05 * (penwidth - 1.0) / arrowsize;
    }
    let v = pointf(-u.y * arrowwidth, u.x * arrowwidth);
    let w = pointf(-u.y * shaftwidth, u.x * shaftwidth);
    let mut q = add_pointf(p, u);
    let m = pointf(p.x + u.x * 0.5, p.y + u.y * 0.5);

    let origin = Pointf::default();
    let normal_left = if has(ARR_MOD_RIGHT) { origin } else { v };
    let normal_right = if has(ARR_MOD_LEFT) { origin } else { negate(v) };
    let (base_left, base_right, tip) = if is_vee {
        (normal_right, normal_left, negate(u))
    } else {
        (normal_left, normal_right, u)
    };

    let mut delta_base = origin;
    let mut delta_tip = origin;
    if !is_zero_vector(u) {
        let direction = Direction::new(tip);
        let [p3, p1, p2] = miter_shape(base_left, tip, base_right, penwidth);
        delta_tip = if (has(ARR_MOD_LEFT) && is_vee) || (has(ARR_MOD_RIGHT) && !is_vee) {
            direction.scaled(direction.project(tip, tip, p2))
        } else if has(ARR_MOD_LEFT) || has(ARR_MOD_RIGHT) {
            direction.scaled(direction.project(tip, tip, p1))
        } else {
            sub_pointf(p3, tip)
        };
        delta_base = if is_vee {
            direction.scaled(penwidth / 2.0)
        } else {
            // both toes extend by the same amount, so the right one stands for both
            let toe_base_left = add_pointf(sub_pointf(m, q), w);
            let toe_tip = sub_pointf(v, u);
            let [_, toe_p1, _] = miter_shape(toe_base_left, toe_tip, origin, penwidth);
            direction.scaled(-direction.project(tip, toe_tip, toe_p1))
        };
    }

    if is_vee {
        p = sub_pointf(p, delta_tip);
        q = sub_pointf(q, delta_tip);
        let a = [
            p,
            sub_pointf(q, v),
            sub_pointf(m, w),
            sub_pointf(q, w),
            q,
            add_pointf(q, w),
            add_pointf(m, w),
            add_pointf(q, v),
            p,
        ];
        (sub_pointf(q, delta_base), a)
    } else {
        p = add_pointf(p, delta_base);
        q = add_pointf(q, delta_base);
        let toe = add_pointf(p, delta_base);
        let a = [
            q,
            sub_pointf(p, v),
            sub_pointf(m, w),
            toe,
            toe,
            toe,
            add_pointf(m, w),
            add_pointf(p, v),
            q,
        ];
        (add_pointf(q, delta_tip), a)
    }
}

fn arrow_type_crow(
    job: &mut Drawing,
    p: Pointf,
    u: Pointf,
    arrowsize: f64,
    penwidth: f64,
    flag: u32,
) -> Pointf {
    let (q, a) = arrow_type_crow0(p, u, arrowsize, penwidth, flag);
    let points = if flag & ARR_MOD_LEFT != 0 {
        &a[..5]
    } else if flag & ARR_MOD_RIGHT != 0 {
        &a[4..]
    } else {
        &a[..8]
    };
    job.polygon(points, Fill::Solid);
    q
}

fn arrow_type_gap(job: &mut Drawing, p: Pointf, u: Pointf) -> Pointf {
    let q = add_pointf(p, u);
    job.polyline(&[p, q]);
    q
}

/// The corners of a "tee" or "box" between m and n, or of its left or right half.
fn bar(m: Pointf, n: Pointf, v: Pointf, flag: u32) -> [Pointf; 4] {
    let mut a = [
        add_pointf(m, v),
        sub_pointf(m, v),
        sub_pointf(n, v),
        add_pointf(n, v),
    ];
    if flag & ARR_MOD_LEFT != 0 {
        a[0] = m;
        a[3] = n;
    } else if flag & ARR_MOD_RIGHT != 0 {
        a[1] = m;
        a[2] = n;
    }
    a
}

fn arrow_type_tee(job: &mut Drawing, mut p: Pointf, u: Pointf, penwidth: f64, flag: u32) -> Pointf {
    let v = pointf(-u.y, u.x);
    let mut q = add_pointf(p, u);
    let mut m = pointf(p.x + u.x * 0.2, p.y + u.y * 0.2);
    let mut n = pointf(p.x + u.x * 0.6, p.y + u.y * 0.6);

    let length = u.x.hypot(u.y);
    let polygon_extend_over_polyline = penwidth / 2.0 - 0.2 * length;
    if length > 0.0 && polygon_extend_over_polyline > 0.0 {
        // move the arrow backwards to not overlap the node
        let delta = Direction::new(negate(u)).scaled(polygon_extend_over_polyline);
        p = sub_pointf(p, delta);
        m = sub_pointf(m, delta);
        n = sub_pointf(n, delta);
        q = sub_pointf(q, delta);
    }
    job.polygon(&bar(m, n, v, flag), Fill::Solid);
    job.polyline(&[p, q]);
    q
}

fn arrow_type_box(job: &mut Drawing, p: Pointf, u: Pointf, penwidth: f64, flag: u32) -> Pointf {
    let v = pointf(-u.y * 0.4, u.x * 0.4);
    let delta = half_pen_delta(u, penwidth);
    let m = sub_pointf(pointf(p.x + u.x * 0.8, p.y + u.y * 0.8), delta);
    let q = sub_pointf(add_pointf(p, u), delta);
    let p = sub_pointf(p, delta);
    job.polygon(&bar(p, m, v, flag), fill_unless_open(flag));
    job.polyline(&[m, q]);
    q
}

/// Where the next arrow starts, and the points of this one.
fn arrow_type_diamond0(p: Pointf, u: Pointf, penwidth: f64, flag: u32) -> (Pointf, [Pointf; 5]) {
    let v = pointf(-u.y / 3., u.x / 3.);
    let r = pointf(p.x + u.x / 2., p.y + u.y / 2.);
    let q = add_pointf(p, u);

    let origin = Pointf::default();
    let base_left = if flag & ARR_MOD_RIGHT != 0 {
        origin
    } else {
        sub_pointf(scale(-0.5, u), v)
    };
    let base_right = if flag & ARR_MOD_LEFT != 0 {
        origin
    } else {
        add_pointf(scale(-0.5, u), v)
    };
    let tip = scale(-1.0, u);
    let [p3, _, _] = miter_shape(base_left, tip, base_right, penwidth);
    let delta = sub_pointf(p3, tip);

    // move the arrow backwards to not overlap the node
    let p = sub_pointf(p, delta);
    let r = sub_pointf(r, delta);
    let q = sub_pointf(q, delta);
    let a = [q, add_pointf(r, v), p, sub_pointf(r, v), q];
    (sub_pointf(q, delta), a)
}

fn arrow_type_diamond(job: &mut Drawing, p: Pointf, u: Pointf, penwidth: f64, flag: u32) -> Pointf {
    let (q, a) = arrow_type_diamond0(p, u, penwidth, flag);
    let points = if flag & ARR_MOD_LEFT != 0 {
        &a[2..5]
    } else if flag & ARR_MOD_RIGHT != 0 {
        &a[..3]
    } else {
        &a[..4]
    };
    job.polygon(points, fill_unless_open(flag));
    q
}

fn arrow_type_dot(job: &mut Drawing, p: Pointf, u: Pointf, penwidth: f64, flag: u32) -> Pointf {
    let r = u.x.hypot(u.y) / 2.;
    let delta = half_pen_delta(u, penwidth);
    let p = sub_pointf(p, delta);
    let af = [
        pointf(p.x + u.x / 2. - r, p.y + u.y / 2. - r),
        pointf(p.x + u.x / 2. + r, p.y + u.y / 2. + r),
    ];
    job.ellipse(af, fill_unless_open(flag));
    sub_pointf(add_pointf(p, u), delta)
}

/// A semicircle as one curve that touches p in its middle.
fn arrow_type_curve(
    job: &mut Drawing,
    mut p: Pointf,
    u: Pointf,
    penwidth: f64,
    flag: u32,
) -> Pointf {
    let arrowwidth = if penwidth > 4.0 {
        0.5 * penwidth / 4.0
    } else {
        0.5
    };
    let start = p;
    if flag & ARR_MOD_INV == 0 {
        p = sub_pointf(p, half_pen_delta(u, penwidth));
    }
    let q = add_pointf(p, u);
    let v = pointf(-u.y * arrowwidth, u.x * arrowwidth);
    // the direction of u with the length of v
    let w = pointf(v.y, -v.x);

    let first = pointf(p.x + v.x + w.x, p.y + v.y + w.y);
    let last = pointf(p.x - v.x + w.x, p.y - v.y + w.y);
    let mut af = if flag & ARR_MOD_INV != 0 {
        [
            first,
            pointf(
                p.x + 0.95 * v.x + w.x + w.x * 4.0 / 3.0,
                first.y + w.y * 4.0 / 3.0,
            ),
            pointf(
                p.x - 0.95 * v.x + w.x + w.x * 4.0 / 3.0,
                last.y + w.y * 4.0 / 3.0,
            ),
            last,
        ]
    } else {
        [
            first,
            pointf(
                p.x + 0.95 * v.x + w.x - w.x * 4.0 / 3.0,
                first.y - w.y * 4.0 / 3.0,
            ),
            pointf(
                p.x - 0.95 * v.x + w.x - w.x * 4.0 / 3.0,
                last.y - w.y * 4.0 / 3.0,
            ),
            last,
        ]
    };
    job.polyline(&[start, q]);
    let (_, left, right) = bezier(&af, 0.5);
    if flag & ARR_MOD_LEFT != 0 {
        af = right;
    } else if flag & ARR_MOD_RIGHT != 0 {
        af = left;
    }
    job.beziercurve(&af, Fill::None);
    q
}

fn arrow_gen_type(
    job: &mut Drawing,
    p: Pointf,
    mut u: Pointf,
    arrowsize: f64,
    penwidth: f64,
    flag: u32,
) -> Pointf {
    let arrow_type = flag & TYPE_MASK;
    let Some(lenfact) = length_factor(arrow_type) else {
        return p;
    };
    u.x *= lenfact * arrowsize;
    u.y *= lenfact * arrowsize;
    match arrow_type {
        ARR_TYPE_NORM => arrow_type_normal(job, p, u, penwidth, flag),
        ARR_TYPE_CROW => arrow_type_crow(job, p, u, arrowsize, penwidth, flag),
        ARR_TYPE_TEE => arrow_type_tee(job, p, u, penwidth, flag),
        ARR_TYPE_BOX => arrow_type_box(job, p, u, penwidth, flag),
        ARR_TYPE_DIAMOND => arrow_type_diamond(job, p, u, penwidth, flag),
        ARR_TYPE_DOT => arrow_type_dot(job, p, u, penwidth, flag),
        ARR_TYPE_CURVE => arrow_type_curve(job, p, u, penwidth, flag),
        _ => arrow_type_gap(job, p, u),
    }
}

/// The vector from p to u with this length. The EPSILONs keep it stable when u is close to p.
fn arrowhead_vector(p: Pointf, u: Pointf, length: f64) -> Pointf {
    let nudge = |x: f64| x + if x >= 0.0 { EPSILON } else { -EPSILON };
    let u = sub_pointf(u, p);
    let s = length / (u.x.hypot(u.y) + EPSILON);
    pointf(nudge(u.x) * s, nudge(u.y) * s)
}

/// The box around the standard arrow with its tip at p, on a line from u.
pub(crate) fn arrow_bb(p: Pointf, u: Pointf, arrowsize: f64) -> Boxf {
    let u = arrowhead_vector(p, u, ARROW_LENGTH * arrowsize);
    let (ux2, uy2) = (u.x / 2., u.y / 2.);
    let (ax, ay) = (p.x - uy2, p.y - ux2);
    let (bx, by) = (p.x + uy2, p.y + ux2);
    let (cx, cy) = (ax + u.x, ay + u.y);
    let (dx, dy) = (bx + u.x, by + u.y);
    Boxf {
        ll: pointf(
            fmin(ax, fmin(bx, fmin(cx, dx))),
            fmin(ay, fmin(by, fmin(cy, dy))),
        ),
        ur: pointf(
            fmax(ax, fmax(bx, fmax(cx, dx))),
            fmax(ay, fmax(by, fmax(cy, dy))),
        ),
    }
}

/// Draws the arrows with their tip at p, on a line from u.
pub(crate) fn arrow_gen(
    job: &mut Drawing,
    mut p: Pointf,
    u: Pointf,
    arrowsize: f64,
    penwidth: f64,
    flag: u32,
) {
    // dots and dashes are for the line only
    job.set_default_style();
    job.set_penwidth(penwidth);
    let u = arrowhead_vector(p, u, ARROW_LENGTH);
    for i in 0..NUMB_OF_ARROW_HEADS {
        let f = (flag >> (i * BITS_PER_ARROW)) & ARROW_MASK;
        if f == ARR_TYPE_NONE {
            break;
        }
        p = arrow_gen_type(job, p, u, arrowsize, penwidth, f);
    }
}

fn arrow_length_normal(lenfact: f64, arrowsize: f64, penwidth: f64, flag: u32) -> f64 {
    let u = pointf(lenfact * arrowsize * ARROW_LENGTH, 0.0);
    let (q, a) = arrow_type_normal0(Pointf::default(), u, penwidth, flag);
    let [_, base1, tip, base2, _] = a;
    let full_length = q.x;
    let nominal_length = (base1.x - tip.x).abs();
    let nominal_base_width = base2.y - base1.y;
    // the full base width is proportional to the length
    let full_base_width = nominal_base_width * full_length / nominal_length;
    // a small overlap of edge and arrow avoids gaps between them
    let overlap = if flag & ARR_MOD_INV != 0 {
        // to where the tip is as wide as the pen
        full_length * penwidth / full_base_width
    } else {
        penwidth / 2.0
    };
    full_length - overlap
}

fn arrow_length_tee(lenfact: f64, arrowsize: f64, penwidth: f64) -> f64 {
    let nominal_length = lenfact * arrowsize * ARROW_LENGTH;
    let mut length = nominal_length;
    let extend_at_start = penwidth / 2.0 - (1.0 - 0.6) * nominal_length;
    if extend_at_start > 0.0 {
        length += extend_at_start;
    }
    let extend_at_end = penwidth / 2.0 - 0.2 * nominal_length;
    // the original checks the start here too, which looks like a mistake
    if extend_at_start > 0.0 {
        length += extend_at_end;
    }
    length
}

fn arrow_length_diamond(lenfact: f64, arrowsize: f64, penwidth: f64, flag: u32) -> f64 {
    let u = pointf(lenfact * arrowsize * ARROW_LENGTH, 0.0);
    let (q, a) = arrow_type_diamond0(Pointf::default(), u, penwidth, flag);
    // from the triangle between the corners left and right and the tip
    let [_, base2, tip, base1, _] = a;
    let full_length = q.x / 2.0;
    let nominal_length = (base1.x - tip.x).abs();
    let nominal_base_width = base2.y - base1.y;
    let full_base_width = nominal_base_width * full_length / nominal_length;
    let overlap_at_tip = full_length * penwidth / full_base_width;
    2.0 * full_length - overlap_at_tip
}

fn arrow_length_crow(lenfact: f64, arrowsize: f64, penwidth: f64, flag: u32) -> f64 {
    let u = pointf(lenfact * arrowsize * ARROW_LENGTH, 0.0);
    let (q, a) = arrow_type_crow0(Pointf::default(), u, arrowsize, penwidth, flag);
    let [tip, base1, _, shaft1, _, _, _, base2, _] = a;
    let full_length = q.x;
    let full_length_without_shaft = full_length - (base1.x - shaft1.x);
    let nominal_length = (base1.x - tip.x).abs();
    let nominal_base_width = base2.y - base1.y;
    let full_base_width = nominal_base_width * full_length_without_shaft / nominal_length;
    let overlap = if flag & ARR_MOD_INV != 0 {
        penwidth / 2.0
    } else {
        full_length_without_shaft * penwidth / full_base_width
    };
    full_length - overlap
}

#[cfg(test)]
mod tests;
