//! Wireframes. Translated from PlantUML MIT salt.*. Copyright 2009-2024 Arnaud Roques.
mod grid;
mod measure;
mod paint;
pub(super) mod syntax;

use super::{
    budget::invalid,
    kit::{
        Input,
        draw::Sketch,
        report::{Report, list_statements},
    },
    klimt::find_element_limits,
    parser::{self, salt::Wireframe},
    sketch::{Frame, Point},
    style::{Color, Style, color::ColorScheme},
};
use crate::{RenderError, scene::Color as SceneColor};
use measure::{Measurer, Panel, Size};
use paint::Painter;
use std::collections::HashMap;

/// Deepest nesting of panels; more would exhaust the stack.
const MOST_PANELS: usize = 60;
const FONT_SIZE: u16 = 12;
/// Around the page, in pixels.
const MARGIN: f64 = 5.;

pub(super) fn draw(
    input: &Input<'_>,
    sketch: &mut Sketch<'_, '_>,
) -> Result<Vec<String>, RenderError> {
    let statements = list_statements(&input.body);
    let statements: Vec<_> = statements
        .into_iter()
        .filter(|statement| statement.text.trim() != "salt")
        .collect();
    let depth = sketch.context.budget.limits.nesting_depth.min(MOST_PANELS);
    let Wireframe { root, lost } =
        parser::salt::parse(&statements, depth).map_err(|(line, reason)| invalid(line, reason))?;
    let scheme = sketch.context.budget.color_scheme();
    let mut measurer = Measurer {
        style: choose_style(sketch),
        sketch: &mut *sketch,
        pixels: HashMap::new(),
    };
    let panel = measurer.measure(&root)?;
    let mut painter = Painter::new(scheme, sketch.context.budget.control.clone());
    painter.paint(&panel, Point::new(0., 0.), panel.size);
    sketch.context.budget.checkpoint()?;
    for (kind, shapes) in painter.into_layers() {
        sketch.add(kind, shapes)?;
    }
    let size = fit_page(sketch, &panel)?;
    sketch.scene.frame = Some(Frame::new(size.width, size.height, MARGIN));
    let mut report = Report::default();
    for (line, text) in lost {
        let text: String = text.chars().take(120).collect();
        report.remark(
            line,
            format!("left out {text:?}: it has no place in the wireframe"),
        );
    }
    report.finish(input.body.document)
}

/// The room of `panel`, and of its open lists, which take none in the layout.
fn fit_page(sketch: &mut Sketch<'_, '_>, panel: &Panel) -> Result<Size, RenderError> {
    if panel.has_open_list() {
        let drawn = find_element_limits(&sketch.scene.elements, sketch.context.budget)?;
        return Ok(Size::new(
            panel.size.width.max(drawn.max_x),
            panel.size.height.max(drawn.max_y),
        ));
    }
    Ok(panel.size)
}

/// Black on white whatever the document's styles say, as PlantUML draws it.
fn choose_style(sketch: &Sketch<'_, '_>) -> Style {
    let style = sketch.skin.find(&["root"]);
    let ink = match sketch.context.budget.color_scheme() {
        ColorScheme::Light => SceneColor::BLACK,
        ColorScheme::Dark => SceneColor::WHITE,
    };
    let rgb = [ink.red, ink.green, ink.blue]
        .iter()
        .fold(0, |rgb, part| rgb << 8 | u32::from(*part));
    Style {
        font: super::style::Font {
            family: "SansSerif".into(),
            size: FONT_SIZE,
            color: Color(rgb),
            weight: 400,
            italic: false,
        },
        ..style
    }
}
