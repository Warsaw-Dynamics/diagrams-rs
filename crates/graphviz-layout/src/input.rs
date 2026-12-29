/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! The graph that a caller builds.

use crate::dotgen::init::graph_init;
use crate::dotgen::{Observer, dot_layout};
use crate::emit::{Picture, emit_graph};
use crate::graph::{Agdesc, AttrKind, Gv, GvError, GvResult, Obj};
use crate::label::ImageSizes;
use crate::model::{AgStr, EdgeId, GraphId, NodeId};
use crate::output::{Layout, read_layout};
use crate::placed::{Placement, Sketch, draw_placed};
use crate::text::TextMeasurer;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GraphKind {
    /// `digraph`
    Directed,
    /// `graph`
    Undirected,
}

/// The value of an attribute.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Value<'a> {
    /// Text with the escapes that DOT keeps, such as `\n`, `\l` and `\N`.
    Text(&'a str),
    /// An HTML-like label, without the outer `<` and `>`.
    Html(&'a str),
}

impl<'a> From<&'a str> for Value<'a> {
    fn from(text: &'a str) -> Self {
        Self::Text(text)
    }
}

impl From<Value<'_>> for AgStr {
    fn from(value: Value) -> Self {
        match value {
            Value::Text(text) => Self::text(text),
            Value::Html(text) => Self::html(text),
        }
    }
}

/// Something that has attributes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Element {
    /// A subgraph, or the graph itself: [`Graph::root`].
    Subgraph(GraphId),
    Node(NodeId),
    Edge(EdgeId),
}

impl From<GraphId> for Element {
    fn from(id: GraphId) -> Self {
        Self::Subgraph(id)
    }
}

impl From<NodeId> for Element {
    fn from(id: NodeId) -> Self {
        Self::Node(id)
    }
}

impl From<EdgeId> for Element {
    fn from(id: EdgeId) -> Self {
        Self::Edge(id)
    }
}

/// A graph with string attributes, as DOT text describes it. The order of the calls is the order of the statements in the
/// text, and like there it has an influence on the layout.
pub struct Graph {
    gv: Gv,
    root: GraphId,
}

impl Graph {
    pub fn new(name: &str, kind: GraphKind) -> GvResult<Self> {
        Self::open(name, kind, false)
    }

    /// `strict`: at most one edge between two nodes.
    pub fn new_strict(name: &str, kind: GraphKind) -> GvResult<Self> {
        Self::open(name, kind, true)
    }

    fn open(name: &str, kind: GraphKind, strict: bool) -> GvResult<Self> {
        let mut gv = Gv::new();
        let root = gv.agopen(
            name,
            Agdesc {
                directed: kind == GraphKind::Directed,
                strict,
            },
        )?;
        // The program dot declares this before it reads a graph.
        gv.agattr(root, AttrKind::Node, "label", &AgStr::text("\\N"));
        Ok(Self { gv, root })
    }

    /// The graph itself, for the functions that take a subgraph.
    pub fn root(&self) -> GraphId {
        self.root
    }

    /// Measures the texts of labels. Without it their sizes are estimated as Graphviz does without a text plugin.
    pub fn set_measurer(&mut self, measurer: impl TextMeasurer + 'static) {
        self.gv.set_measurer(Box::new(measurer));
    }

    /// Tells the sizes of images. Without it there are no images.
    pub fn set_images(&mut self, images: impl ImageSizes + 'static) {
        self.gv.set_images(Box::new(images));
    }

    /// Is asked often during the layout; true ends it with [`GvError::Cancelled`].
    pub fn set_cancel(&mut self, cancel: impl Fn() -> bool + 'static) {
        self.gv.set_cancel(Box::new(cancel));
    }

    /// Finds or adds a subgraph of `parent`. It is a cluster when its name starts with `cluster` or its attribute `cluster` is
    /// true. Without a name it is always a new one.
    pub fn add_subgraph(&mut self, parent: GraphId, name: Option<&str>) -> GvResult<GraphId> {
        self.check(parent)?;
        self.gv.agsubg(parent, name)
    }

