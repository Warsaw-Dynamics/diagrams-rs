//! A graph as PlantUML writes it for dot: statements in order, since the layout depends on that order.
//! Based on PlantUML MIT ShapeType. Copyright 2009-2024 Arnaud Roques.
use std::fmt::{self, Display, Formatter};

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Value {
    Text(String),
    /// A label in Graphviz's table markup, without the brackets around it.
    Html(String),
}

impl From<&str> for Value {
    fn from(text: &str) -> Self {
        Self::Text(text.to_owned())
    }
}

impl From<String> for Value {
    fn from(text: String) -> Self {
        Self::Text(text)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Attribute {
    pub name: &'static str,
    pub value: Value,
}

impl Attribute {
    pub fn new(name: &'static str, value: impl Into<Value>) -> Self {
        Self {
            name,
            value: value.into(),
        }
    }

    pub fn html(name: &'static str, markup: String) -> Self {
        Self::new(name, Value::Html(markup))
    }
}

/// The node an edge ends at, and where on it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Tip {
    pub node: String,
    pub port: Option<String>,
}

impl Tip {
    pub fn at(node: impl Into<String>) -> Self {
        Self {
            node: node.into(),
            port: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Statement {
    Attribute(Attribute),
    Node {
        name: String,
        attributes: Vec<Attribute>,
    },
    /// A chain of edges through at least two nodes.
    Edge {
        tips: Vec<Tip>,
        attributes: Vec<Attribute>,
    },
    Subgraph {
        name: Option<String>,
        statements: Vec<Statement>,
    },
}

impl Statement {
    pub fn set(name: &'static str, value: impl Into<Value>) -> Self {
        Self::Attribute(Attribute::new(name, value))
    }

    pub fn mention(node: String) -> Self {
        Self::Node {
            name: node,
            attributes: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Graph {
    pub statements: Vec<Statement>,
}

/// Writes the graph in the DOT language.
impl Display for Graph {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        writeln!(f, "digraph unix {{")?;
        for statement in &self.statements {
            writeln!(f, "{statement}")?;
        }
        write!(f, "}}")
    }
}

impl Display for Statement {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Attribute(attribute) => write!(f, "{attribute};"),
            Self::Node { name, attributes } => {
                write!(f, "{name}")?;
                write_attributes(attributes, f)
            }
            Self::Edge { tips, attributes } => {
                for (index, tip) in tips.iter().enumerate() {
                    let arrow = if index == 0 { "" } else { "->" };
                    write!(f, "{arrow}{tip}")?;
                }
                write_attributes(attributes, f)
            }
            Self::Subgraph { name, statements } => {
                match name {
                    Some(name) => writeln!(f, "subgraph {name} {{")?,
                    None => writeln!(f, "{{")?,
                }
                for statement in statements {
                    writeln!(f, "{statement}")?;
                }
                write!(f, "}}")
            }
        }
    }
}

fn write_attributes(attributes: &[Attribute], f: &mut Formatter<'_>) -> fmt::Result {
    if attributes.is_empty() {
        return write!(f, ";");
    }
    for (index, attribute) in attributes.iter().enumerate() {
        let before = if index == 0 { " [" } else { "," };
        write!(f, "{before}{attribute}")?;
    }
    write!(f, "];")
}

impl Display for Attribute {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match &self.value {
            Value::Html(markup) => write!(f, "{}=<{markup}>", self.name),
            Value::Text(text) => write!(f, "{}=\"{}\"", self.name, text.replace('"', "\\\"")),
        }
    }
}

impl Display for Tip {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match &self.port {
            Some(port) => write!(f, "{}:{port}", self.node),
            None => write!(f, "{}", self.node),
        }
    }
}
