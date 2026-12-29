/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, common/shapes.c.: polygons, ellipses, points and stars.

use std::f64::consts::{PI, SQRT_2};

use super::corners::round_corners;
use super::draw::{Drawing, Fill, find_stop_color, parse_style};
use super::geom::{
    Boxf, Pointf, add_pointf, ccwrotatepf, fmax, fmin, inch2ps, inside, is_exactly_equal,
    is_exactly_zero, max_macro, min_macro, pointf, ps2inch, sqr,
};
use super::utils::{
    Attrs, agget, late_double, late_int, late_mapbool, late_nnstring, late_string, lossy, mapbool,
    scan_doubles,
};
use super::{
    BuiltInfo, GAP, InsideContext, NodeEnv, NodeShape, NodeView, P_PLAIN, PolygonDesc,
    VertexGenerator, find_polygon, image_attribute, pad, special,
};
use crate::label::emit_label;
use crate::model::{
    DEFAULT_COLOR, DEFAULT_FILL, MIN_NODEHEIGHT, MIN_NODEWIDTH, Polygon, PolygonStyle,
};

/// Default size of a point in inches.
const DEF_POINT: f64 = 0.05;
/// Smallest size of a point in inches, which gives the smallest radius that prints as more than 0.
const MIN_POINT: f64 = 0.0003;

/// Bounds against graphs that ask for more vertices than fit in memory; the original has none.
const MAX_SIDES: usize = 100_000;
const MAX_VERTICES: usize = 1_000_000;

fn quant(val: f64, q: f64) -> f64 {
    (val / q).ceil() * q
}

/// Whether both points are on the same side of the line.
fn same_side(p0: Pointf, p1: Pointf, l0: Pointf, l1: Pointf) -> bool {
    let a = -(l1.y - l0.y);
    let b = l1.x - l0.x;
    let c = a * l0.x + b * l0.y;
    let s0 = a * p0.x + b * p0.y - c >= 0.0;
    let s1 = a * p1.x + b * p1.y - c >= 0.0;
    s0 == s1
}

/// The larger of width and height in points, 0 when neither is given.
fn user_size(n: &dyn Attrs) -> f64 {
    let w = late_double(n, "width", 0.0, MIN_NODEWIDTH);
    let h = late_double(n, "height", 0.0, MIN_NODEHEIGHT);
    inch2ps(fmax(w, h))
}

fn is_box_polygon(sides: usize, orientation: f64, distortion: f64, skew: f64) -> bool {
    sides == 4
        && (orientation % 90.0).abs() < 0.5
        && is_exactly_zero(distortion)
        && is_exactly_zero(skew)
}

/// Number of polygons one around the other, with one at half the pen's width around the last if there is a pen.
fn count_outlines(peripheries: usize, penwidth: f64) -> usize {
    peripheries.max(1) + usize::from(peripheries >= 1 && penwidth > 0.0)
}

/// Adds the space around a label: the attribute "margin", or some.
fn add_margin(attrs: &dyn Attrs, mut dimen: Pointf, clamp: impl Fn(f64) -> f64) -> Pointf {
    match agget(attrs, "margin").map(scan_doubles) {
        Some((Some(marginx), marginy)) => {
            dimen.x += 2.0 * inch2ps(clamp(marginx));
            dimen.y += 2.0 * inch2ps(clamp(marginy.unwrap_or(marginx)));
            dimen
        }
        _ => pad(dimen),
    }
}

pub(super) fn add_record_margin(attrs: &dyn Attrs, dimen: Pointf) -> Pointf {
    add_margin(attrs, dimen, |margin| margin)
}

/// The size of the image of a node with some padding, 0 without one.
fn image_size(env: &NodeEnv, attrs: &dyn Attrs, node: &mut NodeShape) -> Pointf {
    let name = match agget(attrs, image_attribute(&node.shape)) {
        Some(name) if node.shape.usershape || !name.is_empty() => lossy(name),
        _ => return Pointf::default(),
    };
    let Some((x, y)) = env.label.usershape_size(&name) else {
        return Pointf::default();
    };
    node.has_images = true;
    pointf(f64::from(x) + 2.0, f64::from(y) + 2.0)
}

