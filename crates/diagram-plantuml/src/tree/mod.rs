//! Mind maps and work breakdown structures. Behaviour and look follow PlantUML MIT mindmap.* and wbs.*.
//! Copyright 2009-2024 Arnaud Roques.
mod bubble;
mod build;
pub(super) mod lexer;
mod mindmap;
pub(super) mod syntax;
mod tetris;
mod wbs;

use super::{
    kit::{Input, draw::Sketch},
    sketch::{Element, Shape},
    style::{Style, setting::Edges},
};
use crate::RenderError;
use build::{Builder, Tree};
use syntax::Family;

pub(super) fn draw_mindmap(
    input: &Input<'_>,
    sketch: &mut Sketch<'_, '_>,
) -> Result<Vec<String>, RenderError> {
    let (tree, messages) = Builder::read(Family::Mindmap, input, sketch)?;
    mindmap::draw(sketch, &tree)?;
    Ok(messages)
}

pub(super) fn draw_wbs(
    input: &Input<'_>,
    sketch: &mut Sketch<'_, '_>,
) -> Result<Vec<String>, RenderError> {
    let (tree, messages) = Builder::read(Family::Wbs, input, sketch)?;
    wbs::draw(sketch, &tree)?;
    Ok(messages)
}

/// The look of an idea, which takes over what the ideas above it hand down.
fn find_style(sketch: &Sketch<'_, '_>, tree: &Tree, diagram: &str, idea: usize) -> Style {
    let mut queries = tree.climb(idea).map(|idea| tree.describe(diagram, idea));
    let own = queries.next().unwrap_or_default();
    let above: Vec<_> = queries.collect();
    sketch.skin.style_below(&own, &above)
}

/// What stands around a text without a box.
fn bare_insets(left: f64, right: f64) -> Edges {
    Edges {
        top: 1.,
        right,
        bottom: 1.,
        left,
    }
}

fn name_idea(idea: usize) -> String {
    format!("idea-{idea}")
}

fn name_node(tree: &Tree, idea: usize, kind: &'static str, shapes: Vec<Shape>) -> Element {
    let node = &tree.ideas[idea];
    Element {
        name: node.label.trim().to_owned(),
        owner: node.parent.map_or_else(String::new, name_idea),
        shapes,
        ..Element::new(name_idea(idea), kind)
    }
}
