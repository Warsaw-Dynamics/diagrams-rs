/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, common/emit.c: the lines, arrows and labels of an edge.

use super::corners;
use super::taper::{HalfWidth, taper};
use super::{Anchor, DEFAULT_COLOR, Scope, begin_anchor, end_anchor};
use crate::arrows::arrow_gen;
use crate::graph::{atof, mapbool};
use crate::model::*;
use crate::route::dotneato_closest;
use crate::shapes::draw::{Drawing, Fill, is_zero, parse_segs, parse_style};
use crate::shapes::geom::pointf;
use crate::shapes::utils::{bezier, late_double, late_nnstring, late_string};
use crate::shapes::{Attrs, attrs_of};

const EPSILON: f64 = 0.0001;
/// Distance between the lines of an edge with several colours.
const SEP: f64 = 2.0;

struct EdgePen<'a> {
    attrs: &'a dyn Attrs,
    styles: Vec<String>,
    arrowsize: f64,
    penwidth: f64,
}

/// Sets the style of the line and gives its items.
pub(crate) fn set_line(job: &mut Drawing, attrs: &dyn Attrs) -> Vec<String> {
    let styles = parse_style(&late_string(attrs, "style", "")).unwrap_or_default();
    if !styles.is_empty() {
        job.set_style(styles.clone());
    }
    if !late_string(attrs, "penwidth", "").is_empty() {
        job.set_penwidth(late_double(attrs, "penwidth", 1.0, 0.0));
    }
    styles
}

pub(super) fn emit(job: &mut Drawing, scope: Scope, e: EdgeId) {
    let info = &scope.gv[e];
    let attrs = &attrs_of(scope.gv, e);
    let anchor_of = |urls: &[&str], tooltips: &[&str], targets: &[&str]| {
        scope.anchor(e, attrs, [urls, tooltips, targets])
    };
    let own = anchor_of(
        &["edgehref", "edgeURL", "href", "URL"],
        &["tooltip", "edgetooltip"],
        &["edgetarget", "target"],
    );
    begin_anchor(job, &own);
    if let Some(spl) = &info.spl {
        let styles = set_line(job, attrs);
        let pen = EdgePen {
            attrs,
            styles,
            arrowsize: late_double(attrs, "arrowsize", 1.0, 0.0),
            penwidth: job.penwidth(),
        };
        emit_line(job, scope, spl, &pen);
    }
    end_anchor(job, &own);

    let middle = anchor_of(
        &["labelhref", "labelURL", "href", "URL"],
        &["labeltooltip"],
        &["labeltarget", "target"],
    );
    let head = anchor_of(
        &["headhref", "headURL", "href", "URL"],
        &["headtooltip"],
        &["headtarget", "target"],
    );
    let tail = anchor_of(
        &["tailhref", "tailURL", "href", "URL"],
        &["tailtooltip"],
        &["tailtarget", "target"],
    );
    let line = info
        .spl
        .as_deref()
        .filter(|_| mapbool(late_string(attrs, "decorate", "false")));
    let labels = [
        (info.label, middle.clone(), line),
        (info.xlabel, middle, line),
        (info.head_label, head, None),
        (info.tail_label, tail, None),
    ];
    for (label, anchor, line) in labels {
        emit_edge_label(job, scope, e, (label, &anchor, line));
    }
}

fn emit_edge_label(
    job: &mut Drawing,
    scope: Scope,
    e: EdgeId,
    (label, anchor, line): (Option<LabelId>, &Anchor, Option<&Splines>),
) {
    let Some(l) = label.filter(|&l| scope.gv[l].set) else {
        return;
    };
    begin_anchor(job, anchor);
    scope.emit_text(e, job, l);
    if let Some(line) = line {
        emit_attachment(job, &scope.gv[l], line);
    }
    end_anchor(job, anchor);
}