/// The numbers that the shape and the attributes of a node define together.
struct PolygonSettings {
    regular: bool,
    peripheries: usize,
    sides: usize,
    orientation: f64,
    distortion: f64,
    skew: f64,
}

fn read_settings(attrs: &dyn Attrs, desc: &PolygonDesc) -> PolygonSettings {
    let as_size = |value: i32| usize::try_from(value).unwrap_or(0);
    let as_int = |value: usize| i32::try_from(value).unwrap_or(i32::MAX);
    let mut settings = PolygonSettings {
        regular: desc.regular || late_mapbool(attrs, "regular"),
        peripheries: as_size(late_int(attrs, "peripheries", as_int(desc.peripheries), 0)),
        sides: desc.sides,
        orientation: desc.orientation + late_double(attrs, "orientation", 0.0, -360.0),
        distortion: desc.distortion,
        skew: desc.skew,
    };
    if settings.sides == 0 {
        settings.skew = late_double(attrs, "skew", 0.0, -100.0);
        settings.sides = as_size(late_int(attrs, "sides", 4, 0)).min(MAX_SIDES);
        settings.distortion = late_double(attrs, "distortion", 0.0, -100.0);
    }
    settings.peripheries = settings
        .peripheries
        .min(MAX_VERTICES / settings.sides.max(2));
    settings
}

