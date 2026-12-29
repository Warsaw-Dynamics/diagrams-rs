//! The DOT language: source text to a syntax tree, with nothing resolved yet.

mod lexer;
mod parser;

pub(super) use parser::Parser;

use std::fmt;

/// One "graph" or "digraph" of a file.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct GraphSource {
    pub(super) kind: GraphKind,
    pub(super) multiplicity: Multiplicity,
    pub(super) name: Option<Text>,
    pub(super) statements: Vec<Statement>,
    /// Whether the file has characters that Latin-1 lacks.
    pub(super) has_wide_text: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum GraphKind {
    Directed,
    Undirected,
}

/// Whether two nodes may be joined by several edges.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Multiplicity {
    Strict,
    Multiple,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Statement {
    /// Attributes of the enclosing graph, or defaults for what is created later.
    Defaults(DefaultsFor, Vec<Assignment>),
    Node(Vec<NodeName>, Vec<Assignment>),
    /// At least two ends.
    Edge(Vec<Endpoint>, Vec<Assignment>),
    Subgraph(SubgraphSource),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DefaultsFor {
    Graph,
    Node,
    Edge,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Assignment {
    pub(super) name: String,
    pub(super) value: Text,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Endpoint {
    Nodes(Vec<NodeName>),
    Subgraph(SubgraphSource),
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct NodeName {
    pub(super) name: String,
    /// What follows the name: a port, a compass point or both, joined by ":".
    pub(super) port: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct SubgraphSource {
    pub(super) name: Option<String>,
    pub(super) statements: Vec<Statement>,
}

/// An id or a value.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Text {
    Plain(String),
    /// The content of an HTML string, without its outer angle brackets.
    Html(String),
}

impl Text {
    pub(super) fn as_str(&self) -> &str {
        match self {
            Self::Plain(text) | Self::Html(text) => text,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct SyntaxError {
    /// Counted from 1.
    pub(super) line: usize,
    pub(super) message: String,
}

impl fmt::Display for SyntaxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "DOT line {}: {}", self.line, self.message)
    }
}

#[cfg(test)]
mod tests;
