/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! The layout of Graphviz's `dot`, translated to Rust from Graphviz 16.1.0. It gives the same positions, to the last bit.
//!
//! Build a [`Graph`] with the attributes that DOT text would have, then call [`Graph::lay_out`]. The [`Layout`] has
//! positions for a renderer; colours and styles are passed on as they are in the attributes. [`Graph::draw`] goes further
//! and gives a [`Picture`]: what `dot -Tsvg` paints, in its order. [`Graph::draw_placed`] paints with places found elsewhere.
//!
//! ```
//! use graphviz_layout::{Graph, GraphKind, Value};
//!
//! let mut graph = Graph::new("g", GraphKind::Directed)?;
//! let root = graph.root();
//! graph.set(root, "rankdir", "LR")?;
//! graph.set_node_default(root, "shape", "box")?;
//!
//! let cluster = graph.add_subgraph(root, Some("cluster_0"))?;
//! graph.set(cluster, "label", "Group")?;
//! let a = graph.add_node(cluster, "a")?;
//! let b = graph.add_node(root, "b")?;
//! graph.set(b, "label", Value::Html("<b>second</b>"))?;
//! let edge = graph.add_edge(root, a, b, None)?;
//! graph.set(edge, "label", "next")?;
//!
//! let layout = graph.lay_out()?;
//! assert!(layout.nodes[0].center.x < layout.nodes[1].center.x);
//! assert_eq!(layout.clusters[0].name, "cluster_0");
//! let piece = &layout.edges[0].pieces[0];
//! assert!(piece.points.len() >= 4 && piece.end_arrow.is_some());
//! # Ok::<(), graphviz_layout::GvError>(())
//! ```
//!
//! Text sizes come from a [`TextMeasurer`], image sizes from [`ImageSizes`]. Other engines than `dot` in the attribute `layout`
//! are an error, as are graphs beyond fixed limits. With `charset=latin1` give one character for each byte of the text. [`Graph::set_cancel`] ends a layout that takes too long.

mod arrows;
mod cdt;
mod dotgen;
mod emit;
mod graph;
mod html;
mod input;
mod label;
mod model;
mod ns;
mod ortho;
mod output;
mod pack;
mod pathplan;
mod placed;
mod postproc;
mod route;
mod shapes;
#[cfg(test)]
mod testing;
mod text;
mod xlabels;

pub use emit::{Dash, Figure, Ink, Line, Page, Paint, Painted, Picture, Subject};
pub use graph::{GvError, GvResult};
pub use input::{Element, Graph, GraphKind, Value};
pub use label::usershape::ImageType;
pub use label::{ImageInfo, ImageSizes, NoImages};
pub use model::{AgStr, Boxf, EdgeId, GraphId, NodeId, Pointf};
pub use output::{
    Arrow, EdgePiece, Layout, Outline, PlacedCell, PlacedCluster, PlacedEdge, PlacedField,
    PlacedLabel, PlacedNode,
};
pub use placed::{PlacedLine, Placement, Sketch, SketchCluster, SketchEdge, SketchNode};
pub use shapes::draw::{Anchor, DrawOp, DrawText, Drawing, Fill};
pub use text::{EstimatedText, SpanMetrics, TextFont, TextMeasurer};

/// The state of a layout, for the comparison with the original in layout-oracle.
#[cfg(feature = "internals")]
pub mod internals {
    pub use crate::dotgen::Phase;
    pub use crate::graph::{AttrKind, Gv};
    pub use crate::html::{HtmlChild, HtmlData, HtmlImage, HtmlLabel, HtmlTable, HtmlText};
    pub use crate::model::*;
}
