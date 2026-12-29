//! Diagrams inside labels, between `{{` and `}}`. Follows PlantUML MIT EmbeddedDiagram.
//! Copyright 2009-2024 Arnaud Roques.
use super::{pictures::Art, *};
use crate::{
    RenderedScene,
    budget::Budget,
    render_embedded,
    scene::{Brush, Color, Point, Rect, RectShape, Style},
};

const REMARK: &str = "a diagram inside a label";
/// The words that may follow `{{`.
const KINDS: [&str; 18] = [
    "board",
    "chart",
    "chen",
    "creole",
    "ditaa",
    "ebnf",
    "files",
    "gantt",
    "json",
    "mindmap",
    "nwdiag",
    "packetdiag",
    "regex",
    "salt",
    "uml",
    "wbs",
    "wire",
    "yaml",
];

/// A stretch of a label.
#[derive(Debug, PartialEq)]
enum Part {
    Markup(String),
    /// A diagram with its `@start` and `@end` lines.
    Diagram(String),
}

pub(crate) fn find_kind(line: &str) -> Option<&str> {
    match line.trim().strip_prefix("{{")? {
        "" => Some("uml"),
        word => KINDS.contains(&word).then_some(word),
    }
}

/// Where a diagram starts in a label.
struct Opening<'t> {
    /// Nothing if the diagram is on the first line.
    before: Option<&'t str>,
    kind: &'t str,
    /// Starts after the line with `{{`.
    body: &'t str,
    /// Between the lines of the body.
    separator: &'static str,
}

/// Lines of a label end with a line feed or with `\n`; both may occur in one label.
const SEPARATORS: [&str; 2] = ["\n", "\\n"];

fn find_opening(text: &str) -> Option<Opening<'_>> {
    text.match_indices("{{").find_map(|(at, _)| {
        let before = match text[..at].trim_end_matches(' ') {
            "" => None,
            lines => Some(SEPARATORS.iter().find_map(|end| lines.strip_suffix(end))?),
        };
        let ends = SEPARATORS.map(|separator| Some((text[at..].find(separator)?, separator)));
        let (end, separator) = ends.into_iter().flatten().min()?;
        Some(Opening {
            before,
            kind: find_kind(&text[at..at + end])?,
            body: &text[at + end + separator.len()..],
            separator,
        })
    })
}

/// The parts of a label that holds a diagram.
fn split(text: &str) -> Vec<Part> {
    let mut parts = Vec::new();
    let mut rest = Some(text);
    while let Some(opening) = rest.and_then(find_opening) {
        let mut used = 0;
        let lines = opening.body.split(opening.separator);
        let mut lines = lines.inspect(|line| used += line.len() + opening.separator.len());
        parts.extend(opening.before.map(|text| Part::Markup(text.to_owned())));
        parts.push(Part::Diagram(take_diagram(opening.kind, &mut lines)));
        rest = opening.body.get(used..);
    }
    parts.extend(rest.map(|text| Part::Markup(text.to_owned())));
    parts
}

/// The diagram whose first line was just read, up to the `}}` that belongs to it.
pub(crate) fn take_diagram<'t>(kind: &str, lines: &mut impl Iterator<Item = &'t str>) -> String {
    let mut depth = 1;
    let body = lines.take_while(|line| {
        depth += usize::from(find_kind(line).is_some());
        depth -= usize::from(line.trim() == "}}");
        depth > 0
    });
    let start = [format!("@start{kind}")].into_iter();
    let lines: Vec<_> = start
        .chain(body.map(str::to_owned))
        .chain([format!("@end{kind}")])
        .collect();
    lines.join("\n")
}

pub(crate) fn has_diagram(text: &str) -> bool {
    find_opening(text).is_some()
}

impl Context<'_> {
    pub(super) fn with_diagrams(
        &mut self,
        text: &str,
        syntax: Syntax,
        look: &Look,
    ) -> Result<Label, RenderError> {
        let mut lines = Vec::new();
        for part in split(text) {
            match part {
                Part::Markup(text) => {
                    let document = parse(&text, syntax, self.budget)
                        .map_err(|error| self.origins.label_error(&text, error))?;
                    self.remarks.extend(document.remarks);
                    lines.extend(self.place(document.blocks, look)?);
                }
                Part::Diagram(source) => lines.push(self.embed(&source, look)?),
            }
        }
        Ok(stack(lines, look.side))
    }

    fn embed(&mut self, source: &str, look: &Look) -> Result<Placed, RenderError> {
        let art = self.picture(source, &look.base.font)?;
        Ok(Placed {
            line: stack_line(vec![pictures::measured(art, look.base.clone())], look),
            side: None,
        })
    }

    /// Draws a diagram, or says in its place why it cannot be drawn.
    pub fn picture(&mut self, source: &str, font: &Font) -> Result<Art, RenderError> {
        match draw(source, self.budget) {
            Err(error @ (RenderError::InvalidSource(_) | RenderError::UnsupportedFeature(_))) => {
                self.remarks.insert(format!("{REMARK}: {error}"));
                self.draw_placeholder("diagram", &RunStyle::plain(font.clone()))
            }
            drawn => {
                let (art, diagnostics) = drawn?;
                let remarks = diagnostics.iter();
                self.remarks.extend(remarks.map(|remark| describe(remark)));
                Ok(art)
            }
        }
    }
}

fn describe(remark: &str) -> String {
    let remark = remark.trim_start_matches("PlantUML: ");
    match remark.starts_with(REMARK) {
        true => remark.to_owned(),
        false => format!("{REMARK}: {remark}"),
    }
}

fn draw(source: &str, budget: &mut Budget) -> Result<(Art, Vec<String>), RenderError> {
    let RenderedScene {
        scene, diagnostics, ..
    } = render_embedded(source, budget)?;
    let offset = Point::new(-scene.bounds.x, -scene.bounds.y);
    let (width, height) = (scene.bounds.width.ceil(), scene.bounds.height.ceil());
    // PlantUML leaves out paper of the usual colour.
    let paper = scene
        .background
        .filter(|brush| *brush != Brush::Solid(Color::WHITE))
        .map(|brush| {
            Shape::Rect(RectShape {
                bounds: Rect::new(Point::new(0., 0.), width, height),
                radius: 0.,
                style: Style::filled(brush),
            })
        });
    let shapes = scene.elements.iter().flat_map(|element| &element.shapes);
    let shapes = shapes.map(|shape| shape.translated(offset));
    let art = Art {
        shapes: paper.into_iter().chain(shapes).collect(),
        width,
        height,
    };
    Ok((art, diagnostics))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_cut_diagrams_out_of_a_label() {
        // given
        let text = "\nbefore\n {{salt\n{ a }\n{{\nx\n}}\n}}\n\nafter {{x}}";
        // when
        let parts = split(text);
        // then
        let salt = "@startsalt\n{ a }\n{{\nx\n}}\n@endsalt";
        assert_eq!(
            parts,
            [
                Part::Markup("\nbefore".into()),
                Part::Diagram(salt.into()),
                Part::Markup("\nafter {{x}}".into()),
            ]
        );
        let mixed = text
            .replacen("\n {{", "\\n{{", 1)
            .replace("\nafter", "\\nafter");
        assert_eq!(split(&mixed).len(), 3);
        assert_eq!(split(&mixed)[..2], parts[..2]);
        assert!(has_diagram(text) && !has_diagram("after {{x}}"));
    }
}
