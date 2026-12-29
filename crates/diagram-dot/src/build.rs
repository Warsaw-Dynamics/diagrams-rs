//! Runs the statements of a graph: creates what they name, in the order of the source.

use super::context::Context;
use super::support::note_attribute;
use super::syntax::{
    Assignment, DefaultsFor, Endpoint, GraphKind, GraphSource, Multiplicity, NodeName, Statement,
    SubgraphSource, Text,
};
use crate::RenderError;
use graphviz_layout::{EdgeId, Element, Graph, GraphId, GvError, NodeId, Value};
use std::borrow::Cow;
use std::collections::HashMap;

/// A graph for the layout, and what its parts are called.
pub(super) struct BuiltGraph {
    pub(super) graph: Graph,
    pub(super) names: Names,
}

#[derive(Default)]
pub(super) struct Names {
    pub(super) graph: String,
    pub(super) is_directed: bool,
    pub(super) nodes: HashMap<NodeId, Named>,
    pub(super) edges: HashMap<EdgeId, NamedEdge>,
    pub(super) clusters: HashMap<GraphId, Named>,
}

pub(super) struct Named {
    /// Position among its kind.
    pub(super) index: usize,
    pub(super) name: String,
}

pub(super) struct NamedEdge {
    pub(super) index: usize,
    pub(super) tail: NodeId,
    pub(super) head: NodeId,
}

type Built<T> = Result<T, RenderError>;

/// Refuses a graph with more nodes, edges and subgraphs than the limits allow.
pub(super) fn build_graph(source: &GraphSource, context: &Context) -> Built<BuiltGraph> {
    let charset = Charset::find(source);
    let name = source.name.as_ref().map(Text::as_str).unwrap_or_default();
    let kind = match source.kind {
        GraphKind::Directed => graphviz_layout::GraphKind::Directed,
        GraphKind::Undirected => graphviz_layout::GraphKind::Undirected,
    };
    let name = charset.encode(name);
    let graph = match source.multiplicity {
        Multiplicity::Strict => Graph::new_strict(&name, kind),
        Multiplicity::Multiple => Graph::new(&name, kind),
    };
    let mut graph = graph.map_err(|error| context.convert(error))?;
    graph.set_cancel(context.watch());
    graph.set_measurer(context.label_measurer());
    let mut builder = Builder {
        graph,
        names: Names {
            graph: name.into_owned(),
            is_directed: source.kind == GraphKind::Directed,
            ..Names::default()
        },
        charset,
        context,
    };
    let root = builder.graph.root();
    builder.run(&source.statements, root)?;
    if let Some(folders) = builder.graph.attribute(root, "imagepath") {
        context.images.search_in(folders);
    }
    builder.graph.set_images(context.images.clone());
    Ok(BuiltGraph {
        graph: builder.graph,
        names: builder.names,
    })
}

/// How the texts of a graph were written.
#[derive(Clone, Copy, PartialEq)]
enum Charset {
    Unicode,
    /// The bytes of a UTF-8 text are to be read as Latin-1.
    MisreadUnicode,
}

impl Charset {
    fn find(source: &GraphSource) -> Self {
        let settings = source
            .statements
            .iter()
            .filter_map(|statement| match statement {
                Statement::Defaults(DefaultsFor::Graph, list) => Some(list),
                _ => None,
            });
        let named = settings
            .flatten()
            .rfind(|assignment| assignment.name == "charset");
        let is_latin = named.is_some_and(|assignment| {
            let name = assignment.value.as_str().to_ascii_lowercase();
            [
                "latin-1",
                "latin1",
                "l1",
                "iso-8859-1",
                "iso_8859-1",
                "iso8859-1",
                "iso-ir-100",
            ]
            .contains(&name.as_str())
        });
        match is_latin && source.has_wide_text {
            true => Self::MisreadUnicode,
            false => Self::Unicode,
        }
    }

    fn encode(self, text: &str) -> Cow<'_, str> {
        match self {
            Self::MisreadUnicode if !text.is_ascii() => text.bytes().map(char::from).collect(),
            _ => Cow::Borrowed(text),
        }
    }
}

struct Builder<'a> {
    graph: Graph,
    names: Names,
    charset: Charset,
    context: &'a Context,
}

/// One end of an edge.
type End = (NodeId, Option<String>);

