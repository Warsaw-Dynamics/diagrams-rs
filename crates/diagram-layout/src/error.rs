use std::error::Error;
use std::fmt;

/// Why a graph has no layout. Every variant about bad input names the offending id.
#[derive(Clone, Debug, PartialEq)]
pub enum LayoutError {
    /// Two things of one kind share an id.
    DuplicateId {
        kind: &'static str,
        id: String,
    },
    /// `owner` refers to a node, cluster or port that does not exist.
    UnknownId {
        kind: &'static str,
        id: String,
        owner: String,
    },
    /// A number is not finite, negative where it must not be, or absurdly large.
    BadNumber {
        what: &'static str,
        owner: String,
        value: f64,
    },
    /// A cluster is its own ancestor.
    ClusterCycle {
        id: String,
    },
    /// A polygon outline with fewer than three corners.
    BadOutline {
        node: String,
    },
    /// More nodes, edges or bends than the limits allow.
    TooLarge {
        what: &'static str,
        count: usize,
        limit: usize,
    },
    Cancelled,
}

impl fmt::Display for LayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateId { kind, id } => {
                write!(f, "there are two {kind}s with the id \"{id}\"")
            }
            Self::UnknownId { kind, id, owner } => {
                write!(f, "{owner} refers to the unknown {kind} \"{id}\"")
            }
            Self::BadNumber { what, owner, value } => {
                write!(f, "the {what} of {owner} is out of range: {value}")
            }
            Self::ClusterCycle { id } => write!(f, "the cluster \"{id}\" lies inside itself"),
            Self::BadOutline { node } => {
                write!(
                    f,
                    "the polygon outline of the node \"{node}\" has fewer than three corners"
                )
            }
            Self::TooLarge { what, count, limit } => {
                write!(
                    f,
                    "the graph has {count} {what}, more than the limit of {limit}"
                )
            }
            Self::Cancelled => write!(f, "the layout was cancelled"),
        }
    }
}

impl Error for LayoutError {}
