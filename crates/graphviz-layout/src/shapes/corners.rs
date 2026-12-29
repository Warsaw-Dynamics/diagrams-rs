/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, common/shapes.c.: rounded corners and the shapes that are not plain polygons.

use super::draw::{Drawing, Fill};
use super::geom::{Pointf, fmin, interpolate_pointf, pointf};
use super::special;
use crate::model::PolygonStyle;

const RBCONST: f64 = 12.0;
const RBCURVE: f64 = 0.5;

fn alloc_interpolation_points(af: &[Pointf], shape: u8, rounded: bool) -> Vec<Pointf> {
    let sides = af.len();
    let segments = || (0..sides).map(|seg| (af[seg], af[(seg + 1) % sides]));
    let length = |p0: Pointf, p1: Pointf| (p1.x - p0.x).hypot(p1.y - p0.y);
    // the distance from a corner is the same everywhere, and at most a third of the shortest side
    let rbconst = segments().fold(RBCONST, |rbconst, (p0, p1)| {
        fmin(rbconst, length(p0, p1) / 3.0)
    });
    let mut b = Vec::with_capacity(4 * sides + 4);
    for (p0, p1) in segments() {
        let mut t = rbconst / length(p0, p1);
        match shape {
            special::BOX3D | special::COMPONENT => t /= 3.0,
            special::DOGEAR => t /= 2.0,
            _ => {}
        }
        if rounded {
            b.push(interpolate_pointf(RBCURVE * t, p0, p1));
        } else {
            b.push(p0);
        }
        b.push(interpolate_pointf(t, p0, p1));
        b.push(interpolate_pointf(1.0 - t, p0, p1));
        if rounded {
            b.push(interpolate_pointf(1.0 - RBCURVE * t, p0, p1));
        }
    }
    b.extend_from_within(..3);
    b
}

fn diagonals_draw(job: &mut Drawing, af: &[Pointf], shape: u8, filled: Fill) {
    let b = alloc_interpolation_points(af, shape, false);
    job.polygon(af, filled);
    for seg in 0..af.len() {
        job.polyline(&[b[3 * seg + 2], b[3 * seg + 4]]);
    }
}

fn rounded_draw(job: &mut Drawing, af: &[Pointf], shape: u8, filled: Fill) {
    let b = alloc_interpolation_points(af, shape, true);
    let mut pts = Vec::with_capacity(6 * af.len() + 2);
    for seg in b.as_chunks::<4>().0.iter().take(af.len()) {
        pts.extend_from_slice(&[seg[0], seg[1], seg[1], seg[2], seg[2], seg[3]]);
    }
    pts.extend_from_within(..2);
    job.beziercurve(&pts[1..], filled);
}

fn mid_x(line: &[Pointf]) -> f64 {
    (line[0].x + line[1].x) / 2.0
}

fn mid_y(line: &[Pointf]) -> f64 {
    (line[0].y + line[1].y) / 2.0
}

/// Draws a polygon with rounded corners, with diagonals at its corners, or as one of the special shapes. Colours and
/// styles must be set before.
pub(crate) fn round_corners(job: &mut Drawing, af: &[Pointf], style: PolygonStyle, filled: Fill) {
    if style.diagonals {
        diagonals_draw(job, af, style.shape, filled);
        return;
    }
    if style.shape == special::CYLINDER {
        cylinder_draw(job, af, filled);
        return;
    }
    if style.shape == special::NONE || af.len() != 4 {
        rounded_draw(job, af, style.shape, filled);
        return;
    }
    let b = &alloc_interpolation_points(af, style.shape, false);
    let draw = match style.shape {
        special::DOGEAR => draw_dogear,
        special::TAB => draw_tab,
        special::FOLDER => draw_folder,
        special::BOX3D => draw_box3d,
        special::COMPONENT => draw_component,
        special::PROMOTER => draw_promoter,
        special::CDS => draw_cds,
        special::TERMINATOR => draw_terminator,
        special::UTR => draw_utr,
        special::PRIMERSITE => draw_primersite,
        special::RESTRICTIONSITE => draw_restrictionsite,
        special::FIVEPOVERHANG => draw_fivepoverhang,
        special::THREEPOVERHANG => draw_threepoverhang,
        special::NOVERHANG => draw_noverhang,
        special::ASSEMBLY => draw_assembly,
        special::SIGNATURE => draw_signature,
        special::INSULATOR => draw_insulator,
        special::RIBOSITE => draw_ribosite,
        special::RNASTAB => draw_rnastab,
        special::PROTEASESITE => draw_proteasesite,
        special::PROTEINSTAB => draw_proteinstab,
        special::RPROMOTER => draw_rpromoter,
        special::RARROW => draw_rarrow,
        special::LARROW => draw_larrow,
        special::LPROMOTER => draw_lpromoter,
        _ => return,
    };
    draw(job, af, b, filled);
}

fn draw_dogear(job: &mut Drawing, af: &[Pointf], b: &[Pointf], filled: Fill) {
    job.polygon(&[b[13], af[1], af[2], af[3], b[11]], filled);
    // the inner edge
    let c0 = b[11];
    let c1 = b[13];
    let c2 = pointf(c1.x + (c0.x - b[12].x), c1.y + (c0.y - b[12].y));
    job.polyline(&[c1, c2]);
    job.polyline(&[c0, c2]);
}

