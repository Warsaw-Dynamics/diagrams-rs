//! The input of a layout.

use crate::geometry::{Point, Size};

/// A graph to lay out. Ids are unique within nodes, within clusters and within edges.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Graph {
    pub settings: Settings,
    pub nodes: Vec<Node>,
    pub clusters: Vec<Cluster>,
    pub edges: Vec<Edge>,
    pub rank_groups: Vec<RankGroup>,
}

/// What applies to the whole drawing.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub direction: Direction,
    /// Least distance between neighbours in a rank.
    pub node_separation: f64,
    /// Least distance between the nodes of two neighbouring ranks.
    pub rank_separation: f64,
    pub edge_style: EdgeStyle,
    pub cluster_ranking: ClusterRanking,
    pub limits: Limits,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            direction: Direction::TopToBottom,
            node_separation: 18.0,
            rank_separation: 36.0,
            edge_style: EdgeStyle::Splines,
            cluster_ranking: ClusterRanking::Shared,
            limits: Limits::default(),
        }
    }
}

/// How the nodes of clusters get their ranks.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ClusterRanking {
    /// All nodes are ranked together, so that every edge points along the direction where it can.
    #[default]
    Shared,
    /// Every cluster is ranked on its own and then moves as one piece. That keeps clusters compact, but edges
    /// between them may point against the direction. A rank group with nodes of several clusters rules it out.
    Apart,
}

/// Where edges point.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Direction {
    #[default]
    TopToBottom,
    BottomToTop,
    LeftToRight,
    RightToLeft,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum EdgeStyle {
    /// Smooth curves around the nodes.
    #[default]
    Splines,
    /// Straight segments around the nodes.
    Polyline,
    /// Horizontal and vertical segments around the nodes.
    Orthogonal,
    /// One straight line from node to node, across whatever lies between.
    Straight,
}

/// Bounds on the work; a graph beyond them is refused.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Limits {
    pub max_nodes: usize,
    pub max_edges: usize,
    /// Most ranks that all edges together may pass; long edges cost work in every rank they pass.
    pub max_bends: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_nodes: 20_000,
            max_edges: 40_000,
            max_bends: 400_000,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub id: String,
    pub size: Size,
    pub outline: Outline,
    pub ports: Vec<Port>,
    /// Id of the innermost cluster that holds the node.
    pub cluster: Option<String>,
    pub edge_order: EdgeOrder,
}

impl Node {
    /// A rectangle without ports, outside any cluster.
    pub fn new(id: impl Into<String>, size: Size) -> Self {
        Self {
            id: id.into(),
            size,
            outline: Outline::Rectangle,
            ports: Vec::new(),
            cluster: None,
            edge_order: EdgeOrder::Free,
        }
    }
}

/// The shape edges stop at.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Outline {
    #[default]
    Rectangle,
    Ellipse,
    /// Corners as offsets from the node's centre, inside its width and height.
    Polygon(Vec<Point>),
}

/// A named place on a node where edges attach.
#[derive(Clone, Debug, PartialEq)]
pub struct Port {
    /// Unique within the node.
    pub id: String,
    pub position: PortPosition,
}

/// Points are offsets from the node's centre.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PortPosition {
    /// The middle of a side.
    Side(Side),
    /// Edges head for this point and stop at the outline.
    Aim(Point),
    /// Edges leave through the side that faces the other end, level with this point, as for a field that spans the
    /// node.
    Level(Point),
    /// Edges end exactly here and leave through the side.
    Exact { at: Point, side: Side },
}

/// A side of a node as drawn.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Side {
    North,
    East,
    South,
    West,
}

/// Whether the edges at a node keep the order of the input, from left to right (from top to bottom when the direction
/// is horizontal).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum EdgeOrder {
    #[default]
    Free,
    Outgoing,
    Incoming,
}

/// A frame around nodes and other clusters. One without members is laid out as an empty frame.
#[derive(Clone, Debug, PartialEq)]
pub struct Cluster {
    pub id: String,
    pub parent: Option<String>,
    /// Space between the frame and its contents.
    pub margin: f64,
    pub label: Option<ClusterLabel>,
}

impl Cluster {
    /// A top-level cluster with a margin of 8 and no label.
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            parent: None,
            margin: 8.0,
            label: None,
        }
    }
}

/// Space kept for a label along one side of a frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClusterLabel {
    pub size: Size,
    pub side: LabelSide,
    pub align: LabelAlign,
}

/// Where a label stands along the top or bottom of a frame.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum LabelAlign {
    Left,
    #[default]
    Centre,
    Right,
}

impl LabelAlign {
    /// -1 on the left, 1 on the right.
    pub(crate) fn sign(self) -> f64 {
        match self {
            Self::Left => -1.0,
            Self::Centre => 0.0,
            Self::Right => 1.0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum LabelSide {
    #[default]
    Top,
    Bottom,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Edge {
    pub id: String,
    pub tail: String,
    pub head: String,
    /// Id of a port of the tail node.
    pub tail_port: Option<String>,
    /// Id of a port of the head node.
    pub head_port: Option<String>,
    /// Least number of ranks from tail to head; 0 allows both in one rank.
    pub min_length: u32,
    /// How much the layout tries to keep the edge short and straight.
    pub weight: u32,
    pub ranking: Ranking,
    pub label: Option<Size>,
    pub tail_label: Option<Size>,
    pub head_label: Option<Size>,
    /// Cluster around the tail whose frame the edge starts at. Without effect when it does not hold the tail, or
    /// holds the head too.
    pub tail_cluster: Option<String>,
    /// Cluster around the head whose frame the edge ends at. Without effect when it does not hold the head, or
    /// holds the tail too.
    pub head_cluster: Option<String>,
}

impl Edge {
    /// An edge of length and weight 1, without ports and labels.
    pub fn new(id: impl Into<String>, tail: impl Into<String>, head: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            tail: tail.into(),
            head: head.into(),
            tail_port: None,
            head_port: None,
            min_length: 1,
            weight: 1,
            ranking: Ranking::Constrained,
            label: None,
            tail_label: None,
            head_label: None,
            tail_cluster: None,
            head_cluster: None,
        }
    }
}

/// Whether an edge has a say in the ranks of its nodes.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Ranking {
    #[default]
    Constrained,
    Free,
}

/// Nodes that share a rank.
#[derive(Clone, Debug, PartialEq)]
pub struct RankGroup {
    pub kind: RankKind,
    /// Ids of the nodes.
    pub nodes: Vec<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RankKind {
    /// Any rank.
    Same,
    /// The first rank.
    Min,
    /// The last rank.
    Max,
    /// The first rank, with no other nodes in it.
    Source,
    /// The last rank, with no other nodes in it.
    Sink,
}
