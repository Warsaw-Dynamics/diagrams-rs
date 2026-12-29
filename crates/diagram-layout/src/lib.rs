//! Layered layout of directed graphs: sized nodes, nested clusters and labelled edges in, positions and routes out.
//!
//! Units are points and y grows down. Sizes, offsets and sides are given as they appear in the drawing, whatever the
//! [`Direction`]. Results keep the order of the input: `layout.nodes[i]` belongs to `graph.nodes[i]`, and so on.
//!
//! ```
//! use diagram_layout::{Edge, Graph, Node, Size, layout};
//!
//! let graph = Graph {
//!     nodes: vec![Node::new("a", Size::new(54.0, 36.0)), Node::new("b", Size::new(54.0, 36.0))],
//!     edges: vec![Edge::new("a-b", "a", "b")],
//!     ..Graph::default()
//! };
//! let drawing = layout(&graph, &|| false)?;
//! assert!(drawing.nodes[0].centre.y < drawing.nodes[1].centre.y);
//! # Ok::<(), diagram_layout::LayoutError>(())
//! ```

mod attach;
mod axes;
mod centring;
mod columns;
mod connect;
mod corridor;
mod curves;
mod drawing;
mod end_labels;
mod error;
mod flats;
mod geometry;
mod graph;
mod heights;
mod layers;
mod nesting;
mod ordering;
mod orthogonal;
mod output;
mod problem;
mod ranking;
mod reader;
mod routes;
mod rows;
mod sets;
mod simplex;
mod solve;
mod titles;
mod watch;

pub use drawing::{ClusterLayout, EdgeLayout, Layout, NodeLayout, Path, Route, RouteEnd};
pub use error::LayoutError;
pub use geometry::{Cubic, Point, Rect, Size};
pub use graph::{
    Cluster, ClusterLabel, ClusterRanking, Direction, Edge, EdgeOrder, EdgeStyle, Graph,
    LabelAlign, LabelSide, Limits, Node, Outline, Port, PortPosition, RankGroup, RankKind, Ranking,
    Settings, Side,
};

use output::present;
use reader::{read_centres, read_graph};
use solve::place;
use watch::Watch;

/// Lays out `graph`. `is_cancelled` is polled often; once it returns true the result is [`LayoutError::Cancelled`].
pub fn layout(graph: &Graph, is_cancelled: &dyn Fn() -> bool) -> Result<Layout, LayoutError> {
    let watch = Watch(is_cancelled);
    watch.check()?;
    let problem = read_graph(graph)?;
    Ok(present(graph, place(&problem, watch)?))
}

/// Joins nodes whose centres the caller chose, in the order of `graph.nodes`, by straight edges and draws the frames
/// around them. Direction, ranks and spacing of `graph` have no effect. Everything moves together so that the drawing
/// starts at the origin.
pub fn connect(
    graph: &Graph,
    centres: &[Point],
    is_cancelled: &dyn Fn() -> bool,
) -> Result<Layout, LayoutError> {
    let graph = Graph {
        settings: Settings {
            direction: Direction::TopToBottom,
            edge_style: EdgeStyle::Straight,
            ..graph.settings.clone()
        },
        ..graph.clone()
    };
    let watch = Watch(is_cancelled);
    watch.check()?;
    let problem = read_graph(&graph)?;
    let centres = read_centres(centres, &problem)?;
    Ok(present(&graph, connect::join(&problem, centres, watch)?))
}
