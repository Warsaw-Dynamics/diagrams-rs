//! Blocks in other languages: graphs in DOT, and formulas, which are shown as they are written.
//! What the commands around a formula do follows PlantUML MIT math.PSystemMath.
//! Copyright 2009-2024 Arnaud Roques.
use super::{
    budget::Budget,
    kit::{
        Input,
        draw::{Sketch, area, fill_box},
        report::{Report, list_statements},
    },
    sketch::{Element, Point, Shape},
    style::{Color, Font, Style},
};
use crate::{RenderError, RenderLimits, RenderOptions, scene::Brush};

/// Draws the graph with the crate for DOT.
pub(super) fn draw_dot(
    input: &Input<'_>,
    sketch: &mut Sketch<'_, '_>,
) -> Result<Vec<String>, RenderError> {
    let text = &input.body.document.text[input.body.range.clone()];
    let drawn = diagram_dot::render_scene(text, &dot_options(sketch.context.budget))?;
    sketch.context.budget.charge(drawn.layout_work_units)?;
    for element in drawn.scene.elements {
        sketch.add_element(Element {
            id: element.id,
            name: element.name,
            owner: element.owner,
            target: element.target,
            link: element.link,
            tooltip: element.tooltip,
            shapes: element.shapes.into_iter().map(Shape::Drawn).collect(),
            ..Element::new("", find_kind(&element.kind))
        })?;
    }
    if let Some(Brush::Solid(color)) = drawn.scene.background {
        let [red, green, blue] = [color.red, color.green, color.blue].map(u32::from);
        sketch.scene.background = Color(red << 16 | green << 8 | blue);
    }
    Ok(drawn.diagnostics)
}

fn dot_options(budget: &Budget) -> RenderOptions {
    RenderOptions {
        limits: RenderLimits {
            layout_work: budget.limits.layout_work.saturating_sub(budget.work),
            ..budget.limits.clone()
        },
        control: budget.control.clone(),
        text_measurement: budget.text_measurement.clone(),
        ..RenderOptions::default()
    }
}

fn find_kind(kind: &str) -> &'static str {
    const KINDS: [&str; 4] = ["graph-node", "graph-edge", "graph-cluster", "graph-title"];
    let known = KINDS.into_iter().find(|known| *known == kind);
    known.unwrap_or("graph-background")
}

/// What stands around a formula in its block.
#[derive(Debug, Default, PartialEq)]
struct Formula<'t> {
    lines: Vec<&'t str>,
    color: Option<&'t str>,
    background: Option<&'t str>,
    scale: Option<f64>,
}

impl<'t> Formula<'t> {
    fn read(self, line: &'t str) -> Self {
        let line = line.trim();
        let (word, value) = line.split_once(' ').unwrap_or((line, ""));
        let number = value.trim().parse().ok();
        let number = number.filter(|value: &f64| (0.01..=1000.).contains(value));
        match (word.to_ascii_lowercase().as_str(), number) {
            ("color", _) => Self {
                color: Some(value.trim()),
                ..self
            },
            ("backgroundcolor", _) => Self {
                background: Some(value.trim()),
                ..self
            },
            ("scale", Some(scale)) => Self {
                scale: Some(scale),
                ..self
            },
            ("dpi", Some(dpi)) => Self {
                scale: Some(dpi / 96.),
                ..self
            },
            _ => {
                let mut lines = self.lines;
                lines.push(line);
                Self { lines, ..self }
            }
        }
    }
}

/// Shows a formula as text: there is no typesetting.
pub(super) fn draw_formula(
    input: &Input<'_>,
    sketch: &mut Sketch<'_, '_>,
) -> Result<Vec<String>, RenderError> {
    let statements = list_statements(&input.body);
    let written = statements
        .iter()
        .filter(|line| !line.text.trim().is_empty());
    let formula = written
        .clone()
        .fold(Formula::default(), |formula, line| formula.read(line.text));
    let base = sketch.skin.find(&["root"]);
    let size = f64::from(base.font.size) * formula.scale.unwrap_or(1.);
    let ink = formula.color.and_then(|name| sketch.color(name));
    let style = Style {
        font: Font {
            size: size.round().clamp(1., 200.) as u16,
            color: ink.map_or(base.font.color, |ink| {
                Color(u32::from_be_bytes([0, ink.red, ink.green, ink.blue]))
            }),
            ..base.font.clone()
        },
        ..base
    };
    let words = sketch.plain_words(&formula.lines.join("\n"), &style)?;
    let back = formula.background.and_then(|name| sketch.brush(name));
    let back = back.map(|back| fill_box(area(0., 0., words.width, words.height), back));
    let shapes = back.into_iter().chain([words.at(Point::new(0., 0.))]);
    sketch.add("formula", shapes.collect())?;
    let mut report = Report::default();
    let first = written.map(|line| line.line).next().unwrap_or(1);
    report.remark(first, "the formula is shown as it is written");
    report.finish(input.body.document)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_tell_commands_from_the_formula() {
        // given
        let lines = ["color red", "dpi 192", "x = y", "scale it"];
        // when
        let formula = lines.into_iter().fold(Formula::default(), Formula::read);
        // then
        let expected = Formula {
            lines: vec!["x = y", "scale it"],
            color: Some("red"),
            background: None,
            scale: Some(2.),
        };
        assert_eq!(formula, expected);
    }
}
