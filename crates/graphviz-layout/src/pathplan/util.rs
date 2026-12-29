/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, lib/pathplan/util.c.

use super::Ppoint;

/// The polyline as a spline whose curves are straight.
pub(crate) fn make_polyline(line: &[Ppoint]) -> Vec<Ppoint> {
    let mut ispline = Vec::with_capacity(line.len() * 3);
    for (i, &p) in line.iter().enumerate() {
        let copies = if i == 0 || i + 1 == line.len() { 2 } else { 3 };
        ispline.extend(std::iter::repeat_n(p, copies));
    }
    ispline
}
