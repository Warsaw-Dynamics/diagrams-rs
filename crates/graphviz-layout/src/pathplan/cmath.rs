/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Functions of the C library and conversions that differ from those of Rust.

pub(crate) use crate::model::{c_int as to_int, fmax, fmin};

/// `srand48` and `drand48`
pub(crate) struct Rand48(u64);

impl Rand48 {
    pub fn new(seed: u32) -> Self {
        Self(u64::from(seed) << 16 | 0x330E)
    }

    pub fn next(&mut self) -> f64 {
        const MASK: u64 = (1 << 48) - 1;
        self.0 = self.0.wrapping_mul(0x5_DEEC_E66D).wrapping_add(0xB) & MASK;
        self.0 as f64 / (1_u64 << 48) as f64
    }
}