fn draw_tab(job: &mut Drawing, af: &[Pointf], b: &[Pointf], filled: Fill) {
    let d = [
        af[0],
        b[2],
        pointf(
            b[2].x + (b[3].x - b[4].x) / 3.0,
            b[2].y + (b[3].y - b[4].y) / 3.0,
        ),
        pointf(
            b[3].x + (b[3].x - b[4].x) / 3.0,
            b[3].y + (b[3].y - b[4].y) / 3.0,
        ),
        af[2],
        af[3],
    ];
    job.polygon(&d, filled);
    // the inner edge
    job.polyline(&[b[3], b[2]]);
}

fn draw_folder(job: &mut Drawing, af: &[Pointf], b: &[Pointf], filled: Fill) {
    let top = af[0].y + (b[3].y - b[4].y) / 3.0;
    let d = [
        af[0],
        pointf(af[0].x - (af[0].x - b[1].x) / 4.0, top),
        pointf(af[0].x - 2.0 * (af[0].x - b[1].x), top),
        pointf(af[0].x - 2.25 * (af[0].x - b[1].x), b[3].y),
        // the original writes b[3] here first, and replaces it
        af[1],
        af[2],
        af[3],
    ];
    job.polygon(&d, filled);
}

fn draw_box3d(job: &mut Drawing, af: &[Pointf], b: &[Pointf], filled: Fill) {
    job.polygon(&[af[0], b[2], b[4], af[2], b[8], b[10]], filled);
    // the inner vertices
    let c0 = pointf(b[1].x + (b[11].x - b[0].x), b[1].y + (b[11].y - b[0].y));
    job.polyline(&[c0, b[4]]);
    job.polyline(&[c0, b[8]]);
    job.polyline(&[c0, b[0]]);
}

fn draw_component(job: &mut Drawing, af: &[Pointf], b: &[Pointf], filled: Fill) {
    let mut d = [Pointf::default(); 12];
    d[0] = af[0];
    d[1] = af[1];
    d[2].x = b[3].x + (b[4].x - b[3].x);
    d[2].y = b[3].y + (b[4].y - b[3].y);
    d[3].x = d[2].x + (b[3].x - b[2].x);
    d[3].y = d[2].y + (b[3].y - b[2].y);
    d[4].x = d[3].x + (b[4].x - b[3].x);
    d[4].y = d[3].y + (b[4].y - b[3].y);
    d[5].x = d[4].x + (d[2].x - d[3].x);
    d[5].y = d[4].y + (d[2].y - d[3].y);

    d[9].x = b[6].x + (b[5].x - b[6].x);
    d[9].y = b[6].y + (b[5].y - b[6].y);
    d[8].x = d[9].x + (b[6].x - b[7].x);
    d[8].y = d[9].y + (b[6].y - b[7].y);
    d[7].x = d[8].x + (b[5].x - b[6].x);
    d[7].y = d[8].y + (b[5].y - b[6].y);
    d[6].x = d[7].x + (d[9].x - d[8].x);
    d[6].y = d[7].y + (d[9].y - d[8].y);

    d[10] = af[2];
    d[11] = af[3];
    job.polygon(&d, filled);
    // the internal vertices
    for first in [2, 6] {
        let c1 = pointf(
            d[first].x - (d[first + 1].x - d[first].x),
            d[first].y - (d[first + 1].y - d[first].y),
        );
        let c2 = pointf(
            c1.x + (d[first + 2].x - d[first + 1].x),
            c1.y + (d[first + 2].y - d[first + 1].y),
        );
        job.polyline(&[d[first], c1, c2, d[first + 3]]);
    }
}

fn cylinder_draw(job: &mut Drawing, af: &[Pointf], filled: Fill) {
    if af.len() < 7 {
        return;
    }
    let y02 = af[0].y + af[0].y;
    let mut vertices = [Pointf::default(); 7];
    vertices.copy_from_slice(&af[..7]);
    for vertex in &mut vertices[1..6] {
        vertex.y = y02 - vertex.y;
    }
    job.beziercurve(af, filled);
    job.beziercurve(&vertices, Fill::None);
}

fn draw_promoter(job: &mut Drawing, af: &[Pointf], b: &[Pointf], filled: Fill) {
    let mut c = [Pointf::default(); 5];
    let mut d = [Pointf::default(); 9];
    d[0].x = mid_x(af) + (af[0].x - af[1].x) / 8.0;
    d[0].y = mid_y(&af[1..]) + (b[3].y - b[4].y) * 3.0 / 2.0;
    d[1].x = mid_x(af) - (af[0].x - af[1].x) / 4.0;
    d[1].y = d[0].y;
    d[2].x = d[1].x;
    d[2].y = mid_y(&af[1..]);
    d[3].x = d[2].x + (b[2].x - b[3].x) / 2.0;
    d[3].y = mid_y(&af[1..]);
    d[4].x = d[3].x;
    d[4].y = mid_y(&af[1..]) + (b[3].y - b[4].y);
    d[5].x = d[0].x;
    d[5].y = d[4].y;
    d[6].x = d[0].x;
    d[6].y = d[4].y - (b[3].y - b[4].y) / 4.0;
    d[7].x = d[6].x + (b[2].x - b[3].x);
    d[7].y = d[6].y + (b[3].y - b[4].y) / 2.0;
    d[8].x = d[0].x;
    d[8].y = d[0].y + (b[3].y - b[4].y) / 4.0;
    job.polygon(&d, filled);
    c[0].x = af[1].x;
    c[0].y = mid_y(&af[1..]);
    c[1].x = af[0].x;
    c[1].y = af[2].y + (af[0].y - af[3].y) / 2.0;
    job.polyline(&c[..2]);
}