impl Builder<'_> {
    fn run(&mut self, statements: &[Statement], subgraph: GraphId) -> Built<()> {
        for statement in statements {
            self.context.checkpoint()?;
            match statement {
                Statement::Defaults(target, list) => self.set_defaults(*target, list, subgraph)?,
                Statement::Node(names, list) => {
                    for name in names {
                        let node = self.node(name, subgraph)?;
                        self.assign(node, list)?;
                    }
                }
                Statement::Edge(ends, list) => self.edges(ends, list, subgraph)?,
                Statement::Subgraph(source) => {
                    self.subgraph(source, subgraph)?;
                }
            }
        }
        Ok(())
    }

    fn set_defaults(
        &mut self,
        target: DefaultsFor,
        list: &[Assignment],
        subgraph: GraphId,
    ) -> Built<()> {
        if target == DefaultsFor::Graph {
            return self.assign(subgraph, list);
        }
        for Assignment { name, value } in list {
            note_attribute(name, value, &self.context.notes);
            let encoded = self.charset.encode(value.as_str());
            let value = as_value(value, &encoded);
            let set = match target {
                DefaultsFor::Node => self.graph.set_node_default(subgraph, name, value),
                _ => self.graph.set_edge_default(subgraph, name, value),
            };
            set.map_err(|error| self.context.convert(error))?;
        }
        Ok(())
    }

    fn assign(&mut self, element: impl Into<Element>, list: &[Assignment]) -> Built<()> {
        let element = element.into();
        let is_edge = matches!(element, Element::Edge(_));
        for Assignment { name, value } in list {
            if is_edge && name == "key" {
                continue;
            }
            note_attribute(name, value, &self.context.notes);
            let encoded = self.charset.encode(value.as_str());
            self.context.spend(name.len() + encoded.len());
            let set = self.graph.set(element, name, as_value(value, &encoded));
            set.map_err(|error| self.context.convert(error))?;
        }
        Ok(())
    }

    fn node(&mut self, name: &NodeName, subgraph: GraphId) -> Built<NodeId> {
        let name = self.charset.encode(&name.name);
        let node = self.graph.add_node(subgraph, &name);
        let node = node.map_err(|error| self.context.convert(error))?;
        if !self.names.nodes.contains_key(&node) {
            self.check_room()?;
            self.context.spend(name.len());
            let index = self.names.nodes.len();
            let name = name.into_owned();
            self.names.nodes.insert(node, Named { index, name });
        }
        Ok(node)
    }

    fn subgraph(&mut self, source: &SubgraphSource, parent: GraphId) -> Built<GraphId> {
        let name = source.name.as_deref().map(|name| self.charset.encode(name));
        let subgraph = self.graph.add_subgraph(parent, name.as_deref());
        let subgraph = subgraph.map_err(|error| self.context.convert(error))?;
        if !self.names.clusters.contains_key(&subgraph) {
            self.check_room()?;
            let index = self.names.clusters.len();
            let name = name.unwrap_or_default().into_owned();
            self.names.clusters.insert(subgraph, Named { index, name });
        }
        self.run(&source.statements, subgraph)?;
        Ok(subgraph)
    }

    /// Joins every node of an end with every node of the next one.
    fn edges(&mut self, ends: &[Endpoint], list: &[Assignment], subgraph: GraphId) -> Built<()> {
        let ends = ends.iter().map(|end| self.ends(end, subgraph));
        let ends = ends.collect::<Built<Vec<Vec<End>>>>()?;
        let key = list
            .iter()
            .rev()
            .find(|assignment| assignment.name == "key");
        let key = key.map(|assignment| assignment.value.as_str());
        for pair in ends.windows(2) {
            for tail in &pair[0] {
                for head in &pair[1] {
                    // A strict graph passes over an edge with another key than the one it has.
                    if let Some(edge) = self.edge((tail, head), key, subgraph)? {
                        self.assign(edge, list)?;
                    }
                }
            }
        }
        Ok(())
    }

    fn ends(&mut self, end: &Endpoint, subgraph: GraphId) -> Built<Vec<End>> {
        match end {
            Endpoint::Nodes(names) => {
                let ends = names.iter().map(|name| {
                    let port = name
                        .port
                        .as_deref()
                        .map(|port| self.charset.encode(port).into_owned());
                    Ok((self.node(name, subgraph)?, port))
                });
                ends.collect()
            }
            Endpoint::Subgraph(source) => {
                let inner = self.subgraph(source, subgraph)?;
                let nodes = self.graph.nodes(inner);
                let nodes = nodes.map_err(|error| self.context.convert(error))?;
                Ok(nodes.into_iter().map(|node| (node, None)).collect())
            }
        }
    }

    fn edge(
        &mut self,
        (tail, head): (&End, &End),
        key: Option<&str>,
        subgraph: GraphId,
    ) -> Built<Option<EdgeId>> {
        let edge = self.graph.try_add_edge(subgraph, tail.0, head.0, key);
        let Some(edge) = edge.map_err(|error| self.context.convert(error))? else {
            return Ok(None);
        };
        if !self.names.edges.contains_key(&edge) {
            self.check_room()?;
            let index = self.names.edges.len();
            let (tail, head) = (tail.0, head.0);
            self.names
                .edges
                .insert(edge, NamedEdge { index, tail, head });
        }
        // an edge of a graph without directions may be known the other way round
        let is_turned = tail.0 != head.0 && self.names.edges[&edge].tail == head.0;
        let (tail, head) = if is_turned {
            (head, tail)
        } else {
            (tail, head)
        };
        for (name, port) in [("tailport", &tail.1), ("headport", &head.1)] {
            if let Some(port) = port {
                let set = self.graph.set(edge, name, port.as_str());
                set.map_err(|error| self.context.convert(error))?;
            }
        }
        Ok(Some(edge))
    }

    fn check_room(&self) -> Built<()> {
        self.context.checkpoint()?;
        let most = self.context.limits.model_items;
        let count = self.names.nodes.len() + self.names.edges.len() + self.names.clusters.len();
        if count < most {
            return Ok(());
        }
        Err(RenderError::InvalidSource(format!(
            "the graph has more than {most} nodes, edges and subgraphs"
        )))
    }
}

fn as_value<'a>(value: &Text, encoded: &'a str) -> Value<'a> {
    match value {
        Text::Plain(_) => Value::Text(encoded),
        Text::Html(_) => Value::Html(encoded),
    }
}

impl Context {
    /// Reports an error of the layout as one of the renderer.
    pub(super) fn convert(&self, error: GvError) -> RenderError {
        match error {
            GvError::Cancelled => self
                .checkpoint()
                .err()
                .unwrap_or_else(|| RenderError::Cancelled("during layout".into())),
            GvError::Limit(_) => RenderError::InvalidSource(error.to_string()),
            GvError::Engine(name) => RenderError::UnsupportedLayout(name),
            _ => RenderError::Backend(error.to_string()),
        }
    }
}
