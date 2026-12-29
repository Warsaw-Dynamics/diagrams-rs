/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, "shape_clip" of common/splines.c.

use super::geom::{add_pointf, sub_pointf};
use super::utils::bezier_clip;
use super::{InsideContext, NodeView};
use crate::graph::Gv;
use crate::model::{NodeId, Pointf};

/// "shape_clip": cuts off the part of the curve that lies in the node.
pub(crate) fn shape_clip(gv: &Gv, n: NodeId, curve: &mut [Pointf; 4]) {
    let Some(view) = NodeView::new(gv, n) else {
        return;
    };
    let centre = gv[n].coord;
    let mut context = InsideContext::default();
    let mut c = curve.map(|p| sub_pointf(p, centre));
    let left_inside = view.inside(&mut context, c[0]);
    bezier_clip(&mut |p| view.inside(&mut context, p), &mut c, left_inside);
    *curve = c.map(|p| add_pointf(p, centre));
}