fn draw_cds(job: &mut Drawing, af: &[Pointf], b: &[Pointf], filled: Fill) {
    let mut d = [Pointf::default(); 5];
    d[0].x = b[1].x;
    d[0].y = b[1].y - (b[3].y - b[4].y) / 2.0;
    d[1].x = b[3].x;
    d[1].y = b[3].y - (b[3].y - b[4].y) / 2.0;
    d[2].x = af[2].x;
    d[2].y = af[2].y + (b[3].y - b[4].y) / 2.0;
    d[3].x = b[1].x;
    d[3].y = af[2].y + (b[3].y - b[4].y) / 2.0;
    d[4].y = af[0].y - (af[0].y - af[3].y) / 2.0;
    d[4].x = af[0].x;
    job.polygon(&d, filled);
}

fn draw_terminator(job: &mut Drawing, af: &[Pointf], b: &[Pointf], filled: Fill) {
    let mut c = [Pointf::default(); 5];
    let mut d = [Pointf::default(); 8];
    d[0].x = mid_x(af) + (b[2].x - b[3].x) / 4.0;
    d[0].y = mid_y(&af[1..]);
    d[1].x = d[0].x;
    d[1].y = d[0].y + (b[3].y - b[4].y) / 2.0;
    d[2].x = d[1].x + (b[2].x - b[3].x) / 2.0;
    d[2].y = d[1].y;
    d[3].x = d[2].x;
    d[3].y = d[2].y + (b[3].y - b[4].y) / 2.0;
    d[4].x = mid_x(af) - (b[2].x - b[3].x) * 3.0 / 4.0;
    d[4].y = d[3].y;
    d[5].x = d[4].x;
    d[5].y = d[2].y;
    d[6].x = mid_x(af) - (b[2].x - b[3].x) / 4.0;
    d[6].y = d[1].y;
    d[7].x = d[6].x;
    d[7].y = d[0].y;
    job.polygon(&d, filled);
    c[0].x = af[1].x;
    c[0].y = mid_y(&af[1..]);
    c[1].x = af[0].x;
    c[1].y = af[2].y + (af[0].y - af[3].y) / 2.0;
    job.polyline(&c[..2]);
}

fn draw_utr(job: &mut Drawing, af: &[Pointf], b: &[Pointf], filled: Fill) {
    let mut c = [Pointf::default(); 5];
    let mut d = [Pointf::default(); 6];
    d[0].x = mid_x(af) + (b[2].x - b[3].x) * 3.0 / 4.0;
    d[0].y = mid_y(&af[1..]);
    d[1].x = d[0].x;
    d[1].y = d[0].y + (b[3].y - b[4].y) / 4.0;
    d[2].x = mid_x(af) + (b[2].x - b[3].x) / 4.0;
    d[2].y = d[1].y + (b[3].y - b[4].y) / 2.0;
    d[3].x = mid_x(af) - (b[2].x - b[3].x) / 4.0;
    d[3].y = d[2].y;
    d[4].x = mid_x(af) - (b[2].x - b[3].x) * 3.0 / 4.0;
    d[4].y = d[1].y;
    d[5].x = d[4].x;
    d[5].y = d[0].y;
    job.polygon(&d, filled);
    c[0].x = af[1].x;
    c[0].y = mid_y(&af[1..]);
    c[1].x = af[0].x;
    c[1].y = af[2].y + (af[0].y - af[3].y) / 2.0;
    job.polyline(&c[..2]);
}

fn draw_primersite(job: &mut Drawing, af: &[Pointf], b: &[Pointf], filled: Fill) {
    let mut c = [Pointf::default(); 5];
    let mut d = [Pointf::default(); 5];
    d[0].x = mid_x(af) + (b[2].x - b[3].x);
    d[0].y = mid_y(&af[1..]) + (b[3].y - b[4].y) / 4.0;
    d[1].x = d[0].x - (b[2].x - b[3].x);
    d[1].y = d[0].y + (b[3].y - b[4].y);
    d[2].x = d[1].x;
    d[2].y = d[0].y + (b[3].y - b[4].y) / 2.0;
    d[3].x = mid_x(af) - (af[0].x - af[1].x) / 4.0;
    d[3].y = d[2].y;
    d[4].x = d[3].x;
    d[4].y = d[0].y;
    job.polygon(&d, filled);
    c[0].x = af[1].x;
    c[0].y = mid_y(&af[1..]);
    c[1].x = af[0].x;
    c[1].y = af[2].y + (af[0].y - af[3].y) / 2.0;
    job.polyline(&c[..2]);
}

