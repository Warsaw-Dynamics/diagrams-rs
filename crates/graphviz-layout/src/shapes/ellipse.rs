/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, common/ellipse.c: a sector of an ellipse as cubic curves.
//!
//! Copyright (c) 2012 AT&T Intellectual Property
//! All rights reserved. This program and the accompanying materials
//! are made available under the terms of the Eclipse Public License v2.0
//! which accompanies this distribution, and is available at
//! https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
//!
//! Contributors: Details at https://graphviz.org
//!
//! This code is derived from the Java implementation by Luc Maisonobe
//! Copyright (c) 2003-2004, Luc Maisonobe
//! All rights reserved.
//!
//! Redistribution and use in source and binary forms, with
//! or without modification, are permitted provided that
//! the following conditions are met:
//!
//! Redistributions of source code must retain the
//! above copyright notice, this list of conditions and
//! the following disclaimer.
//! Redistributions in binary form must reproduce the
//! above copyright notice, this list of conditions and
//! the following disclaimer in the documentation
//! and/or other materials provided with the
//! distribution.
//! Neither the names of spaceroots.org, spaceroots.com
//! nor the names of their contributors may be used to
//! endorse or promote products derived from this
//! software without specific prior written permission.
//!
//! THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND
//! CONTRIBUTORS "AS IS" AND ANY EXPRESS OR IMPLIED
//! WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED
//! WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A
//! PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL
//! THE COPYRIGHT OWNER OR CONTRIBUTORS BE LIABLE FOR ANY
//! DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR
//! CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO,
//! PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF
//! USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION)
//! HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER
//! IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING
//! NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE
//! USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE
//! POSSIBILITY OF SUCH DAMAGE.

use crate::model::Pointf;
use crate::shapes::geom::pointf;
use std::f64::consts::PI;

const TWOPI: f64 = 2.0 * PI;

struct Ellipse {
    center: Pointf,
    /// Semi-major and semi-minor axes.
    a: f64,
    b: f64,
    /// Start and end angles of the arc.
    eta1: f64,
    eta2: f64,
}

impl Ellipse {
    fn new(center: Pointf, (a, b): (f64, f64), (lambda1, lambda2): (f64, f64)) -> Self {
        let eta1 = (lambda1.sin() / b).atan2(lambda1.cos() / a);
        let mut eta2 = (lambda2.sin() / b).atan2(lambda2.cos() / a);
        // make sure we have eta1 <= eta2 <= eta1 + 2*PI
        eta2 -= TWOPI * ((eta2 - eta1) / TWOPI).floor();
        // the preceding correction fails if we have exactly eta2 - eta1 = 2*PI
        // it reduces the interval to zero length
        if lambda2 - lambda1 > PI && eta2 - eta1 < PI {
            eta2 += TWOPI;
        }
        Self {
            center,
            a,
            b,
            eta1,
            eta2,
        }
    }
}

type Coefficients = [[[f64; 4]; 4]; 2];

/// For error estimation where 0 < b/a < 1/4.
const COEFFS3_LOW: Coefficients = [
    [
        [3.85268, -21.229, -0.330434, 0.0127842],
        [-1.61486, 0.706564, 0.225945, 0.263682],
        [-0.910164, 0.388383, 0.00551445, 0.00671814],
        [-0.630184, 0.192402, 0.0098871, 0.0102527],
    ],
    [
        [-0.162211, 9.94329, 0.13723, 0.0124084],
        [-0.253135, 0.00187735, 0.0230286, 0.01264],
        [-0.0695069, -0.0437594, 0.0120636, 0.0163087],
        [-0.0328856, -0.00926032, -0.00173573, 0.00527385],
    ],
];