pub(super) fn poly_init(
    env: &NodeEnv,
    attrs: &dyn Attrs,
    node: &mut NodeShape,
    desc: &PolygonDesc,
) {
    let is_plain = std::ptr::eq(desc, &P_PLAIN);
    let mut option = PolygonStyle::default();
    let PolygonSettings {
        regular,
        peripheries,
        mut sides,
        orientation,
        distortion,
        skew,
    } = read_settings(attrs, desc);

    let (mut width, mut height);
    if is_plain {
        width = 0.0;
        height = 0.0;
    } else if regular {
        let sz = user_size(attrs);
        width = if sz > 0.0 {
            sz
        } else {
            inch2ps(fmin(node.width, node.height))
        };
        height = width;
    } else {
        width = inch2ps(node.width);
        height = inch2ps(node.height);
    }

    let label_dimen = node.label.dimen;
    let mut dimen = label_dimen;
    if (dimen.x > 0.0 || dimen.y > 0.0) && !is_plain {
        dimen = add_margin(attrs, dimen, |margin| fmax(margin, 0.0));
    }
    let spacex = dimen.x - label_dimen.x;

    if env.quantum > 0.0 {
        let quantum = inch2ps(env.quantum);
        dimen.x = quant(dimen.x, quantum);
        dimen.y = quant(dimen.y, quantum);
    }

    let imagesize = image_size(env, attrs, node);
    let mut bb = pointf(fmax(dimen.x, imagesize.x), fmax(dimen.y, imagesize.y));

    // a distorted or skewed ellipse becomes a polygon with many sides
    if sides <= 2 && (!is_exactly_zero(distortion) || !is_exactly_zero(skew)) {
        sides = 120;
    }

    node.label.valign = match agget(attrs, "labelloc").and_then(|p| p.first()) {
        Some(&valign @ (b't' | b'b')) => valign,
        _ => b'c',
    };

    let is_box = is_box_polygon(sides, orientation, distortion, skew);
    if is_box {
        // the fit is exact
    } else if desc.generator == VertexGenerator::Star {
        bb = star_size(bb);
    } else if desc.generator == VertexGenerator::Cylinder {
        bb.y *= 1.375;
    } else {
        // the smallest ellipse around the label
        let temp = bb.y * SQRT_2;
        if height > temp && node.label.valign == b'c' {
            // with height to spare, pad only the width
            bb.x *= (1. / (1. - sqr(bb.y / height))).sqrt();
        } else {
            bb.x *= SQRT_2;
            bb.y = temp;
        }
        if sides > 2 {
            let temp = (PI / sides as f64).cos();
            bb.x /= temp;
            bb.y /= temp;
        }
    }

    // the smallest size that holds the label
    let min_bb = bb;

    let fixedsize = agget(attrs, "fixedsize").unwrap_or_default();
    if fixedsize == b"shape" {
        bb = pointf(width, height);
        option.fixedshape = true;
    } else if mapbool(fixedsize) {
        bb = pointf(width, height);
    } else {
        width = fmax(width, bb.x);
        height = fmax(height, bb.y);
        bb = pointf(width, height);
    }
    if regular {
        width = fmax(bb.x, bb.y);
        height = width;
        bb = pointf(width, width);
    }

    let nojustify = late_mapbool(attrs, "nojustify");
    node.label.space.x = if nojustify {
        dimen.x - spacex
    } else if is_box {
        fmax(dimen.x, bb.x) - spacex
    } else if dimen.y < bb.y {
        let temp = bb.x * (1.0 - sqr(dimen.y) / sqr(bb.y)).sqrt();
        fmax(dimen.x, temp) - spacex
    } else {
        dimen.x - spacex
    };
    if !option.fixedshape {
        let mut temp = bb.y - min_bb.y;
        if dimen.y < imagesize.y {
            temp += imagesize.y - dimen.y;
        }
        node.label.space.y = dimen.y + temp;
    }

    let penwidth = node.penwidth;
    let outp = count_outlines(peripheries, penwidth);
    let vertices;
    let outline_bb;
    if sides < 3 {
        sides = 2;
        let mut ellipses = ellipse_vertices(pointf(bb.x / 2., bb.y / 2.), peripheries, penwidth);
        if peripheries == 0 {
            // the original also counts an outline here, which replaces the only ellipse
            let half_pen = pointf(penwidth / 2., penwidth / 2.);
            let p = add_pointf(ellipses.outer, half_pen);
            ellipses.outline = p;
            ellipses.vertices = vec![pointf(-p.x, -p.y), p];
        }
        vertices = ellipses.vertices;
        if peripheries > 1 {
            bb = pointf(2. * ellipses.outer.x, 2. * ellipses.outer.y);
        }
        outline_bb = if outp > peripheries {
            pointf(2. * ellipses.outline.x, 2. * ellipses.outline.y)
        } else {
            bb
        };
    } else {
        let mut polygon = match desc.generator {
            VertexGenerator::Star => star_vertices(&mut bb),
            VertexGenerator::Cylinder => cylinder_vertices(bb),
            VertexGenerator::None => {
                polygon_vertices(sides, orientation, distortion, skew, bb, is_box)
            }
        };
        let half = match desc.generator {
            VertexGenerator::None => polygon.iter().fold(Pointf::default(), |max, p| {
                pointf(fmax(p.x.abs(), max.x), fmax(p.y.abs(), max.y))
            }),
            _ => pointf(bb.x / 2.0, bb.y / 2.0),
        };
        let (xmax, ymax) = (half.x * 2., half.y * 2.);
        bb = pointf(fmax(width, xmax), fmax(height, ymax));
        let (scalex, scaley) = (bb.x / xmax, bb.y / ymax);
        for p in &mut polygon {
            p.x *= scalex;
            p.y *= scaley;
        }
        (vertices, bb, outline_bb) = add_outlines(polygon, bb, peripheries, penwidth);
    }

    let to_inches = |size: Pointf| {
        if option.fixedshape {
            // the space for the label and the shape
            (
                ps2inch(fmax(dimen.x, size.x)),
                ps2inch(fmax(dimen.y, size.y)),
            )
        } else {
            (ps2inch(size.x), ps2inch(size.y))
        }
    };
    (node.width, node.height) = to_inches(bb);
    (node.outline_width, node.outline_height) = to_inches(outline_bb);
    node.info = BuiltInfo::Polygon(Polygon {
        regular,
        peripheries,
        sides,
        orientation,
        distortion,
        skew,
        option,
        vertices,
        desc: None,
    });
}

struct Ellipses {
    /// Opposite corners of the box of each ellipse.
    vertices: Vec<Pointf>,
    /// Radii of the last periphery.
    outer: Pointf,
    /// Radii with the pen's width.
    outline: Pointf,
}