fn draw_restrictionsite(job: &mut Drawing, af: &[Pointf], b: &[Pointf], filled: Fill) {
    let mut c = [Pointf::default(); 5];
    let mut d = [Pointf::default(); 8];
    d[0].x = mid_x(af) + (af[0].x - af[1].x) / 8.0 + (b[2].x - b[3].x) / 2.0;
    d[0].y = mid_y(&af[1..]) + (b[3].y - b[4].y) / 4.0;
    d[1].x = mid_x(af) - (af[0].x - af[1].x) / 8.0;
    d[1].y = d[0].y;
    d[2].x = d[1].x;
    d[2].y = d[1].y + (b[3].y - b[4].y) / 2.0;
    d[3].x = d[2].x - (b[2].x - b[3].x) / 2.0;
    d[3].y = d[2].y;
    d[4].x = d[3].x;
    d[4].y = mid_y(&af[1..]) - (b[3].y - b[4].y) / 4.0;
    d[5].x = d[0].x - (b[2].x - b[3].x) / 2.0;
    d[5].y = d[4].y;
    d[6].x = d[5].x;
    d[6].y = d[5].y - (b[3].y - b[4].y) / 2.0;
    d[7].x = d[0].x;
    d[7].y = d[6].y;
    job.polygon(&d, filled);
    c[0].x = af[1].x;
    c[0].y = mid_y(&af[1..]);
    c[1].x = d[4].x;
    c[1].y = af[2].y + (af[0].y - af[3].y) / 2.0;
    job.polyline(&c[..2]);
    c[0].x = d[7].x;
    c[0].y = mid_y(&af[1..]);
    c[1].x = af[0].x;
    c[1].y = af[2].y + (af[0].y - af[3].y) / 2.0;
    job.polyline(&c[..2]);
}

fn draw_fivepoverhang(job: &mut Drawing, af: &[Pointf], b: &[Pointf], filled: Fill) {
    let mut c = [Pointf::default(); 5];
    let mut d = [Pointf::default(); 4];
    d[0].x = af[1].x;
    d[0].y = mid_y(&af[1..]) + (b[3].y - b[4].y) / 8.0;
    d[1].x = d[0].x + 2.0 * (b[2].x - b[3].x);
    d[1].y = d[0].y;
    d[2].x = d[1].x;
    d[2].y = d[1].y + (b[3].y - b[4].y) / 2.0;
    d[3].x = d[0].x;
    d[3].y = d[2].y;
    job.polygon(&d, filled);
    d = [Pointf::default(); 4];
    d[0].x = af[1].x + (b[2].x - b[3].x);
    d[0].y = mid_y(&af[1..]) - (b[3].y - b[4].y) * 5.0 / 8.0;
    d[1].x = d[0].x + (b[2].x - b[3].x);
    d[1].y = d[0].y;
    d[2].x = d[1].x;
    d[2].y = d[1].y + (b[3].y - b[4].y) / 2.0;
    d[3].x = d[0].x;
    d[3].y = d[2].y;
    job.polygon(&d, filled);
    c[0].x = d[1].x;
    c[0].y = mid_y(&af[1..]);
    c[1].x = af[0].x;
    c[1].y = af[2].y + (af[0].y - af[3].y) / 2.0;
    job.polyline(&c[..2]);
}

fn draw_threepoverhang(job: &mut Drawing, af: &[Pointf], b: &[Pointf], filled: Fill) {
    let mut c = [Pointf::default(); 5];
    let mut d = [Pointf::default(); 4];
    d[0].x = af[0].x;
    d[0].y = mid_y(&af[1..]) + (b[3].y - b[4].y) / 8.0;
    d[1].x = d[0].x;
    d[1].y = d[0].y + (b[3].y - b[4].y) / 2.0;
    d[2].x = d[1].x - 2.0 * (b[3].y - b[4].y);
    d[2].y = d[1].y;
    d[3].x = d[2].x;
    d[3].y = d[0].y;
    job.polygon(&d, filled);
    d = [Pointf::default(); 4];
    d[0].x = af[0].x - (b[2].x - b[3].x);
    d[0].y = mid_y(&af[1..]) - (b[3].y - b[4].y) * 5.0 / 8.0;
    d[1].x = d[0].x;
    d[1].y = d[0].y + (b[3].y - b[4].y) / 2.0;
    d[2].x = d[1].x - (b[3].y - b[4].y);
    d[2].y = d[1].y;
    d[3].x = d[2].x;
    d[3].y = d[0].y;
    job.polygon(&d, filled);
    c[0].x = af[1].x;
    c[0].y = mid_y(&af[1..]);
    c[1].x = d[3].x;
    c[1].y = af[2].y + (af[0].y - af[3].y) / 2.0;
    job.polyline(&c[..2]);
}