/// For error estimation where 1/4 <= b/a <= 1.
const COEFFS3_HIGH: Coefficients = [
    [
        [0.0899116, -19.2349, -4.11711, 0.183362],
        [0.138148, -1.45804, 1.32044, 1.38474],
        [0.230903, -0.450262, 0.219963, 0.414038],
        [0.0590565, -0.101062, 0.0430592, 0.0204699],
    ],
    [
        [0.0164649, 9.89394, 0.0919496, 0.00760802],
        [0.0191603, -0.0322058, 0.0134667, -0.0825018],
        [0.0156192, -0.017535, 0.00326508, -0.228157],
        [-0.0236752, 0.0405821, -0.0173086, 0.176187],
    ],
];

/// Safety factor to convert the "best" error approximation into a "max bound" error.
const SAFETY3: [f64; 4] = [0.001, 4.98, 0.207, 0.0067];

fn rational_function(x: f64, c: &[f64; 4]) -> f64 {
    (x * (x * c[0] + c[1]) + c[2]) / (x + c[3])
}

fn estimate_error(ep: &Ellipse, eta_a: f64, eta_b: f64) -> f64 {
    let eta = 0.5 * (eta_a + eta_b);
    let x = ep.b / ep.a;
    let d_eta = eta_b - eta_a;
    let (cos2, cos4, cos6) = ((2.0 * eta).cos(), (4.0 * eta).cos(), (6.0 * eta).cos());
    let coeffs = if x < 0.25 {
        &COEFFS3_LOW
    } else {
        &COEFFS3_HIGH
    };
    let sum = |c: &[[f64; 4]; 4]| {
        rational_function(x, &c[0])
            + cos2 * rational_function(x, &c[1])
            + cos4 * rational_function(x, &c[2])
            + cos6 * rational_function(x, &c[3])
    };
    let (c0, c1) = (sum(&coeffs[0]), sum(&coeffs[1]));
    rational_function(x, &SAFETY3) * ep.a * (c0 + c1 * d_eta).exp()
}

fn line_to(path: &mut Vec<Pointf>, p: Pointf) {
    let last = path.last().copied().unwrap_or(p);
    path.extend([last, p, p]);
}

/// `genEllipticPath`
fn elliptic_path(ep: &Ellipse) -> Vec<Pointf> {
    const THRESHOLD: f64 = 0.00001;
    // find the number of Bézier curves needed
    let mut found = false;
    let mut n = 1;
    while !found && n < 1024 {
        let diff_eta = (ep.eta2 - ep.eta1) / f64::from(n);
        if diff_eta <= 0.5 * PI {
            let mut eta_one = ep.eta1;
            found = true;
            for _ in 0..n {
                let eta_a = eta_one;
                eta_one += diff_eta;
                found = estimate_error(ep, eta_a, eta_one) <= THRESHOLD;
                if !found {
                    break;
                }
            }
        }
        n <<= 1;
    }

    let d_eta = (ep.eta2 - ep.eta1) / f64::from(n);
    let mut eta_b = ep.eta1;
    let at = |eta: f64| {
        let (cos, sin) = (eta.cos(), eta.sin());
        let point = pointf(ep.center.x + ep.a * cos, ep.center.y + ep.b * sin);
        (point, pointf(-(ep.a * sin), ep.b * cos))
    };
    let (mut b, mut b_dot) = at(eta_b);
    let mut path = vec![ep.center];
    line_to(&mut path, b);

    let t = (0.5 * d_eta).tan();
    let alpha = d_eta.sin() * ((4.0 + 3.0 * t * t).sqrt() - 1.0) / 3.0;
    for _ in 0..n {
        let (a, a_dot) = (b, b_dot);
        eta_b += d_eta;
        (b, b_dot) = at(eta_b);
        path.extend([
            pointf(a.x + alpha * a_dot.x, a.y + alpha * a_dot.y),
            pointf(b.x - alpha * b_dot.x, b.y - alpha * b_dot.y),
            b,
        ]);
    }
    line_to(&mut path, ep.center);
    path
}

/// `ellipticWedge`: the control points of the arc between two angles, with lines to the center at both ends.
pub(crate) fn elliptic_wedge(center: Pointf, semi: (f64, f64), angles: (f64, f64)) -> Vec<Pointf> {
    elliptic_path(&Ellipse::new(center, semi, angles))
}