fn ellipse_vertices(mut p: Pointf, peripheries: usize, penwidth: f64) -> Ellipses {
    let corners = |p: Pointf| [pointf(-p.x, -p.y), p];
    let mut vertices = corners(p).to_vec();
    for _ in 1..peripheries {
        p.x += GAP;
        p.y += GAP;
        vertices.extend(corners(p));
    }
    let outer = p;
    if peripheries >= 1 && penwidth > 0.0 {
        p.x += penwidth / 2.0;
        p.y += penwidth / 2.0;
        vertices.extend(corners(p));
    }
    Ellipses {
        vertices,
        outer,
        outline: p,
    }
}

fn polygon_vertices(
    sides: usize,
    orientation: f64,
    distortion: f64,
    skew: f64,
    bb: Pointf,
    is_box: bool,
) -> Vec<Pointf> {
    let sectorangle = 2. * PI / sides as f64;
    let sidelength = (sectorangle / 2.).sin();
    let skewdist = (distortion.abs() + skew.abs()).hypot(1.);
    let gdistortion = distortion * SQRT_2 / (sectorangle / 2.).cos();
    let gskew = skew / 2.;
    let mut angle = (sectorangle - PI) / 2.;
    let mut r = pointf(0.5 * angle.cos(), 0.5 * angle.sin());
    angle += (PI - sectorangle) / 2.;
    let mut vertices = Vec::with_capacity(sides);
    for _ in 0..sides {
        // next regular vertex
        angle += sectorangle;
        r.x += sidelength * angle.cos();
        r.y += sidelength * angle.sin();
        // distort and skew
        let p = pointf(r.x * (skewdist + r.y * gdistortion) + r.y * gskew, r.y);
        // orient
        let alpha = orientation / 180.0 * PI + p.y.atan2(p.x);
        let length = p.x.hypot(p.y);
        let mut p = pointf(length * alpha.cos(), length * alpha.sin());
        // scale for the label
        p.x *= bb.x;
        p.y *= bb.y;
        if is_box {
            // exact symmetry
            return vec![p, pointf(-p.x, p.y), pointf(-p.x, -p.y), pointf(p.x, -p.y)];
        }
        vertices.push(p);
    }
    vertices
}

fn is_same_point(p: Pointf, q: Pointf) -> bool {
    is_exactly_equal(p.x, q.x) && is_exactly_equal(p.y, q.y)
}

/// Adds the other peripheries and the outline around the polygon. Returns all vertices, the size of the polygon and
/// its size with the pen's width.
///
/// The original notes that this is wrong for polygons that are not convex.
fn add_outlines(
    mut vertices: Vec<Pointf>,
    mut bb: Pointf,
    peripheries: usize,
    penwidth: f64,
) -> (Vec<Pointf>, Pointf, Pointf) {
    let sides = vertices.len();
    let outp = count_outlines(peripheries, penwidth);
    let mut outline_bb = bb;
    if outp == 1 {
        return (vertices, bb, outline_bb);
    }
    vertices.resize(outp * sides, Pointf::default());
    let mut r = vertices[0];
    let before = (1..sides).map(|j| vertices[sides - j]);
    let last = vertices[1];
    let mut qprev = before
        .into_iter()
        .find(|&q| !is_same_point(q, r))
        .unwrap_or(last);
    let mut beta = (r.y - qprev.y).atan2(r.x - qprev.x);
    let (mut sinx, mut cosx) = (0.0, 0.0);
    for i in 0..sides {
        let mut q = vertices[i];
        // without a side between them, two points move the same way
        if !is_same_point(q, qprev) {
            for j in 1..sides {
                r = vertices[(i + j) % sides];
                if !is_same_point(r, q) {
                    break;
                }
            }
            let alpha = beta;
            beta = (r.y - q.y).atan2(r.x - q.x);
            let gamma = (alpha + PI - beta) / 2.;
            // distance along the bisector to the next periphery
            let temp = GAP / gamma.sin();
            sinx = (alpha - gamma).sin() * temp;
            cosx = (alpha - gamma).cos() * temp;
        }
        qprev = q;
        for j in 1..peripheries {
            q.x += cosx;
            q.y += sinx;
            vertices[i + j * sides] = q;
        }
        if outp > peripheries {
            q.x += cosx * penwidth / 2.0 / GAP;
            q.y += sinx * penwidth / 2.0 / GAP;
            vertices[i + peripheries * sides] = q;
        }
    }
    let grow =
        |bb: Pointf, p: Pointf| pointf(fmax(2.0 * p.x.abs(), bb.x), fmax(2.0 * p.y.abs(), bb.y));
    for i in 0..sides {
        bb = grow(bb, vertices[i + (peripheries - 1) * sides]);
        outline_bb = grow(outline_bb, vertices[i + (outp - 1) * sides]);
    }
    (vertices, bb, outline_bb)
}

