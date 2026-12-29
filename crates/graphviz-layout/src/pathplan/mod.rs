/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, lib/pathplan: shortest paths in polygons and smooth curves along them.

pub(crate) mod cmath;
mod route;
mod shortest;
mod solvers;
mod triang;
mod util;

pub(crate) use route::proutespline;
pub(crate) use shortest::pshortestpath;
pub(crate) use util::make_polyline;

/// `Ppoint_t` and `Pvector_t`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Ppoint {
    pub(crate) x: f64,
    pub(crate) y: f64,
}

/// `Pedge_t`, a barrier segment.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Pedge {
    pub(crate) a: Ppoint,
    pub(crate) b: Ppoint,
}

/// Why a path could not be computed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PathplanError {
    /// The polygon has fewer than three distinct corners, or the input has no finite coordinates.
    Degenerate,
    /// The source point is in no triangle of the polygon.
    SourceOutside,
    /// The destination point is in no triangle of the polygon.
    DestinationOutside,
    /// The caller asked to stop.
    Cancelled,
}

impl std::fmt::Display for PathplanError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Degenerate => "path planning: the polygon or path is degenerate",
            Self::SourceOutside => "path planning: source point not in any triangle",
            Self::DestinationOutside => "path planning: destination point not in any triangle",
            Self::Cancelled => "path planning: cancelled",
        })
    }
}

impl std::error::Error for PathplanError {}

#[cfg(test)]
mod tests;
