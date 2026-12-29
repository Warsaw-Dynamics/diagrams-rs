/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! The fast graph lists of dot: `elist` functions of dotgen/fastgr.c that work on one list.

use crate::model::{EdgeId, Elist};

/// `zapinlist`: removes `e` and fills the hole with the last member of the list.
pub fn zapinlist(list: &mut Elist, e: EdgeId) {
    if let Some(at) = list.iter().position(|&f| f == e) {
        list.swap_remove(at);
    }
}

/// `safe_list_append`: appends `e` only if it is not already a member.
pub fn safe_list_append(list: &mut Elist, e: EdgeId) {
    if !list.contains(&e) {
        list.push(e);
    }
}