const ALPHA: f64 = PI / 10.0;
const ALPHA2: f64 = 2.0 * ALPHA;
const ALPHA3: f64 = 3.0 * ALPHA;
const ALPHA4: f64 = 2.0 * ALPHA2;

fn star_size(sz0: Pointf) -> Pointf {
    let rx = sz0.x / (2.0 * ALPHA.cos());
    let ry = sz0.y / (ALPHA.sin() + ALPHA3.sin());
    let r0 = fmax(rx, ry);
    let r = r0 * ALPHA4.sin() * ALPHA2.cos() / (ALPHA.cos() * ALPHA4.cos());
    pointf(2.0 * r * ALPHA.cos(), r * (1.0 + ALPHA3.sin()))
}

fn star_vertices(bb: &mut Pointf) -> Vec<Pointf> {
    let mut sz = *bb;
    let aspect = (1.0 + ALPHA3.sin()) / (2.0 * ALPHA.cos());
    let a = sz.y / sz.x;
    if a > aspect {
        sz.x = sz.y / aspect;
    } else if a < aspect {
        sz.y = sz.x * aspect;
    }
    let r = sz.x / (2.0 * ALPHA.cos());
    let r0 = r * ALPHA.cos() * ALPHA4.cos() / (ALPHA4.sin() * ALPHA2.cos());
    // the centre of the circle is above the centre of the box
    let offset = (r * (1.0 - ALPHA3.sin())) / 2.0;
    let mut theta = ALPHA;
    let mut vertices = Vec::with_capacity(10);
    for _ in 0..5 {
        for radius in [r, r0] {
            vertices.push(pointf(radius * theta.cos(), radius * theta.sin() - offset));
            theta += ALPHA2;
        }
    }
    *bb = sz;
    vertices
}

/// Control points of the curves around a cylinder.
fn cylinder_vertices(bb: Pointf) -> Vec<Pointf> {
    let x = bb.x / 2.0;
    let y = bb.y / 2.0;
    let yr = bb.y / 11.0;
    let y1 = y - (1.0 - 0.551784) * yr;
    let mut vertices = vec![
        pointf(x, y - yr),
        pointf(x, y1),
        pointf(0.551784 * x, y),
        pointf(0.0, y),
        pointf(-0.551784 * x, y),
        pointf(-x, y1),
        pointf(-x, y - yr),
        pointf(-x, y - yr),
        pointf(-x, yr - y),
        pointf(-x, yr - y),
        pointf(-x, -y1),
    ];
    for i in [4, 3, 2, 1, 0, 0] {
        vertices.push(pointf(vertices[i].x, -vertices[i].y));
    }
    vertices.extend([vertices[0]; 2]);
    vertices
}

pub(super) fn point_init(attrs: &dyn Attrs, node: &mut NodeShape, desc: &PolygonDesc) {
    let w = late_double(attrs, "width", f64::MAX, MIN_NODEWIDTH);
    let h = late_double(attrs, "height", f64::MAX, MIN_NODEHEIGHT);
    let w = fmin(w, h);
    let size = if is_exactly_equal(w, f64::MAX) && is_exactly_equal(h, f64::MAX) {
        DEF_POINT
    } else if w > 0.0 {
        fmax(w, MIN_POINT)
    } else {
        w
    };
    let mut sz = size * super::geom::POINTS_PER_INCH;
    let peripheries = late_int(attrs, "peripheries", desc.peripheries as i32, 0);
    let peripheries = usize::try_from(peripheries)
        .unwrap_or(0)
        .min(MAX_VERTICES / 2);
    let ellipses = ellipse_vertices(pointf(sz / 2., sz / 2.), peripheries, node.penwidth);
    if peripheries > 1 {
        sz = 2. * ellipses.outer.x;
    }
    node.width = ps2inch(sz);
    node.height = node.width;
    node.outline_width = ps2inch(2. * ellipses.outline.x);
    node.outline_height = node.outline_width;
    node.info = BuiltInfo::Polygon(Polygon {
        regular: true,
        peripheries,
        sides: 2,
        orientation: 0.0,
        distortion: 0.0,
        skew: 0.0,
        option: PolygonStyle::default(),
        vertices: ellipses.vertices,
        desc: None,
    });
}