/// `emit_attachment`: underlines the label and joins it to its edge.
pub(crate) fn emit_attachment(job: &mut Drawing, lp: &TextLabel, spl: &Splines) {
    if lp.text.trim().is_empty() {
        return;
    }
    let right = pointf(lp.pos.x + lp.dimen.x / 2.0, lp.pos.y - lp.dimen.y / 2.0);
    let left = pointf(right.x - lp.dimen.x, right.y);
    if let Ok(closest) = dotneato_closest(spl, lp.pos) {
        job.set_default_style();
        job.set_pencolor(&lp.fontcolor);
        job.polyline(&[right, left, closest]);
    }
}

fn emit_start_arrow(job: &mut Drawing, bz: &Bezier, pen: &EdgePen) {
    if let (true, Some(&first)) = (bz.sflag != 0, bz.list.first()) {
        arrow_gen(job, bz.sp, first, pen.arrowsize, pen.penwidth, bz.sflag);
    }
}

fn emit_end_arrow(job: &mut Drawing, bz: &Bezier, pen: &EdgePen) {
    if let (true, Some(&last)) = (bz.eflag != 0, bz.list.last()) {
        arrow_gen(job, bz.ep, last, pen.arrowsize, pen.penwidth, bz.eflag);
    }
}

/// The arrows set a style of their own; more pieces need that of the line.
fn restore_style(job: &mut Drawing, spl: &Splines, bz: &Bezier, pen: &EdgePen) {
    if spl.list.len() > 1 && (bz.sflag != 0 || bz.eflag != 0) && !pen.styles.is_empty() {
        job.set_style(pen.styles.clone());
    }
}

fn set_colors(job: &mut Drawing, color: &str) {
    job.set_pencolor(color);
    job.set_fillcolor(color);
}

/// `emit_edge_graphics`
fn emit_line(job: &mut Drawing, scope: Scope, spl: &Splines, pen: &EdgePen) {
    let mut color = late_string(pen.attrs, "color", "");
    let numc = color.matches(':').count();
    if numc > 0 && color.contains(';') {
        if emit_multicolor(job, spl, pen, &color) {
            return;
        }
        color = DEFAULT_COLOR.to_owned();
    }
    let fillcolor = late_nnstring(pen.attrs, "fillcolor", &color);
    if pen.styles.iter().any(|style| style == "tapered") {
        emit_tapered(job, scope, spl, (pen, &color, &fillcolor));
        return;
    }
    if numc > 0 {
        emit_parallel(job, spl, pen, (&color, numc));
        return;
    }
    let or_default = |color: &str| {
        if color.is_empty() {
            DEFAULT_COLOR.to_owned()
        } else {
            color.to_owned()
        }
    };
    job.set_pencolor(&or_default(&color));
    job.set_fillcolor(&or_default(&fillcolor));
    let radius = read_radius(scope, pen);
    for bz in &spl.list {
        match radius {
            Some(radius) => corners::emit_rounded(job, &bz.list, radius, &or_default(&color)),
            None => job.beziercurve(&bz.list, Fill::None),
        }
        emit_start_arrow(job, bz, pen);
        emit_end_arrow(job, bz, pen);
        restore_style(job, spl, bz, pen);
    }
}

/// How much to round the corners of an orthogonal edge.
fn read_radius(scope: Scope, pen: &EdgePen) -> Option<f64> {
    if scope
        .gv
        .agget(scope.g, "splines")
        .is_none_or(|splines| splines.as_str() != "ortho")
    {
        return None;
    }
    let text = late_string(pen.attrs, "radius", "");
    let radius = if text.is_empty() {
        let is_rounded = pen.styles.iter().any(|style| style == "rounded");
        if is_rounded {
            fmax(12.0, pen.penwidth * 8.0)
        } else {
            0.0
        }
    } else {
        atof(&text)
    };
    (radius > 0.0).then_some(radius)
}

