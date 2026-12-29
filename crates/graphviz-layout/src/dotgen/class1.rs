/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, dotgen/class1.c: classify edges for rank assignment.

use super::cluster::mark_clusters;
use super::fastgr::{find_fast_edge, merge_oneway, virtual_edge, virtual_node};
use super::position::make_aux_edge;
use crate::graph::{Gv, GvResult, mapbool};
use crate::model::{CL_BACK, EdgeId, GraphId, NodeId, SLACKNODE};

pub fn nonconstraint_edge(gv: &Gv, e: EdgeId) -> bool {
    gv.late_nnstring(e, gv.syms.e_constr)
        .is_some_and(|constr| !mapbool(constr))
}

/// The rank of `n` in its cluster, 0 outside of clusters.
fn rank_in_cluster(gv: &Gv, n: NodeId) -> i32 {
    let leader = gv[n].clust.and_then(|clust| gv[clust].leader);
    leader.map_or(0, |leader| gv[n].rank.wrapping_sub(gv[leader].rank))
}

fn interclust1(gv: &mut Gv, g: GraphId, t: NodeId, h: NodeId, e: EdgeId) -> GvResult<()> {
    let t_rank = rank_in_cluster(gv, gv.agtail(e));
    let h_rank = rank_in_cluster(gv, gv.aghead(e));
    let offset = gv[e].minlen.wrapping_add(t_rank).wrapping_sub(h_rank);
    let (t_len, h_len) = if offset > 0 {
        (0, offset)
    } else {
        (offset.wrapping_neg(), 0)
    };

    let v = virtual_node(gv, g)?;
    gv[v].node_type = SLACKNODE;
    let t0 = gv.uf_find(t);
    let h0 = gv.uf_find(h);
    let weight = gv[e].weight;
    let rt = make_aux_edge(gv, v, t0, f64::from(t_len), weight.wrapping_mul(CL_BACK))?;
    let rh = make_aux_edge(gv, v, h0, f64::from(h_len), weight)?;
    gv[rt].to_orig = Some(e);
    gv[rh].to_orig = Some(e);
    Ok(())
}

pub fn class1(gv: &mut Gv, g: GraphId) -> GvResult<()> {
    mark_clusters(gv, g);
    for n in gv.agnodes(g) {
        for e in gv.agoutedges(g, n) {
            // skip edges already processed and edges that we want to ignore in this phase
            if gv[e].to_virt.is_some() || nonconstraint_edge(gv, e) {
                continue;
            }
            let (tail, head) = (gv.agtail(e), gv.aghead(e));
            let t = gv.uf_find(tail);
            let h = gv.uf_find(head);

            // skip self, flat, and intra-cluster edges
            if t == h {
                continue;
            }
            // inter-cluster edges require special treatment
            if gv[t].clust.is_some() || gv[h].clust.is_some() {
                interclust1(gv, g, tail, head, e)?;
                continue;
            }
            match find_fast_edge(gv, t, h) {
                Some(rep) => merge_oneway(gv, e, rep),
                None => {
                    virtual_edge(gv, t, h, Some(e))?;
                }
            }
        }
    }
    Ok(())
}