/// Index of the first vertex of the outermost polygon, the one with the pen's width if there is a pen.
fn outline_start(poly: &Polygon, penwidth: f64) -> usize {
    (count_outlines(poly.peripheries, penwidth) - 1) * poly.sides
}

/// The box around the outer periphery, without the pen's width.
pub(crate) fn poly_bb(poly: &Polygon) -> Boxf {
    let first = (poly.peripheries.max(1) - 1) * poly.sides;
    let verts = &poly.vertices[first..first + poly.sides];
    let bb = Boxf {
        ll: verts[0],
        ur: verts[0],
    };
    verts[1..].iter().fold(bb, |bb, p| Boxf {
        ll: pointf(min_macro(bb.ll.x, p.x), min_macro(bb.ll.y, p.y)),
        ur: pointf(max_macro(bb.ur.x, p.x), max_macro(bb.ur.y, p.y)),
    })
}

/// How a point in a laid out node relates to the vertices of its shape.
#[derive(Clone, Copy, Debug)]
pub(super) struct InsideScale {
    scalex: f64,
    scaley: f64,
    box_urx: f64,
    box_ury: f64,
}

fn inside_scale(n: &NodeView, poly: &Polygon) -> InsideScale {
    let is_flipped = n.rankdir & 1 != 0;
    let (n_width, n_height, outline, laid_out);
    if poly.option.fixedshape {
        let bb = poly_bb(poly);
        n_width = bb.ur.x - bb.ll.x;
        n_height = bb.ur.y - bb.ll.y;
        outline = pointf(n_width, n_height);
        laid_out = outline;
    } else {
        n_width = inch2ps(n.width);
        n_height = inch2ps(n.height);
        outline = pointf(inch2ps(n.outline_width), inch2ps(n.outline_height));
        laid_out = pointf(n.lw + n.rw, n.ht);
    }
    let (xsize, ysize) = if is_flipped {
        (laid_out.y, laid_out.x)
    } else {
        (laid_out.x, laid_out.y)
    };
    let ratio = |a: f64, b: f64| if is_exactly_zero(b) { a } else { a / b };
    InsideScale {
        scalex: ratio(n_width, xsize),
        scaley: ratio(n_height, ysize),
        box_urx: outline.x / 2.0,
        box_ury: outline.y / 2.0,
    }
}

pub(super) fn poly_inside(
    n: &NodeView,
    poly: &Polygon,
    ctxt: &mut InsideContext,
    p: Pointf,
) -> bool {
    let mut p = ccwrotatepf(p, 90 * n.rankdir);
    if let Some(bbox) = ctxt.bp {
        return inside(p, bbox);
    }
    let scale = *ctxt.scale.get_or_insert_with(|| inside_scale(n, poly));
    p.x *= scale.scalex;
    p.y *= scale.scaley;
    if p.x.abs() > scale.box_urx || p.y.abs() > scale.box_ury {
        return false;
    }
    let sides = poly.sides;
    if sides <= 2 {
        return (p.x / scale.box_urx).hypot(p.y / scale.box_ury) < 1.0;
    }

    let vertex = &poly.vertices[outline_start(poly, n.penwidth)..];
    let o = Pointf::default();
    // start with the segment of the last call, as calls converge on one
    let mut i = ctxt.last % sides;
    let mut i1 = (i + 1) % sides;
    let (q, r) = (vertex[i], vertex[i1]);
    if !same_side(p, o, q, r) {
        return false;
    }
    let s = same_side(p, q, r, o);
    if s && same_side(p, r, o, q) {
        return true;
    }
    for _ in 1..sides {
        if s {
            i = i1;
            i1 = (i + 1) % sides;
        } else {
            i1 = i;
            i = (i + sides - 1) % sides;
        }
        if !same_side(p, o, vertex[i], vertex[i1]) {
            ctxt.last = i;
            return false;
        }
    }
    ctxt.last = i;
    true
}

