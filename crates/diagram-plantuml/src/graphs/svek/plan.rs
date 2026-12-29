//! Everything PlantUML knows about a diagram when it asks dot for a layout.
//! Follows PlantUML MIT Bibliotekon, Cluster, SvekNode and SvekEdge. Copyright 2009-2024 Arnaud Roques.

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Size {
    pub width: f64,
    pub height: f64,
}

impl Size {
    pub fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }

    /// The size with `margin` on every side.
    pub fn grown(self, margin: f64) -> Self {
        Self::new(self.width + 2. * margin, self.height + 2. * margin)
    }
}

/// Free space a node keeps around itself.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Shield {
    pub left: f64,
    pub right: f64,
    pub top: f64,
    pub bottom: f64,
}

impl Shield {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// The larger of both on every side.
    pub fn merge(self, other: Self) -> Self {
        Self {
            left: self.left.max(other.left),
            right: self.right.max(other.right),
            top: self.top.max(other.top),
            bottom: self.bottom.max(other.bottom),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Shape {
    #[default]
    Rectangle,
    /// A point on the border of a group; long names need room beside it.
    Port,
    /// Rows, some of which edges end at.
    Rows,
    RoundRectangle,
    Circle,
    Ellipse,
    Diamond,
    Octagon,
    Hexagon,
}

/// Which border of its group a node belongs on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Position {
    #[default]
    Inside,
    Input,
    Output,
}

/// A part of a node, from its top, that edges can end at.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Row {
    pub port: String,
    pub top: f64,
    pub height: f64,
}

/// A group, or a set of elements in one that stay together.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Place {
    /// Without one the node is in no group.
    pub cluster: Option<usize>,
    pub together: Option<usize>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Node {
    /// Names the node and its colour.
    pub number: usize,
    pub place: Place,
    pub shape: Shape,
    pub size: Size,
    pub shield: Shield,
    /// An edge has the key of a qualified association here.
    pub has_key: bool,
    pub position: Position,
    /// Whether it is a port of a component, not of a state.
    pub is_component_port: bool,
    pub rows: Vec<Row>,
    /// Of the name beside a [`Shape::Port`].
    pub name_width: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Cluster {
    /// Names the cluster; the next three numbers are colours of its parts.
    pub number: usize,
    pub place: Place,
    /// Names the point that edges from and to the group end at.
    pub centre: String,
    /// Of its title and description, in whole pixels.
    pub title: (i64, i64),
    pub is_packed: bool,
    /// A `node` keeps its inner margin beside swimlanes.
    pub is_node_symbol: bool,
}

/// Elements that stay together inside the same group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Together {
    pub parent: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Target {
    Node(usize),
    Cluster(usize),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct End {
    pub target: Target,
    /// The row of the node it ends at.
    pub row: Option<String>,
    /// Of the text beside the end.
    pub text: Option<Size>,
    /// Of the role, which shows where the text would be if there is none.
    pub role: Option<Size>,
}

impl End {
    pub fn at(target: Target) -> Self {
        Self {
            target,
            row: None,
            text: None,
            role: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Sight {
    #[default]
    Shown,
    Hidden,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Pull {
    /// Its ends keep their order of ranks.
    #[default]
    Ranks,
    Free,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Line {
    /// Its colour; the next three numbers are colours of its labels.
    pub number: usize,
    pub tail: End,
    pub head: End,
    /// 1 keeps both ends in one rank.
    pub length: usize,
    /// Written from its end to its start, to the left or up.
    pub is_inverted: bool,
    /// The room its arrowheads need.
    pub head_margin: f64,
    pub label: Option<Size>,
    /// Around the label, for a symbol halfway the line.
    pub label_margin: f64,
    /// The label belongs to two edges, one half each.
    pub shares_label: bool,
    pub sight: Sight,
    pub pull: Pull,
    /// Lines with the same mark leave their start as one.
    pub same_tail: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Splines {
    #[default]
    Curved,
    Polyline,
    Orthogonal,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Flow {
    #[default]
    Down,
    Right,
}

/// A distance between nodes or ranks, in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Gap {
    /// At least this, and more for wide labels.
    AtLeast(f64),
    Exactly(f64),
    /// As the layout sees fit.
    Unset,
}

/// Where the title of a group stands above its members.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TitleSide {
    Left,
    Centre,
    Right,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Settings {
    pub title_side: TitleSide,
    pub between_nodes: Gap,
    pub between_ranks: Gap,
    pub splines: Splines,
    pub flow: Flow,
    pub has_swimlanes: bool,
    /// Attributes for dot that the document gives.
    pub extras: Vec<(&'static str, String)>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Plan {
    pub settings: Settings,
    /// In the order they were opened, parents first.
    pub clusters: Vec<Cluster>,
    pub togethers: Vec<Together>,
    pub nodes: Vec<Node>,
    pub lines: Vec<Line>,
}

/// Hands out the numbers that name everything in a graph; the diagram itself takes the first four.
#[derive(Debug)]
pub(crate) struct Numbers {
    next: usize,
}

impl Numbers {
    pub fn new() -> Self {
        Self { next: 6 }
    }

    pub fn for_node(&mut self) -> usize {
        self.take(1)
    }

    pub fn for_group_or_line(&mut self) -> usize {
        self.take(4)
    }

    fn take(&mut self, count: usize) -> usize {
        let first = self.next;
        self.next += count;
        first
    }
}
