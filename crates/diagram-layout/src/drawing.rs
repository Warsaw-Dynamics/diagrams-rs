//! The result of a layout.

use crate::geometry::{Cubic, Point, Rect};

/// Positions for everything in a graph, in the order of the input.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layout {
    /// Encloses nodes, frames, labels and routes; its corner is the origin.
    pub bounds: Rect,
    pub nodes: Vec<NodeLayout>,
    pub clusters: Vec<ClusterLayout>,
    pub edges: Vec<EdgeLayout>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct NodeLayout {
    pub id: String,
    pub centre: Point,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ClusterLayout {
    pub id: String,
    pub frame: Rect,
    /// Centre of the label.
    pub label: Option<Point>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EdgeLayout {
    pub id: String,
    /// Runs from tail to head.
    pub route: Route,
    /// Centre of the middle label.
    pub label: Option<Point>,
    /// Centre of the label at the tail.
    pub tail_label: Option<Point>,
    /// Centre of the label at the head.
    pub head_label: Option<Point>,
}

/// An edge's line, already cut at the outlines of its nodes.
#[derive(Clone, Debug, PartialEq)]
pub struct Route {
    pub path: Path,
    pub tail: RouteEnd,
    pub head: RouteEnd,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Path {
    /// Curves that follow each other; at least one.
    Curve(Vec<Cubic>),
    /// Corners of straight segments; at least two.
    Polyline(Vec<Point>),
}

/// Where a route ends, for drawing an arrowhead with its tip there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RouteEnd {
    pub point: Point,
    /// Unit vector that points off the route, into the node.
    pub direction: Point,
}