    /// Finds or adds a node, and puts it into the subgraph.
    pub fn add_node(&mut self, subgraph: GraphId, name: &str) -> GvResult<NodeId> {
        self.check(subgraph)?;
        self.gv.agnode(subgraph, Some(name))
    }

    /// Puts a node of the graph into a subgraph too.
    pub fn include_node(&mut self, subgraph: GraphId, node: NodeId) -> GvResult<()> {
        self.check(subgraph)?;
        self.check(node)?;
        self.gv.agsubnode(subgraph, node);
        Ok(())
    }

    /// Adds an edge, or finds the one with this `key`. In a strict graph it finds the edge between the nodes.
    ///
    /// Give the subgraph in which the edge is written: its edge defaults apply, and it and those around it hold the edge.
    ///
    /// Fails when a strict graph has an edge between the nodes with another key; see [`Graph::try_add_edge`].
    pub fn add_edge(
        &mut self,
        subgraph: GraphId,
        tail: NodeId,
        head: NodeId,
        key: Option<&str>,
    ) -> GvResult<EdgeId> {
        let edge = self.try_add_edge(subgraph, tail, head, key)?;
        edge.ok_or_else(|| GvError::Unknown("place for another edge in a strict graph".to_owned()))
    }

    /// Like [`Graph::add_edge`], but gives none for the edge that a strict graph refuses. The program `dot` passes over such
    /// a statement.
    pub fn try_add_edge(
        &mut self,
        subgraph: GraphId,
        tail: NodeId,
        head: NodeId,
        key: Option<&str>,
    ) -> GvResult<Option<EdgeId>> {
        self.check(subgraph)?;
        self.check(tail)?;
        self.check(head)?;
        Ok(self
            .gv
            .agedge(subgraph, tail, head, key)?
            .map(EdgeId::out_half))
    }

    /// Puts an edge, with its nodes, into a subgraph too.
    pub fn include_edge(&mut self, subgraph: GraphId, edge: EdgeId) -> GvResult<()> {
        self.check(subgraph)?;
        self.check(edge)?;
        self.gv.agsubedge(subgraph, edge);
        Ok(())
    }

