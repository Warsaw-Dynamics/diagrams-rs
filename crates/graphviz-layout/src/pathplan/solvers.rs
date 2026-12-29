/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, lib/pathplan/solvers.c: roots of polynomials up to degree three.

use std::f64::consts::PI;

const EPS: f64 = 1E-7;

/// The value `solve3` returns when every number is a root.
pub(super) const EVERYWHERE: usize = 4;

fn aeq0(x: f64) -> bool {
    x < EPS && x > -EPS
}

// `f64::cbrt` rounds correctly, the `cbrt` of glibc is often one unit in the last place off. So roots can differ in the last
// bits from those of a C build; no spline in 25000 generated ones did.

/// Writes the real roots of `coeff[3]*x^3 + .. + coeff[0]` and returns how many there are, or [`EVERYWHERE`].
pub(super) fn solve3(coeff: &[f64; 4], roots: &mut [f64; 3]) -> usize {
    let (a, b, c, d) = (coeff[3], coeff[2], coeff[1], coeff[0]);
    if aeq0(a) {
        return solve2(coeff, roots);
    }
    let b_over_3a = b / (3.0 * a);
    let c_over_a = c / a;
    let d_over_a = d / a;

    let mut p = b_over_3a * b_over_3a;
    let q = 2.0 * b_over_3a * p - b_over_3a * c_over_a + d_over_a;
    p = c_over_a / 3.0 - p;
    let disc = q * q + 4.0 * p * p * p;

    let rootn;
    if disc < 0.0 {
        let r = 0.5 * (-disc + q * q).sqrt();
        let theta = (-disc).sqrt().atan2(-q);
        let temp = 2.0 * r.cbrt();
        roots[0] = temp * (theta / 3.0).cos();
        roots[1] = temp * ((theta + PI + PI) / 3.0).cos();
        roots[2] = temp * ((theta - PI - PI) / 3.0).cos();
        rootn = 3;
    } else {
        let alpha = 0.5 * (disc.sqrt() - q);
        let beta = -q - alpha;
        roots[0] = alpha.cbrt() + beta.cbrt();
        if disc > 0.0 {
            rootn = 1;
        } else {
            roots[2] = -0.5 * roots[0];
            roots[1] = roots[2];
            rootn = 3;
        }
    }

    for root in &mut roots[..rootn] {
        *root -= b_over_3a;
    }
    rootn
}

fn solve2(coeff: &[f64; 4], roots: &mut [f64; 3]) -> usize {
    let (a, b, c) = (coeff[2], coeff[1], coeff[0]);
    if aeq0(a) {
        return solve1(coeff, roots);
    }
    let b_over_2a = b / (2.0 * a);
    let c_over_a = c / a;

    let disc = b_over_2a * b_over_2a - c_over_a;
    if disc < 0.0 {
        return 0;
    } else if disc > 0.0 {
        roots[0] = -b_over_2a + disc.sqrt();
        roots[1] = -2.0 * b_over_2a - roots[0];
        return 2;
    }
    roots[0] = -b_over_2a;
    1
}

fn solve1(coeff: &[f64; 4], roots: &mut [f64; 3]) -> usize {
    let (a, b) = (coeff[1], coeff[0]);
    if aeq0(a) {
        return if aeq0(b) { EVERYWHERE } else { 0 };
    }
    roots[0] = -b / a;
    1
}
