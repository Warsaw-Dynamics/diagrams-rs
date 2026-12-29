/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, dotgen/aspect.c. The feature is disabled there; only its warning is left.

use crate::graph::{Gv, strtod};
use crate::model::GraphId;

pub fn set_aspect_attr(gv: &mut Gv, g: GraphId) {
    if gv.agget(g, "aspect").is_some_and(|p| strtod(p).1 > 0) {
        gv.warn("the aspect attribute has been disabled due to implementation flaws - attribute ignored.");
    }
}