/// `taperfun`
fn taper_function(scope: Scope, attrs: &dyn Attrs) -> HalfWidth {
    let forward: HalfWidth = |at, whole, width| (1.0 - at / whole) * width / 2.0;
    let none: HalfWidth = |_, _, width| width / 2.0;
    match late_string(attrs, "dir", "").as_str() {
        "forward" => forward,
        "back" => |at, whole, width| at / whole * width / 2.0,
        "both" => |at, whole, width| {
            let part = at / whole;
            if part <= 0.5 {
                part * width
            } else {
                (1.0 - part) * width
            }
        },
        "none" => none,
        _ if scope.gv.agisdirected(scope.g) => forward,
        _ => none,
    }
}

fn emit_tapered(
    job: &mut Drawing,
    scope: Scope,
    spl: &Splines,
    (pen, color, fillcolor): (&EdgePen, &str, &str),
) {
    let or_default = |color: &str| {
        if color.is_empty() {
            DEFAULT_COLOR.to_owned()
        } else {
            color.to_owned()
        }
    };
    let (color, fillcolor) = (or_default(color), or_default(fillcolor));
    let Some(bz) = spl.list.first() else { return };
    job.set_pencolor("transparent");
    job.set_fillcolor(&color);
    job.polygon(
        &taper(&bz.list, taper_function(scope, pen.attrs), pen.penwidth),
        Fill::Solid,
    );
    job.set_pencolor(&color);
    job.set_fillcolor(&fillcolor);
    emit_start_arrow(job, bz, pen);
    emit_end_arrow(job, bz, pen);
}

/// `computeoffset_p`: a vector of length d, perpendicular to the line from p to q.
fn offset_p(p: Pointf, q: Pointf, d: f64) -> Pointf {
    let (x, y) = (p.x - q.x, p.y - q.y);
    // keep d finite as line length approaches 0
    let d = d / (x * x + y * y + EPSILON).sqrt();
    pointf(y * d, -x * d)
}

/// `computeoffset_qr`: a vector of length d, perpendicular to the curve at q and r.
fn offset_qr([p, q, r, s]: [Pointf; 4], d: f64) -> Pointf {
    let (mut x, mut y) = (q.x - r.x, q.y - r.y);
    let mut len = x.hypot(y);
    if len < EPSILON {
        // control points are on top of each other: use slope between endpoints instead
        (x, y) = (p.x - s.x, p.y - s.y);
        len = (x * x + y * y + EPSILON).sqrt();
    }
    let d = d / len;
    pointf(y * d, -x * d)
}

/// How far each point moves from one line to the next.
fn find_offsets(points: &[Pointf]) -> Vec<Pointf> {
    let Some((&first, rest)) = points.split_first() else {
        return Vec::new();
    };
    let mut offsets = Vec::with_capacity(points.len());
    let mut pf3 = first;
    let mut before = None;
    for &[pf1, pf2, end] in rest.as_chunks::<3>().0 {
        let pf0 = pf3;
        pf3 = end;
        offsets.push(offset_p(before.unwrap_or(pf0), pf1, SEP));
        let middle = offset_qr([pf0, pf1, pf2, pf3], SEP);
        offsets.extend([middle, middle]);
        before = Some(pf2);
    }
    offsets.push(offset_p(before.unwrap_or_default(), pf3, SEP));
    offsets
}

