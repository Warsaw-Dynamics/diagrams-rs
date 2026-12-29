/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, pack/ccomps.c: the connected components of a graph.

use std::collections::{HashMap, HashSet};

use crate::graph::{Gv, GvResult};
use crate::model::{AgStr, GraphId, NodeId};

/// The components `cccomps` finds, as subgraphs of the graph.
pub(crate) struct Components {
    pub(crate) ccs: Vec<GraphId>,
    /// `mapClust`: the real cluster for each cluster in a component
    orig: HashMap<GraphId, GraphId>,
}

impl Components {
    /// `mapClust`
    pub(crate) fn map_clust(&self, cl: GraphId) -> GraphId {
        self.orig.get(&cl).copied().unwrap_or(cl)
    }
}

/// What a node of the derived graph stands for.
#[derive(Clone, Copy)]
enum Member {
    Cluster(GraphId),
    Node(NodeId),
}

/// The derived graph, where nodes correspond to top-level nodes or clusters, and there is an edge if there is an edge in g
/// between any nodes in the respective clusters.
#[derive(Default)]
struct Derived {
    /// in creation order
    members: Vec<Member>,
    neighbors: Vec<HashSet<usize>>,
    /// The nodes are found by name, so a cluster takes the place of an earlier one with the same name.
    names: HashMap<AgStr, usize>,
    /// `dnodeOf`
    of_node: HashMap<NodeId, usize>,
}

impl Derived {
    fn set_member(&mut self, name: &AgStr, member: Member) -> usize {
        if let Some(&known) = self.names.get(name) {
            self.members[known] = member;
            return known;
        }
        self.names.insert(name.clone(), self.members.len());
        self.members.push(member);
        self.neighbors.push(HashSet::new());
        self.members.len() - 1
    }

    /// Construct nodes in derived graph corresponding top-level clusters. Since a cluster might be wrapped in a subgraph, we
    /// need to traverse down into the tree of subgraphs
    fn derive_clusters(&mut self, gv: &mut Gv, g: GraphId) {
        for subg in gv.agsubgs(g).to_vec() {
            if !gv.is_a_cluster(subg) {
                self.derive_clusters(gv, subg);
                continue;
            }
            let name = gv.agnameof_graph(subg).clone();
            let dn = self.set_member(&name, Member::Cluster(subg));
            for n in gv.agnodes(subg) {
                if self.of_node.insert(n, dn).is_some() {
                    let node = gv.agnameof(n).as_str().to_owned();
                    gv.warn(format!(
                        "node \"{node}\" belongs to two non-nested clusters, one is \"{}\"",
                        name.as_str()
                    ));
                }
            }
        }
    }

    fn derive_graph(gv: &mut Gv, g: GraphId) -> Self {
        let mut dg = Self::default();
        dg.derive_clusters(gv, g);
        let nodes = gv.agnodes(g);
        for &n in &nodes {
            if !dg.of_node.contains_key(&n) {
                let dn = dg.set_member(&AgStr::text(gv.agnameof(n)), Member::Node(n));
                dg.of_node.insert(n, dn);
            }
        }
        for n in nodes {
            for e in gv.agoutedges(g, n) {
                if let (Some(&tl), Some(&hd)) = (dg.of_node.get(&n), dg.of_node.get(&gv.aghead(e)))
                    && hd != tl
                {
                    dg.neighbors[tl].insert(hd);
                    dg.neighbors[hd].insert(tl);
                }
            }
        }
        dg
    }

    /// The members connected with `start` that are not marked yet.
    fn component(&self, start: usize, marks: &mut [bool]) -> Vec<Member> {
        let mut found = Vec::new();
        let mut stack = vec![start];
        marks[start] = true;
        while let Some(dn) = stack.pop() {
            found.push(self.members[dn]);
            for &other in &self.neighbors[dn] {
                if !std::mem::replace(&mut marks[other], true) {
                    stack.push(other);
                }
            }
        }
        found
    }
}

/// Whether a subgraph is copied inside of the copy of a cluster.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Within {
    Cluster,
    Graph,
}

/// Makes the subgraphs of the components.
struct Projection<'a> {
    gv: &'a mut Gv,
    /// `GD_cc_subg`
    cc_subgs: HashSet<GraphId>,
    orig: HashMap<GraphId, GraphId>,
}

impl Projection<'_> {
    /// If any nodes of subg are in g, create a subgraph of g and fill it with all nodes of subg in g and their induced edges in
    /// subg. Copy the attributes of subg to g. Return the subgraph. If not, return none.
    /// If subg is a cluster, the new subgraph is mapped to it.
    fn project(&mut self, subg: GraphId, g: GraphId, within: Within) -> GvResult<Option<GraphId>> {
        let gv = &mut *self.gv;
        // C looks the nodes up by their names. That fails for those that start with "%": agread forgets such names.
        let is_found = |n: NodeId| gv.agcontains(g, n) && !gv.agnameof(n).as_str().starts_with('%');
        let members: Vec<NodeId> = gv
            .agnodes(subg)
            .into_iter()
            .filter(|&n| is_found(n))
            .collect();
        if members.is_empty() && within == Within::Graph {
            return Ok(None);
        }
        let name = gv.agnameof_graph(subg).clone();
        let proj = gv.agsubg(g, Some(&name))?;
        for n in members {
            gv.agsubnode(proj, n);
        }
        gv.node_induce(proj, subg);
        gv.agcopyattr(subg, proj);
        if gv.is_a_cluster(proj) {
            self.orig.insert(proj, subg);
        }
        Ok(Some(proj))
    }

    /// Project subgraphs of root graph on subgraph. If non-empty, add to subgraph.
    fn induce(&mut self, root: GraphId, g: GraphId, within: Within) -> GvResult<()> {
        for subg in self.gv.agsubgs(root).to_vec() {
            if self.cc_subgs.contains(&subg) {
                continue;
            }
            if let Some(proj) = self.project(subg, g, within)? {
                let within = if self.gv.is_a_cluster(subg) {
                    Within::Cluster
                } else {
                    within
                };
                self.induce(subg, proj, within)?;
            }
        }
        Ok(())
    }
}

/// Decompose g into "connected" components, where nodes are connected either by an edge or by being in the same cluster. The
/// components are returned as subgraphs of g with names that start with "_cc_".
/// Note that cluster subgraph of the main graph, corresponding to a component, is cloned within the subgraph.
pub(crate) fn cccomps(gv: &mut Gv, g: GraphId) -> GvResult<Components> {
    let dg = Derived::derive_graph(gv, g);
    let mut marks = vec![false; dg.members.len()];
    let mut ccs = Vec::new();
    let mut projection = Projection {
        gv,
        cc_subgs: HashSet::new(),
        orig: HashMap::new(),
    };
    for dn in 0..dg.members.len() {
        if marks[dn] {
            continue;
        }
        let gv = &mut *projection.gv;
        gv.poll()?;
        let out = gv.agsubg(g, Some(&format!("_cc_{}", ccs.len())))?;
        for member in dg.component(dn, &mut marks) {
            match member {
                Member::Node(n) => gv.agsubnode(out, n),
                Member::Cluster(clust) => {
                    for n in gv.agnodes(clust) {
                        gv.agsubnode(out, n);
                    }
                }
            }
        }
        gv.node_induce(out, g);
        projection.cc_subgs.insert(out);
        projection.induce(g, out, Within::Graph)?;
        ccs.push(out);
    }
    Ok(Components {
        ccs,
        orig: projection.orig,
    })
}
