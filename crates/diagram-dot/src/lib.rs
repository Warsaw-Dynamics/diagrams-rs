//! Draws graphs written in the DOT language, as Graphviz's `dot` does. No files, processes or network.
//!
//! ```
//! use diagram_dot::{RenderOptions, render};
//!
//! let drawn = render("digraph { a -> b }", &RenderOptions::default())?;
//! assert!(drawn.svg.contains("<svg"));
//! # Ok::<(), diagram_dot::RenderError>(())
//! ```
//!
//! Positions, sizes and shapes come from the crate `graphviz-layout`, a translation of dot. What is here is written from
//! the public documentation of the language, its attributes and colours at graphviz.org.

mod build;
mod color;
mod context;
mod engines;
mod font;
mod images;
mod notes;
mod paint;
mod radial;
mod support;
mod syntax;

pub use diagram_scene::{
    CancelReason, ColorScheme, IncludeRequest, IncludeResolver, IncludedSource, Includes,
    MeasurementReport, RenderControl, RenderError, RenderLimits, RenderOptions, RenderedDiagram,
    RenderedScene, TextMeasurement, TextMeasurer, scene,
};

use build::{BuiltGraph, build_graph};
use context::{Context, Room};
use diagram_scene::internal::{Measurer, child_control, validate_source};
use images::ImageFiles;
use notes::Notes;
use std::borrow::Cow;
use std::rc::Rc;
use syntax::{GraphKind, GraphSource, Parser, SyntaxError, Text};

/// A graph of a DOT file; its place in the list is the number to choose it by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DotGraph {
    /// Empty when the graph has no name.
    pub name: String,
    pub is_directed: bool,
}

/// Lists the graphs of a file, for [`RenderOptions::diagram`].
pub fn list_graphs(source: &str, limits: &RenderLimits) -> Result<Vec<DotGraph>, RenderError> {
    validate_source(source, limits)?;
    let mut parser = Parser::new(source, limits.nesting_depth).map_err(convert_error)?;
    let mut graphs = Vec::new();
    while let Some(graph) = parser.next_graph().map_err(convert_error)? {
        graphs.push(DotGraph {
            name: graph
                .name
                .as_ref()
                .map(Text::as_str)
                .unwrap_or_default()
                .to_owned(),
            is_directed: graph.kind == GraphKind::Directed,
        });
    }
    Ok(graphs)
}

/// The text of a DOT file: UTF-8 where the bytes are valid, else Latin-1, the other charset DOT knows.
pub fn decode(bytes: &[u8]) -> Cow<'_, str> {
    match std::str::from_utf8(bytes) {
        Ok(text) => Cow::Borrowed(text),
        Err(_) => Cow::Owned(bytes.iter().map(|&byte| char::from(byte)).collect()),
    }
}

/// Renders to SVG, without reading files or resolving external resources itself.
/// Blocks: run it off the UI thread. Deadlines and cancellation are cooperative.
pub fn render(source: &str, options: &RenderOptions) -> Result<RenderedDiagram, RenderError> {
    let rendered = render_scene(source, options)?;
    Ok(RenderedDiagram {
        svg: rendered.scene.to_svg(options.limits.svg_bytes)?,
        backend: "native DOT",
        upstream: "Graphviz 16.1.0",
        family: rendered.family,
        diagnostics: rendered.diagnostics,
        measurement: rendered.measurement,
        layout_work_units: rendered.layout_work_units,
    })
}

/// Renders to a display list, under the same rules as [`render`].
pub fn render_scene(source: &str, options: &RenderOptions) -> Result<RenderedScene, RenderError> {
    validate_source(source, &options.limits)?;
    let notes = Notes::default();
    let (includes, name) = (options.includes.clone(), options.source_name.clone());
    let context = Context {
        measurer: Rc::new(Measurer::new(options.text_measurement.clone()).into()),
        images: ImageFiles::new(includes, name, notes.clone()),
        notes,
        control: child_control(options),
        limits: options.limits.clone(),
        room: Room::default(),
    };
    context.checkpoint()?;
    let graph = choose_graph(source, options, &context.notes)?;
    let BuiltGraph { graph, names } = build_graph(&graph, &context)?;
    let picture = engines::draw(graph, &context)?;
    picture
        .warnings
        .iter()
        .for_each(|warning| context.notes.add(warning));
    let scene = paint::paint(picture, &names, &context)?.checked()?;
    let measurement = context.measurer.borrow().report();
    Ok(RenderedScene {
        scene,
        family: if names.is_directed {
            "digraph"
        } else {
            "graph"
        }
        .into(),
        measurement,
        layout_work_units: names.nodes.len() + names.edges.len(),
        diagnostics: context.notes.into_messages(),
    })
}

/// Reads up to the chosen graph; what follows cannot make it fail.
fn choose_graph(
    source: &str,
    options: &RenderOptions,
    notes: &Notes,
) -> Result<GraphSource, RenderError> {
    let mut parser = Parser::new(source, options.limits.nesting_depth).map_err(convert_error)?;
    let mut count = 0;
    while let Some(graph) = parser.next_graph().map_err(convert_error)? {
        if count < options.diagram {
            count += 1;
            continue;
        }
        match parser.next_graph() {
            Ok(None) => {}
            Ok(Some(_)) => notes.add(format!(
                "the file has more graphs than number {} shown here",
                count + 1
            )),
            Err(error) => notes.add(format!("what follows the graph cannot be read: {error}")),
        }
        return Ok(graph);
    }
    Err(RenderError::InvalidSource(match count {
        0 => "the DOT source holds no graph".into(),
        count => format!(
            "graph number {} was asked for but the file has {count}",
            options.diagram + 1
        ),
    }))
}

fn convert_error(error: SyntaxError) -> RenderError {
    RenderError::InvalidSource(error.to_string())
}