pub(super) fn point_inside(n: &NodeView, poly: &Polygon, p: Pointf) -> bool {
    let p = ccwrotatepf(p, 90 * n.rankdir);
    let radius = poly.vertices[outline_start(poly, n.penwidth) + 1].x;
    if p.x.abs() > radius || p.y.abs() > radius {
        return false;
    }
    p.x.hypot(p.y) <= radius
}

pub(super) fn star_inside(n: &NodeView, poly: &Polygon, ctxt: &InsideContext, p: Pointf) -> bool {
    let p = ccwrotatepf(p, 90 * n.rankdir);
    if let Some(bbox) = ctxt.bp {
        return inside(p, bbox);
    }
    let vertex = &poly.vertices[outline_start(poly, n.penwidth)..];
    let outcnt = (0..poly.sides)
        .step_by(2)
        .filter(|i| {
            let (q, r) = (vertex[*i], vertex[(i + 4) % poly.sides]);
            !same_side(p, Pointf::default(), q, r)
        })
        .count();
    outcnt < 2
}

pub(super) fn pen_color(job: &mut Drawing, attrs: &dyn Attrs) -> String {
    let color = late_nnstring(attrs, "color", DEFAULT_COLOR);
    job.set_pencolor(&color);
    color
}

fn find_fill_dflt(attrs: &dyn Attrs, dflt: &str) -> String {
    late_nnstring(attrs, "fillcolor", &late_nnstring(attrs, "color", dflt))
}

/// The style items that are left for the renderer, and the ones that shapes deal with.
fn check_style(
    attrs: &dyn Attrs,
    desc: Option<&PolygonDesc>,
) -> (Option<Vec<String>>, PolygonStyle) {
    let mut istyle = desc.map_or_else(PolygonStyle::default, |desc| desc.option);
    let style = late_nnstring(attrs, "style", "");
    if style.is_empty() {
        return (None, istyle);
    }
    let is_box = desc.is_some_and(|p| is_box_polygon(p.sides, p.orientation, p.distortion, p.skew));
    let is_ellipse = desc.is_some_and(|p| p.sides <= 2);
    let mut items = parse_style(&style).unwrap_or_default();
    items.retain(|item| {
        match item.split('(').next().unwrap_or_default() {
            "filled" => {
                istyle.filled = true;
                return true;
            }
            "invis" => {
                istyle.invisible = true;
                return true;
            }
            "rounded" => istyle.rounded = true,
            "diagonals" => istyle.diagonals = true,
            "radial" => {
                istyle.radial = true;
                istyle.filled = true;
            }
            "striped" if is_box => istyle.striped = true,
            "wedged" if is_ellipse => istyle.wedged = true,
            _ => return true,
        }
        false
    });
    (Some(items), istyle)
}

pub(super) fn stylenode(
    job: &mut Drawing,
    attrs: &dyn Attrs,
    desc: Option<&PolygonDesc>,
) -> PolygonStyle {
    let (items, istyle) = check_style(attrs, desc);
    if let Some(items) = items {
        job.set_style(items);
    }
    if agget(attrs, "penwidth").is_some_and(|s| !s.is_empty()) {
        job.set_penwidth(late_double(attrs, "penwidth", 1.0, 0.0));
    }
    istyle
}

/// Sets the fill colour, or the two of a gradient.
pub(super) fn set_node_fill(
    job: &mut Drawing,
    attrs: &dyn Attrs,
    style: PolygonStyle,
    fillcolor: &str,
) -> Fill {
    let Some(stop) = find_stop_color(fillcolor) else {
        job.set_fillcolor(fillcolor);
        return Fill::Solid;
    };
    job.set_fillcolor(&stop.start);
    job.set_gradient(&stop, late_int(attrs, "gradientangle", 0, 0));
    if style.radial {
        Fill::Radial
    } else {
        Fill::Linear
    }
}

pub(super) fn find_fill(attrs: &dyn Attrs) -> String {
    find_fill_dflt(attrs, DEFAULT_FILL)
}

pub(super) fn has_special_corners(style: PolygonStyle) -> bool {
    style.rounded || style.diagonals || style.shape != special::NONE
}