/// A line for each colour, side by side.
fn emit_parallel(job: &mut Drawing, spl: &Splines, pen: &EdgePen, (color, numc): (&str, usize)) {
    let numc2 = (2.0 + numc as f64) / 2.0;
    let offsets: Vec<Vec<Pointf>> = spl.list.iter().map(|bz| find_offsets(&bz.list)).collect();
    let outermost = |(bz, offsets): (&Bezier, &Vec<Pointf>)| -> Vec<Pointf> {
        bz.list
            .iter()
            .zip(offsets)
            .map(|(p, o)| pointf(p.x - numc2 * o.x, p.y - numc2 * o.y))
            .collect()
    };
    let mut lines: Vec<Vec<Pointf>> = spl.list.iter().zip(&offsets).map(outermost).collect();
    let mut colors = color.split(':').filter(|color| !color.is_empty());
    let head = colors.next().unwrap_or(color);
    let tail = colors.next().unwrap_or(head);
    for color in color.split(':').filter(|color| !color.is_empty()) {
        set_colors(job, color);
        for (line, offsets) in lines.iter_mut().zip(&offsets) {
            for (p, o) in line.iter_mut().zip(offsets) {
                *p = pointf(p.x + o.x, p.y + o.y);
            }
            job.beziercurve(line, Fill::None);
        }
    }
    let Some(bz) = spl.list.last() else { return };
    if bz.sflag != 0 {
        set_colors(job, tail);
        emit_start_arrow(job, bz, pen);
    }
    if bz.eflag != 0 {
        set_colors(job, head);
        emit_end_arrow(job, bz, pen);
    }
}

/// `splitBSpline`: the curves before and after the fraction t of their length.
fn split_bspline(points: &[Pointf], t: f64) -> (Vec<Pointf>, Vec<Pointf>) {
    let count = points.len().saturating_sub(1) / 3;
    let piece = |i: usize| points.get(3 * i..).and_then(|rest| rest.first_chunk::<4>());
    let dist = |p: Pointf, q: Pointf| (p.x - q.x).hypot(p.y - q.y);
    let (i, r) = if count == 1 {
        (0, t)
    } else {
        let length = |v: &[Pointf; 4]| dist(v[0], v[1]) + dist(v[1], v[2]) + dist(v[2], v[3]);
        let lengths: Vec<f64> = (0..count).filter_map(piece).map(length).collect();
        let len = t * lengths.iter().fold(0.0, |sum, length| sum + length);
        let mut sum = 0.0;
        let mut at = 0;
        for (i, length) in lengths.iter().enumerate() {
            at = i;
            sum += length;
            if sum >= len {
                break;
            }
        }
        let last = lengths.get(at).copied().unwrap_or(1.0);
        (at, (len - (sum - last)) / last)
    };
    let Some(v) = piece(i) else {
        return (points.to_vec(), points.to_vec());
    };
    let (_, first, second) = bezier(v, r);
    let left = points[..3 * i].iter().chain(&first).copied().collect();
    let right = second.iter().chain(&points[3 * i + 4..]).copied().collect();
    (left, right)
}

/// Draws an edge as a sequence of colours. False when the text of the colours has errors.
fn emit_multicolor(job: &mut Drawing, spl: &Splines, pen: &EdgePen, colors: &str) -> bool {
    let Some(segs) = parse_segs(colors) else {
        return false;
    };
    let first_color = segs
        .first()
        .and_then(|seg| seg.color.as_deref())
        .unwrap_or(DEFAULT_COLOR);
    for bz in &spl.list {
        let mut left = 1.0;
        let mut rest: Option<Vec<Pointf>> = None;
        let mut end_color = DEFAULT_COLOR;
        for seg in &segs {
            let Some(color) = &seg.color else { break };
            if is_zero(seg.t) {
                continue;
            }
            job.set_pencolor(color);
            left -= seg.t;
            end_color = color;
            let (before, after) = match rest {
                None => split_bspline(&bz.list, seg.t),
                Some(rest) if is_zero(left) => {
                    job.beziercurve(&rest, Fill::None);
                    break;
                }
                Some(rest) => split_bspline(&rest, seg.t / (left + seg.t)),
            };
            job.beziercurve(&before, Fill::None);
            rest = Some(after);
            if is_zero(left) {
                break;
            }
        }
        if bz.sflag != 0 {
            set_colors(job, first_color);
            emit_start_arrow(job, bz, pen);
        }
        if bz.eflag != 0 {
            set_colors(job, end_color);
            emit_end_arrow(job, bz, pen);
        }
        restore_style(job, spl, bz, pen);
    }
    true
}
