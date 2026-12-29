/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, dotgen/acyclic.c: break cycles in a directed graph by depth-first search.

use super::fastgr::{delete_fast_edge, find_fast_edge, merge_oneway, virtual_edge};
use crate::graph::{Gv, GvResult};
use crate::model::{EdgeId, GraphId, NodeId};

pub fn reverse_edge(gv: &mut Gv, e: EdgeId) -> GvResult<()> {
    delete_fast_edge(gv, e);
    let (tail, head) = (gv.agtail(e), gv.aghead(e));
    match find_fast_edge(gv, head, tail) {
        Some(f) => merge_oneway(gv, e, f),
        None => {
            virtual_edge(gv, head, tail, Some(e))?;
        }
    }
    Ok(())
}

fn dfs(gv: &mut Gv, n: NodeId) -> GvResult<()> {
    if gv[n].mark != 0 {
        return Ok(());
    }
    gv[n].mark = 1;
    gv[n].onstack = true;
    // The lists change while we walk them, so the position is kept and the list read again.
    let mut stack = vec![(n, 0)];
    while let Some((n, i)) = stack.last_mut() {
        let Some(&e) = gv[*n].out.get(*i) else {
            gv[*n].onstack = false;
            stack.pop();
            continue;
        };
        let w = gv.aghead(e);
        if gv[w].onstack {
            reverse_edge(gv, e)?;
            continue;
        }
        *i += 1;
        if gv[w].mark == 0 {
            gv[w].mark = 1;
            gv[w].onstack = true;
            stack.push((w, 0));
        }
    }
    Ok(())
}

pub fn acyclic(gv: &mut Gv, g: GraphId) -> GvResult<()> {
    for c in 0..gv[g].comp.len() {
        gv[g].nlist = gv[g].comp[c];
        let nodes: Vec<NodeId> = crate::ns::fast_nodes(gv, g).collect();
        for &n in &nodes {
            gv[n].mark = 0;
        }
        for &n in &nodes {
            dfs(gv, n)?;
        }
    }
    Ok(())
}