fn draw_noverhang(job: &mut Drawing, af: &[Pointf], b: &[Pointf], filled: Fill) {
    let mut c = [Pointf::default(); 5];
    let mut d = [Pointf::default(); 4];
    d[0].x = mid_x(af) - (b[2].x - b[3].x) * 9.0 / 8.0;
    d[0].y = mid_y(&af[1..]) + (b[3].y - b[4].y) / 8.0;
    d[1].x = d[0].x + (b[2].x - b[3].x);
    d[1].y = d[0].y;
    d[2].x = d[1].x;
    d[2].y = d[1].y + (b[3].y - b[4].y) / 2.0;
    d[3].x = d[0].x;
    d[3].y = d[2].y;
    job.polygon(&d, filled);
    d = [Pointf::default(); 4];
    d[0].x = mid_x(af) - (b[2].x - b[3].x) * 9.0 / 8.0;
    d[0].y = mid_y(&af[1..]) - (b[3].y - b[4].y) * 5.0 / 8.0;
    d[1].x = d[0].x + (b[2].x - b[3].x);
    d[1].y = d[0].y;
    d[2].x = d[1].x;
    d[2].y = d[1].y + (b[3].y - b[4].y) / 2.0;
    d[3].x = d[0].x;
    d[3].y = d[2].y;
    job.polygon(&d, filled);
    d = [Pointf::default(); 4];
    d[0].x = mid_x(af) + (b[2].x - b[3].x) / 8.0;
    d[0].y = mid_y(&af[1..]) - (b[3].y - b[4].y) * 5.0 / 8.0;
    d[1].x = d[0].x + (b[2].x - b[3].x);
    d[1].y = d[0].y;
    d[2].x = d[1].x;
    d[2].y = d[1].y + (b[3].y - b[4].y) / 2.0;
    d[3].x = d[0].x;
    d[3].y = d[2].y;
    job.polygon(&d, filled);
    d = [Pointf::default(); 4];
    d[0].x = mid_x(af) + (b[2].x - b[3].x) / 8.0;
    d[0].y = mid_y(&af[1..]) + (b[3].y - b[4].y) / 8.0;
    d[1].x = d[0].x + (b[2].x - b[3].x);
    d[1].y = d[0].y;
    d[2].x = d[1].x;
    d[2].y = d[1].y + (b[3].y - b[4].y) / 2.0;
    d[3].x = d[0].x;
    d[3].y = d[2].y;
    job.polygon(&d, filled);
    c[0].x = d[1].x;
    c[0].y = mid_y(&af[1..]);
    c[1].x = af[0].x;
    c[1].y = af[2].y + (af[0].y - af[3].y) / 2.0;
    job.polyline(&c[..2]);
    c[0].x = mid_x(af) - (b[2].x - b[3].x) * 9.0 / 8.0;
    c[0].y = mid_y(&af[1..]);
    c[1].x = af[1].x;
    c[1].y = af[2].y + (af[0].y - af[3].y) / 2.0;
    job.polyline(&c[..2]);
}

fn draw_assembly(job: &mut Drawing, af: &[Pointf], b: &[Pointf], filled: Fill) {
    let mut c = [Pointf::default(); 5];
    let mut d = [Pointf::default(); 4];
    d[0].x = mid_x(af) - (b[2].x - b[3].x);
    d[0].y = mid_y(&af[1..]) + (b[3].y - b[4].y) / 8.0;
    d[1].x = d[0].x + 2.0 * (b[2].x - b[3].x);
    d[1].y = d[0].y;
    d[2].x = d[1].x;
    d[2].y = d[1].y + (b[3].y - b[4].y) / 2.0;
    d[3].x = d[0].x;
    d[3].y = d[2].y;
    job.polygon(&d, filled);
    d = [Pointf::default(); 4];
    d[0].x = mid_x(af) - (b[2].x - b[3].x);
    d[0].y = mid_y(&af[1..]) - (b[3].y - b[4].y) * 5.0 / 8.0;
    d[1].x = d[0].x + 2.0 * (b[2].x - b[3].x);
    d[1].y = d[0].y;
    d[2].x = d[1].x;
    d[2].y = d[1].y + (b[3].y - b[4].y) / 2.0;
    d[3].x = d[0].x;
    d[3].y = d[2].y;
    job.polygon(&d, filled);
    c[0].x = d[1].x;
    c[0].y = mid_y(&af[1..]);
    c[1].x = af[0].x;
    c[1].y = af[2].y + (af[0].y - af[3].y) / 2.0;
    job.polyline(&c[..2]);
    c[0].x = af[1].x;
    c[0].y = mid_y(&af[1..]);
    c[1].x = d[0].x;
    c[1].y = af[2].y + (af[0].y - af[3].y) / 2.0;
    job.polyline(&c[..2]);
}

fn draw_signature(job: &mut Drawing, af: &[Pointf], b: &[Pointf], filled: Fill) {
    let mut c = [Pointf::default(); 5];
    let mut d = [Pointf::default(); 4];
    d[0].x = af[0].x;
    d[0].y = b[1].y - (b[3].y - b[4].y) / 2.0;
    d[1].x = b[3].x;
    d[1].y = b[3].y - (b[3].y - b[4].y) / 2.0;
    d[2].x = af[2].x;
    d[2].y = af[2].y + (b[3].y - b[4].y) / 2.0;
    d[3].x = af[0].x;
    d[3].y = af[2].y + (b[3].y - b[4].y) / 2.0;
    job.polygon(&d, filled);
    c[0].x = af[1].x + (b[2].x - b[3].x) / 4.0;
    c[0].y = mid_y(&af[1..]) + (b[3].y - b[4].y) / 8.0;
    c[1].x = c[0].x + (b[2].x - b[3].x) / 4.0;
    c[1].y = c[0].y - (b[3].y - b[4].y) / 4.0;
    job.polyline(&c[..2]);
    c[0].x = af[1].x + (b[2].x - b[3].x) / 4.0;
    c[0].y = mid_y(&af[1..]) - (b[3].y - b[4].y) / 8.0;
    c[1].x = c[0].x + (b[2].x - b[3].x) / 4.0;
    c[1].y = c[0].y + (b[3].y - b[4].y) / 4.0;
    job.polyline(&c[..2]);
    c[0].x = af[1].x + (b[2].x - b[3].x) / 4.0;
    c[0].y = af[2].y + (b[3].y - b[4].y) * 3.0 / 4.0;
    c[1].x = af[0].x - (b[2].x - b[3].x) / 4.0;
    c[1].y = c[0].y;
    job.polyline(&c[..2]);
}

