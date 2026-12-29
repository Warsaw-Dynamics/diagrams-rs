/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, lib/label/rectangle.c.

use crate::graph::{GvError, GvResult};
use crate::pathplan::cmath::fmin;

/// `Rect_t`: low x, low y, high x, high y.
#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub(super) struct Rect {
    pub boundary: [f64; 4],
}

const NUMDIMS: usize = 2;

impl Rect {
    fn is_undefined(&self) -> bool {
        self.boundary[0] > self.boundary[NUMDIMS]
    }

    /// `NullRect`: its first low side is higher than the opposite side, which stands for an undefined rectangle.
    pub fn null() -> Self {
        Self {
            boundary: [1.0, 0.0, -1.0, 0.0],
        }
    }

    /// `RectArea`
    pub fn area(&self) -> GvResult<u64> {
        if self.is_undefined() {
            return Ok(0);
        }
        let mut area: u64 = 1;
        for i in 0..NUMDIMS {
            let dim = (self.boundary[i + NUMDIMS] - self.boundary[i]) as u64;
            if dim == 0 {
                return Ok(0);
            }
            if u64::MAX / dim < area {
                return Err(GvError::Failed(
                    "label: area too large for rtree".to_owned(),
                ));
            }
            area *= dim;
        }
        Ok(area)
    }

    /// `CombineRect`
    pub fn combine(&self, rr: &Self) -> Self {
        if self.is_undefined() {
            return *rr;
        }
        if rr.is_undefined() {
            return *self;
        }
        // C takes the minimum of the high sides too, so the result does not cover both. It decides which labels a search
        // finds, so it stays.
        Self {
            boundary: std::array::from_fn(|i| fmin(self.boundary[i], rr.boundary[i])),
        }
    }

    /// `Overlap`
    pub fn overlaps(&self, s: &Self) -> bool {
        (0..NUMDIMS).all(|i| {
            let j = i + NUMDIMS;
            !(self.boundary[i] > s.boundary[j] || s.boundary[i] > self.boundary[j])
        })
    }
}