    /// `node [name=value]`: the value of nodes added to the subgraph from now on.
    pub fn set_node_default<'a>(
        &mut self,
        subgraph: GraphId,
        name: &str,
        value: impl Into<Value<'a>>,
    ) -> GvResult<()> {
        self.set_default(subgraph, AttrKind::Node, name, value.into())
    }

    /// `edge [name=value]`: the value of edges added to the subgraph from now on.
    pub fn set_edge_default<'a>(
        &mut self,
        subgraph: GraphId,
        name: &str,
        value: impl Into<Value<'a>>,
    ) -> GvResult<()> {
        self.set_default(subgraph, AttrKind::Edge, name, value.into())
    }

    fn set_default(
        &mut self,
        subgraph: GraphId,
        kind: AttrKind,
        name: &str,
        value: Value,
    ) -> GvResult<()> {
        self.check(subgraph)?;
        self.declare(kind, name);
        self.gv.agattr(subgraph, kind, name, &value.into());
        Ok(())
    }

    /// Everything that exists has the empty text for an attribute that it did not get.
    fn declare(&mut self, kind: AttrKind, name: &str) {
        if self.gv.agfindattr(self.root, kind, name).is_none() {
            self.gv.agattr(self.root, kind, name, &AgStr::text(""));
        }
    }

    /// Sets an attribute. That of a graph is also the value for subgraphs added to it from now on.
    pub fn set<'a>(
        &mut self,
        element: impl Into<Element>,
        name: &str,
        value: impl Into<Value<'a>>,
    ) -> GvResult<()> {
        let element = element.into();
        self.check(element)?;
        let value = AgStr::from(value.into());
        let (kind, obj) = match element {
            Element::Subgraph(g) if g == self.root => {
                self.declare(AttrKind::Graph, name);
                self.gv.agattr(g, AttrKind::Graph, name, &value);
                return Ok(());
            }
            Element::Subgraph(g) => (AttrKind::Graph, Obj::Graph(g)),
            Element::Node(n) => (AttrKind::Node, Obj::Node(n)),
            Element::Edge(e) => (AttrKind::Edge, Obj::Edge(e)),
        };
        self.declare(kind, name);
        self.gv.agset(obj, name, &value);
        Ok(())
    }

    fn check(&self, element: impl Into<Element>) -> GvResult<()> {
        let (is_known, what) = match element.into() {
            Element::Subgraph(g) => (self.gv.has_graph(g), format!("subgraph {}", g.index())),
            Element::Node(n) => (self.gv.has_node(n), format!("node {}", n.index())),
            Element::Edge(e) => (self.gv.has_edge(e), format!("edge {}", e.index())),
        };
        if is_known {
            Ok(())
        } else {
            Err(GvError::Unknown(what))
        }
    }

    /// Places everything. The positions do not depend on the attribute `size`, only `Layout::page` does.
    pub fn lay_out(mut self) -> GvResult<Layout> {
        self.run(&mut |_, _, _| {})?;
        read_layout(&mut self.gv, self.root)
    }

    /// Places everything and paints it.
    pub fn draw(mut self) -> GvResult<Picture> {
        self.run(&mut |_, _, _| {})?;
        emit_graph(&mut self.gv, self.root)
    }

    /// The value of the attribute `layout`, when it names another engine than `dot`.
    pub fn other_engine(&self) -> Option<&str> {
        let engine = self
            .gv
            .agget(self.root, "layout")
            .map_or("", |name| name.as_str());
        // "dot:core" asks for the engine of one plugin.
        let name = engine.split(':').next().unwrap_or_default();
        (!name.is_empty() && !name.eq_ignore_ascii_case("dot")).then_some(engine)
    }

    /// Paints the graph with the places that `arrange` finds, whatever engine the graph asks for.
    pub fn draw_placed<E: From<GvError>>(
        mut self,
        arrange: impl FnOnce(&Sketch) -> Result<Placement, E>,
    ) -> Result<Picture, E> {
        graph_init(&mut self.gv, self.root)?;
        draw_placed(&mut self.gv, self.root, arrange)
    }

    /// The value of an attribute, that of the defaults included.
    pub fn attribute(&self, element: impl Into<Element>, name: &str) -> Option<&str> {
        let element = element.into();
        self.check(element).ok()?;
        let value = match element {
            Element::Subgraph(g) => self.gv.agget(g, name),
            Element::Node(n) => self.gv.agget(n, name),
            Element::Edge(e) => self.gv.agget(e, name),
        };
        value.map(|value| value.as_str())
    }

    /// The nodes of a subgraph, in the order in which the graph got them.
    pub fn nodes(&self, subgraph: GraphId) -> GvResult<Vec<NodeId>> {
        self.check(subgraph)?;
        Ok(self.gv.agnodes(subgraph))
    }

    fn run(&mut self, after: &mut Observer) -> GvResult<()> {
        self.check_engine()?;
        graph_init(&mut self.gv, self.root)?;
        dot_layout(&mut self.gv, self.root, after)
    }

    /// Lays the graph out and gives the state that is left, also after an error. `after` sees each phase.
    #[cfg(feature = "internals")]
    pub fn lay_out_observed(mut self, after: &mut Observer) -> (Gv, GvResult<()>) {
        let result = self.run(after);
        (self.gv, result)
    }

    fn check_engine(&self) -> GvResult<()> {
        self.other_engine()
            .map_or(Ok(()), |engine| Err(GvError::Engine(engine.to_owned())))
    }
}

#[cfg(test)]
mod tests;