fn draw_insulator(job: &mut Drawing, af: &[Pointf], b: &[Pointf], filled: Fill) {
    let mut c = [Pointf::default(); 5];
    let mut d = [Pointf::default(); 4];
    d[0].x = mid_x(af) + (b[2].x - b[3].x) / 2.0;
    d[0].y = mid_y(&af[1..]) + (b[2].x - b[3].x) / 2.0;
    d[1].x = d[0].x;
    d[1].y = mid_y(&af[1..]) - (b[2].x - b[3].x) / 2.0;
    d[2].x = mid_x(af) - (b[2].x - b[3].x) / 2.0;
    d[2].y = d[1].y;
    d[3].x = d[2].x;
    d[3].y = d[0].y;
    job.polygon(&d, filled);
    c[0].x = mid_x(af) + (b[2].x - b[3].x) * 3.0 / 4.0;
    c[0].y = mid_y(&af[1..]) + (b[2].x - b[3].x) * 3.0 / 4.0;
    c[1].x = c[0].x;
    c[1].y = mid_y(&af[1..]) - (b[2].x - b[3].x) * 3.0 / 4.0;
    c[2].x = mid_x(af) - (b[2].x - b[3].x) * 3.0 / 4.0;
    c[2].y = c[1].y;
    c[3].x = c[2].x;
    c[3].y = c[0].y;
    c[4] = c[0];
    job.polyline(&c[..5]);
    c[0].x = mid_x(af) + (b[2].x - b[3].x) * 3.0 / 4.0;
    c[0].y = mid_y(&af[1..]);
    c[1].x = af[0].x;
    c[1].y = af[2].y + (af[0].y - af[3].y) / 2.0;
    job.polyline(&c[..2]);
    c[0].x = af[1].x;
    c[0].y = mid_y(&af[1..]);
    c[1].x = mid_x(af) - (b[2].x - b[3].x) * 3.0 / 4.0;
    c[1].y = af[2].y + (af[0].y - af[3].y) / 2.0;
    job.polyline(&c[..2]);
}

fn draw_ribosite(job: &mut Drawing, af: &[Pointf], b: &[Pointf], filled: Fill) {
    let mut c = [Pointf::default(); 5];
    let mut d = [Pointf::default(); 16];
    d[0].x = mid_x(af) + (b[2].x - b[3].x) / 4.0;
    d[0].y = mid_y(&af[1..]) + (b[3].y - b[4].y) / 2.0;
    d[1].x = d[0].x;
    d[1].y = d[0].y + (b[3].y - b[4].y) / 8.0;
    d[2].x = d[0].x - (b[2].x - b[3].x) / 8.0;
    d[2].y = d[1].y + (b[3].y - b[4].y) / 8.0;
    d[3].x = d[0].x;
    d[3].y = d[2].y + (b[3].y - b[4].y) / 8.0;
    d[4].x = d[0].x;
    d[4].y = d[3].y + (b[3].y - b[4].y) / 8.0;
    d[5].x = d[2].x;
    d[5].y = d[4].y;
    d[6].x = mid_x(af);
    d[6].y = d[3].y;
    d[7].x = d[6].x - (b[2].x - b[3].x) / 8.0;
    d[7].y = d[5].y;
    d[8].x = d[7].x - (b[2].x - b[3].x) / 8.0;
    d[8].y = d[7].y;
    d[9].x = d[8].x;
    d[9].y = d[3].y;
    d[10].x = d[8].x + (b[2].x - b[3].x) / 8.0;
    d[10].y = d[2].y;
    d[11].x = d[8].x;
    d[11].y = d[1].y;
    d[12].x = d[8].x;
    d[12].y = d[0].y;
    d[13].x = d[10].x;
    d[13].y = d[12].y;
    d[14].x = d[6].x;
    d[14].y = d[1].y;
    d[15].x = d[2].x;
    d[15].y = d[0].y;
    job.polygon(&d, filled);
    c[0].x = d[14].x;
    c[0].y = mid_y(&af[1..]);
    c[1].x = c[0].x;
    c[1].y = c[0].y + (b[3].y - b[4].y) / 8.0;
    job.polyline(&c[..2]);
    c[0].x = d[14].x;
    c[0].y = mid_y(&af[1..]) + (b[3].y - b[4].y) / 4.0;
    c[1].x = c[0].x;
    c[1].y = c[0].y + (b[3].y - b[4].y) / 8.0;
    job.polyline(&c[..2]);
    c[0].x = af[1].x;
    c[0].y = mid_y(&af[1..]);
    c[1].x = af[0].x;
    c[1].y = af[2].y + (af[0].y - af[3].y) / 2.0;
    job.polyline(&c[..2]);
}