fn mcircle_hack(job: &mut Drawing, n: &NodeView) {
    // x^2 + y^2 = 1.0
    let p = pointf(n.rw * 0.6614, 0.7500 * n.ht / 2.0);
    let mut af0 = add_pointf(p, n.coord);
    let mut af1 = pointf(af0.x - 2.0 * p.x, af0.y);
    job.polyline(&[af0, af1]);
    af0.y -= 2.0 * p.y;
    af1.y = af0.y;
    job.polyline(&[af0, af1]);
}

pub(super) fn poly_gencode(job: &mut Drawing, n: &NodeView, poly: &Polygon, attrs: &dyn Attrs) {
    let sides = poly.sides;
    let mut peripheries = poly.peripheries;
    let xsize = (n.lw + n.rw) / inch2ps(n.width);
    let ysize = n.ht / inch2ps(n.height);
    let place = |first: usize| -> Vec<Pointf> {
        poly.vertices[first..first + sides]
            .iter()
            .map(|p| pointf(p.x * xsize + n.coord.x, p.y * ysize + n.coord.y))
            .collect()
    };

    let style = stylenode(job, attrs, find_polygon(n.shape));
    let fillcolor = find_fill(attrs);
    let mut filled = if style.filled {
        set_node_fill(job, attrs, style, &fillcolor)
    } else if style.striped || style.wedged {
        Fill::Solid
    } else {
        Fill::None
    };
    let pencolor = pen_color(job, attrs);
    // without a boundary but filled
    if peripheries == 0 && filled != Fill::None {
        peripheries = 1;
        job.set_pencolor("transparent");
    }

    for j in 0..peripheries {
        let af = place(j * sides);
        if sides <= 2 {
            if style.wedged && j == 0 && fillcolor.contains(':') {
                job.wedges([af[0], af[1]], &fillcolor);
                filled = Fill::None;
            }
            job.ellipse([af[0], af[1]], filled);
            if style.diagonals {
                mcircle_hack(job, n);
            }
        } else if style.striped {
            if let (0, [a, b, c, d]) = (j, &af[..]) {
                job.stripes([*c, *d, *a, *b], &fillcolor);
            }
            job.polygon(&af, Fill::None);
        } else if style.underline {
            job.set_pencolor("transparent");
            job.polygon(&af, filled);
            job.set_pencolor(&pencolor);
            job.polyline(&af[2..4]);
        } else if has_special_corners(style) {
            round_corners(job, &af, style, filled);
        } else {
            job.polygon(&af, filled);
        }
        // only the innermost periphery is filled
        filled = Fill::None;
    }

    if let Some(name) = agget(attrs, image_attribute(n.shape)).filter(|name| !name.is_empty()) {
        let scale = late_string(attrs, "imagescale", "false");
        let position = late_string(attrs, "imagepos", "mc");
        job.usershape(&lossy(name), &place(0), &scale, &position);
    }
    let imagescale = agget(attrs, "imagescale").map(lossy);
    if let Some(label) = n.label {
        emit_label(job, label, n.coord, imagescale.as_deref());
    }
}

pub(super) fn point_gencode(job: &mut Drawing, n: &NodeView, poly: &Polygon, attrs: &dyn Attrs) {
    let (_, style) = check_style(attrs, find_polygon(n.shape));
    let mut items = vec!["filled".to_owned()];
    if style.invisible {
        items.insert(0, "invis".to_owned());
    }
    job.set_style(items);
    if attrs.attr("penwidth").is_some() {
        job.set_penwidth(late_double(attrs, "penwidth", 1.0, 0.0));
    }
    let color = find_fill_dflt(attrs, "black");
    job.set_fillcolor(&color);
    pen_color(job, attrs);
    if poly.peripheries == 0 {
        job.set_pencolor(&color);
    }
    let mut filled = Fill::Solid;
    for af in poly
        .vertices
        .as_chunks::<2>()
        .0
        .iter()
        .take(poly.peripheries.max(1))
    {
        job.ellipse(
            [add_pointf(af[0], n.coord), add_pointf(af[1], n.coord)],
            filled,
        );
        filled = Fill::None;
    }
}
