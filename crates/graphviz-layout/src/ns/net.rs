/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! The part of the nodes and edges of a fast graph that the network simplex reads and writes, close together in memory.
use crate::graph::{Gv, GvError, GvResult};
use crate::model::{AgStr, EdgeId, Elist, GraphId, NodeId};
use std::ops::{Index, IndexMut};

/// A copy of the fast graph of `graph`. Its ids count its own nodes and edges.
pub(super) struct Net<'a> {
    gv: &'a mut Gv,
    graph: GraphId,
    /// the first nodes are those of `GD_nlist`; others only are at the ends of their edges
    members: usize,
    nodes: Vec<NetNode>,
    edges: Vec<NetEdge>,
}

/// Fields as in `NodeInfo`.
pub(super) struct NetNode {
    pub rank: i32,
    pub low: i32,
    pub lim: i32,
    pub par: Option<EdgeId>,
    pub subtree: u32,
    pub priority: i32,
    pub mark: usize,
    pub in_: Elist,
    pub out: Elist,
    pub tree_in: Elist,
    pub tree_out: Elist,
    pub node_type: i8,
    origin: NodeId,
}

/// Fields as in `EdgeInfo`.
pub(super) struct NetEdge {
    tail: NodeId,
    head: NodeId,
    pub minlen: i32,
    pub weight: i32,
    pub cutvalue: i32,
    pub tree_index: i32,
    origin: EdgeId,
}

fn too_large() -> GvError {
    GvError::Limit("the nodes and edges of a network simplex".to_owned())
}

impl<'a> Net<'a> {
    pub(super) fn load(gv: &'a mut Gv, graph: GraphId) -> GvResult<Self> {
        let members: Vec<NodeId> = super::fast_nodes(gv, graph).collect();
        let nodes = Vec::with_capacity(members.len());
        let mut net = Net {
            gv,
            graph,
            members: members.len(),
            nodes,
            edges: Vec::new(),
        };
        for n in members {
            net.load_node(n)?;
        }
        let mut next = 0;
        while let Some(node) = net.nodes.get(next) {
            let origin = node.origin;
            let in_ = net.load_list(origin, |info| &info.in_)?;
            let out = net.load_list(origin, |info| &info.out)?;
            net.nodes[next].in_ = in_;
            net.nodes[next].out = out;
            next += 1;
        }
        Ok(net)
    }

    /// The own id of a node. While loading, `priority` says where in `nodes` it is.
    fn load_node(&mut self, n: NodeId) -> GvResult<NodeId> {
        let slot = self.gv[n].priority as usize;
        if self.nodes.get(slot).is_some_and(|node| node.origin == n) {
            return NodeId::new(slot).ok_or_else(too_large);
        }
        let slot = self.nodes.len();
        let info = &mut self.gv[n];
        self.nodes.push(NetNode {
            rank: info.rank,
            low: info.low,
            lim: info.lim,
            par: None,
            subtree: info.subtree,
            priority: info.priority,
            mark: info.mark,
            in_: Vec::new(),
            out: Vec::new(),
            tree_in: Vec::new(),
            tree_out: Vec::new(),
            node_type: info.node_type,
            origin: n,
        });
        info.priority = slot as i32;
        NodeId::new(slot).ok_or_else(too_large)
    }

    fn load_list(
        &mut self,
        n: NodeId,
        list: fn(&crate::model::NodeInfo) -> &Elist,
    ) -> GvResult<Elist> {
        let len = list(&self.gv[n]).len();
        let mut own = Vec::with_capacity(len);
        for i in 0..len {
            let e = list(&self.gv[n])[i];
            own.push(self.load_edge(e)?);
        }
        Ok(own)
    }

    /// The own id of an edge. While loading, `tree_index` says where in `edges` it is.
    fn load_edge(&mut self, e: EdgeId) -> GvResult<EdgeId> {
        let slot = self.gv[e].tree_index as usize;
        if self
            .edges
            .get(slot)
            .is_some_and(|edge| edge.origin == e.out_half())
        {
            return same_half(slot, e);
        }
        let slot = self.edges.len();
        let (tail, head) = (self.gv.agtail(e), self.gv.aghead(e));
        let (tail, head) = (self.load_node(tail)?, self.load_node(head)?);
        let info = &mut self.gv[e];
        self.edges.push(NetEdge {
            tail,
            head,
            minlen: info.minlen,
            weight: info.weight,
            cutvalue: info.cutvalue,
            tree_index: info.tree_index,
            origin: e.out_half(),
        });
        info.tree_index = slot as i32;
        same_half(slot, e)
    }

    /// Writes everything back that may have changed.
    pub(super) fn store(self) {
        let Net {
            gv, nodes, edges, ..
        } = self;
        let origin = |e: EdgeId| {
            let edge = edges[e.index()].origin;
            if e.is_in() { edge.in_half() } else { edge }
        };
        for node in nodes {
            let info = &mut gv[node.origin];
            info.rank = node.rank;
            info.low = node.low;
            info.lim = node.lim;
            info.par = node.par.map(origin);
            info.subtree = node.subtree;
            info.priority = node.priority;
            info.mark = node.mark;
            info.tree_in = node.tree_in.into_iter().map(origin).collect();
            info.tree_out = node.tree_out.into_iter().map(origin).collect();
        }
        for edge in &edges {
            let info = &mut gv[edge.origin];
            info.cutvalue = edge.cutvalue;
            info.tree_index = edge.tree_index;
        }
    }

    /// The nodes of the fast graph, from `GD_nlist` on.
    pub(super) fn members(&self) -> impl Iterator<Item = NodeId> + use<> {
        (0..self.members).map_while(NodeId::new)
    }

    /// No walk that meets each node and edge once takes more steps.
    pub(super) fn object_count(&self) -> usize {
        self.nodes.len() + self.edges.len()
    }

    pub(super) fn agtail(&self, e: EdgeId) -> NodeId {
        self.edges[e.index()].tail
    }

    pub(super) fn aghead(&self, e: EdgeId) -> NodeId {
        self.edges[e.index()].head
    }

    pub(super) fn attribute(&self, name: &str) -> Option<&AgStr> {
        self.gv.agget(self.graph, name)
    }

    pub(super) fn warn(&mut self, message: &str) {
        self.gv.warn(message);
    }

    pub(super) fn poll(&self) -> GvResult<()> {
        self.gv.poll()
    }
}

/// The edge in `slot`, as the same half that `e` is.
fn same_half(slot: usize, e: EdgeId) -> GvResult<EdgeId> {
    let own = EdgeId::new(slot).ok_or_else(too_large)?;
    Ok(if e.is_in() { own.in_half() } else { own })
}

impl Index<NodeId> for Net<'_> {
    type Output = NetNode;

    fn index(&self, n: NodeId) -> &NetNode {
        &self.nodes[n.index()]
    }
}

impl IndexMut<NodeId> for Net<'_> {
    fn index_mut(&mut self, n: NodeId) -> &mut NetNode {
        &mut self.nodes[n.index()]
    }
}

impl Index<EdgeId> for Net<'_> {
    type Output = NetEdge;

    fn index(&self, e: EdgeId) -> &NetEdge {
        &self.edges[e.index()]
    }
}

impl IndexMut<EdgeId> for Net<'_> {
    fn index_mut(&mut self, e: EdgeId) -> &mut NetEdge {
        &mut self.edges[e.index()]
    }
}