fn draw_rnastab(job: &mut Drawing, af: &[Pointf], b: &[Pointf], filled: Fill) {
    let mut c = [Pointf::default(); 5];
    let mut d = [Pointf::default(); 8];
    d[0].x = mid_x(af) + (b[2].x - b[3].x) / 8.0;
    d[0].y = mid_y(&af[1..]) + (b[3].y - b[4].y) / 2.0;
    d[1].x = d[0].x + (b[2].x - b[3].x) / 8.0;
    d[1].y = d[0].y + (b[3].y - b[4].y) / 8.0;
    d[2].x = d[1].x;
    d[2].y = d[1].y + (b[3].y - b[4].y) / 4.0;
    d[3].x = d[0].x;
    d[3].y = d[2].y + (b[3].y - b[4].y) / 8.0;
    d[4].x = d[3].x - (b[2].x - b[3].x) / 4.0;
    d[4].y = d[3].y;
    d[5].x = d[4].x - (b[2].x - b[3].x) / 8.0;
    d[5].y = d[2].y;
    d[6].x = d[5].x;
    d[6].y = d[1].y;
    d[7].x = d[4].x;
    d[7].y = d[0].y;
    job.polygon(&d, filled);
    c[0].x = mid_x(af);
    c[0].y = mid_y(&af[1..]);
    c[1].x = c[0].x;
    c[1].y = c[0].y + (b[3].y - b[4].y) / 8.0;
    job.polyline(&c[..2]);
    c[0].x = mid_x(af);
    c[0].y = mid_y(&af[1..]) + (b[3].y - b[4].y) / 4.0;
    c[1].x = c[0].x;
    c[1].y = c[0].y + (b[3].y - b[4].y) / 8.0;
    job.polyline(&c[..2]);
    c[0].x = af[1].x;
    c[0].y = mid_y(&af[1..]);
    c[1].x = af[0].x;
    c[1].y = af[2].y + (af[0].y - af[3].y) / 2.0;
    job.polyline(&c[..2]);
}

fn draw_proteasesite(job: &mut Drawing, af: &[Pointf], b: &[Pointf], filled: Fill) {
    let mut c = [Pointf::default(); 5];
    let mut d = [Pointf::default(); 16];
    d[0].x = mid_x(af) + (b[2].x - b[3].x) / 4.0;
    d[0].y = mid_y(&af[1..]) + (b[3].y - b[4].y) / 2.0;
    d[1].x = d[0].x;
    d[1].y = d[0].y + (b[3].y - b[4].y) / 8.0;
    d[2].x = d[0].x - (b[2].x - b[3].x) / 8.0;
    d[2].y = d[1].y + (b[3].y - b[4].y) / 8.0;
    d[3].x = d[0].x;
    d[3].y = d[2].y + (b[3].y - b[4].y) / 8.0;
    d[4].x = d[0].x;
    d[4].y = d[3].y + (b[3].y - b[4].y) / 8.0;
    d[5].x = d[2].x;
    d[5].y = d[4].y;
    d[6].x = mid_x(af);
    d[6].y = d[3].y;
    d[7].x = d[6].x - (b[2].x - b[3].x) / 8.0;
    d[7].y = d[5].y;
    d[8].x = d[7].x - (b[2].x - b[3].x) / 8.0;
    d[8].y = d[7].y;
    d[9].x = d[8].x;
    d[9].y = d[3].y;
    d[10].x = d[8].x + (b[2].x - b[3].x) / 8.0;
    d[10].y = d[2].y;
    d[11].x = d[8].x;
    d[11].y = d[1].y;
    d[12].x = d[8].x;
    d[12].y = d[0].y;
    d[13].x = d[10].x;
    d[13].y = d[12].y;
    d[14].x = d[6].x;
    d[14].y = d[1].y;
    d[15].x = d[2].x;
    d[15].y = d[0].y;
    job.polygon(&d, filled);
    c[0] = d[14];
    c[1].x = c[0].x;
    c[1].y = mid_y(&af[1..]);
    job.polyline(&c[..2]);
    c[0].x = af[1].x;
    c[0].y = mid_y(&af[1..]);
    c[1].x = af[0].x;
    c[1].y = af[2].y + (af[0].y - af[3].y) / 2.0;
    job.polyline(&c[..2]);
}

fn draw_proteinstab(job: &mut Drawing, af: &[Pointf], b: &[Pointf], filled: Fill) {
    let mut c = [Pointf::default(); 5];
    let mut d = [Pointf::default(); 8];
    d[0].x = mid_x(af) + (b[2].x - b[3].x) / 8.0;
    d[0].y = mid_y(&af[1..]) + (b[3].y - b[4].y) / 2.0;
    d[1].x = d[0].x + (b[2].x - b[3].x) / 8.0;
    d[1].y = d[0].y + (b[3].y - b[4].y) / 8.0;
    d[2].x = d[1].x;
    d[2].y = d[1].y + (b[3].y - b[4].y) / 4.0;
    d[3].x = d[0].x;
    d[3].y = d[2].y + (b[3].y - b[4].y) / 8.0;
    d[4].x = d[3].x - (b[2].x - b[3].x) / 4.0;
    d[4].y = d[3].y;
    d[5].x = d[4].x - (b[2].x - b[3].x) / 8.0;
    d[5].y = d[2].y;
    d[6].x = d[5].x;
    d[6].y = d[1].y;
    d[7].x = d[4].x;
    d[7].y = d[0].y;
    job.polygon(&d, filled);
    c[0].x = mid_x(af);
    c[0].y = d[0].y;
    c[1].x = c[0].x;
    c[1].y = mid_y(&af[1..]);
    job.polyline(&c[..2]);
    c[0].x = af[1].x;
    c[0].y = mid_y(&af[1..]);
    c[1].x = af[0].x;
    c[1].y = af[2].y + (af[0].y - af[3].y) / 2.0;
    job.polyline(&c[..2]);
}

fn draw_rpromoter(job: &mut Drawing, af: &[Pointf], b: &[Pointf], filled: Fill) {
    let mut d = [Pointf::default(); 9];
    d[0].x = b[1].x - (b[2].x - b[3].x) / 2.0;
    d[0].y = b[1].y - (b[3].y - b[4].y) / 2.0;
    d[1].x = b[3].x;
    d[1].y = b[3].y - (b[3].y - b[4].y) / 2.0;
    d[2].x = af[2].x;
    d[2].y = af[2].y;
    d[3].x = b[2].x + (b[2].x - b[3].x) / 2.0;
    d[3].y = af[2].y;
    d[4].x = b[2].x + (b[2].x - b[3].x) / 2.0;
    d[4].y = af[2].y + (b[3].y - b[4].y) / 2.0;
    d[5].x = b[1].x - (b[2].x - b[3].x) / 2.0;
    d[5].y = af[2].y + (b[3].y - b[4].y) / 2.0;
    d[6].x = b[1].x - (b[2].x - b[3].x) / 2.0;
    d[6].y = af[3].y;
    d[7].y = af[0].y - (af[0].y - af[3].y) / 2.0;
    d[7].x = af[0].x;
    d[8].y = af[0].y;
    d[8].x = b[1].x - (b[2].x - b[3].x) / 2.0;
    job.polygon(&d, filled);
}

fn draw_rarrow(job: &mut Drawing, af: &[Pointf], b: &[Pointf], filled: Fill) {
    let mut d = [Pointf::default(); 7];
    d[0].x = b[1].x - (b[2].x - b[3].x) / 2.0;
    d[0].y = b[1].y - (b[3].y - b[4].y) / 2.0;
    d[1].x = b[3].x;
    d[1].y = b[3].y - (b[3].y - b[4].y) / 2.0;
    d[2].x = af[2].x;
    d[2].y = af[2].y + (b[3].y - b[4].y) / 2.0;
    d[3].x = b[1].x - (b[2].x - b[3].x) / 2.0;
    d[3].y = af[2].y + (b[3].y - b[4].y) / 2.0;
    d[4].x = b[1].x - (b[2].x - b[3].x) / 2.0;
    d[4].y = af[3].y;
    d[5].y = af[0].y - (af[0].y - af[3].y) / 2.0;
    d[5].x = af[0].x;
    d[6].y = af[0].y;
    d[6].x = b[1].x - (b[2].x - b[3].x) / 2.0;
    job.polygon(&d, filled);
}

fn draw_larrow(job: &mut Drawing, af: &[Pointf], b: &[Pointf], filled: Fill) {
    let mut d = [Pointf::default(); 7];
    d[0].x = af[0].x;
    d[0].y = af[0].y - (b[3].y - b[4].y) / 2.0;
    d[1].x = b[2].x + (b[2].x - b[3].x) / 2.0;
    d[1].y = af[0].y - (b[3].y - b[4].y) / 2.0;
    d[2].x = b[2].x + (b[2].x - b[3].x) / 2.0;
    d[2].y = b[2].y;
    d[3].x = af[1].x;
    d[3].y = af[1].y - (af[1].y - af[2].y) / 2.0;
    d[4].x = b[2].x + (b[2].x - b[3].x) / 2.0;
    d[4].y = af[2].y;
    d[5].y = af[2].y + (b[3].y - b[4].y) / 2.0;
    d[5].x = b[2].x + (b[2].x - b[3].x) / 2.0;
    d[6].y = af[3].y + (b[3].y - b[4].y) / 2.0;
    d[6].x = af[0].x;
    job.polygon(&d, filled);
}

fn draw_lpromoter(job: &mut Drawing, af: &[Pointf], b: &[Pointf], filled: Fill) {
    let mut d = [Pointf::default(); 9];
    d[0].x = af[0].x;
    d[0].y = af[0].y - (b[3].y - b[4].y) / 2.0;
    d[1].x = b[2].x + (b[2].x - b[3].x) / 2.0;
    d[1].y = af[0].y - (b[3].y - b[4].y) / 2.0;
    d[2].x = b[2].x + (b[2].x - b[3].x) / 2.0;
    d[2].y = b[2].y;
    d[3].x = af[1].x;
    d[3].y = af[1].y - (af[1].y - af[2].y) / 2.0;
    d[4].x = b[2].x + (b[2].x - b[3].x) / 2.0;
    d[4].y = af[2].y;
    d[5].y = af[2].y + (b[3].y - b[4].y) / 2.0;
    d[5].x = b[2].x + (b[2].x - b[3].x) / 2.0;
    d[6].y = af[3].y + (b[3].y - b[4].y) / 2.0;
    d[6].x = b[1].x - (b[2].x - b[3].x) / 2.0;
    d[7].x = b[1].x - (b[2].x - b[3].x) / 2.0;
    d[7].y = af[3].y;
    d[8].x = af[3].x;
    d[8].y = af[3].y;
    job.polygon(&d, filled);
}
