//! Sets the marked-up text of graph diagrams as blocks.
//! Follows PlantUML MIT klimt.creole. Copyright 2009-2024 Arnaud Roques.
use super::{block::Block, look::Look};
use crate::klimt::as_java_does;
use crate::{
    RenderError,
    display::resolve_label,
    scene::{Color, Point},
    style::{Font, setting::Alignment, sheet::Style},
    text::{self, Context, embedded},
};

/// How a text is set.
#[derive(Clone, Debug)]
pub(super) struct Manner {
    pub font: Font,
    pub align: Alignment,
    /// The colour of horizontal rules.
    pub line: Color,
    /// Lines longer than this are broken between words.
    pub width: Option<f64>,
    pub reading: Reading,
}

/// How much of the markup at the start of a line counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Reading {
    /// Lists, too.
    Text,
    /// `*` and `#` stay as they are: names, members and what stands at links.
    Name,
}

impl Manner {
    pub fn of(style: &Style) -> Self {
        Self {
            font: style.font.clone(),
            align: style.align,
            line: style.line_color,
            width: style.maximum_width.filter(|width| *width > 0.),
            reading: Reading::Text,
        }
    }

    pub fn aligned(self, align: Alignment) -> Self {
        Self { align, ..self }
    }

    /// For names, members and what stands at links, where `*` starts no list.
    pub fn name(self) -> Self {
        Self {
            reading: Reading::Name,
            ..self
        }
    }

    pub fn sized(self, size: u16) -> Self {
        let font = Font { size, ..self.font };
        Self { font, ..self }
    }

    pub fn italic(self) -> Self {
        let font = Font {
            italic: true,
            ..self.font
        };
        Self { font, ..self }
    }
}

/// Puts guillemets in place of the brackets of `<<word>>`.
fn quote_stereotypes(text: &str, (open, close): (&str, &str)) -> String {
    let mut quoted = String::new();
    let mut rest = text;
    while let Some(start) = rest.find("<<") {
        let inside = &rest[start + 2..];
        let end = inside
            .find(['<', '>', '\n'])
            .filter(|end| *end > 0 && inside[*end..].starts_with(">>"));
        let Some(end) = end else {
            quoted.push_str(&rest[..start + 2]);
            rest = inside;
            continue;
        };
        quoted.extend([&rest[..start], open, inside[..end].trim(), close]);
        rest = &inside[end + 2..];
    }
    quoted + rest
}

/// Everything needed to turn text into shapes.
pub(super) struct Typesetter<'t, 'b> {
    pub context: &'t mut Context<'b>,
    pub look: &'t Look,
}

impl Typesetter<'_, '_> {
    /// Sets `text`, whose lines are separated by line feeds or `\n`.
    pub fn set(&mut self, text: &str, manner: &Manner) -> Result<Block, RenderError> {
        let text = quote_stereotypes(text, self.look.guillemets());
        let look = text::Look::tight(as_java_does(&manner.font))
            .ruled(manner.line)
            .on(manner.align)
            .wrapped(manner.width);
        let look = match manner.reading {
            Reading::Text => look,
            Reading::Name if embedded::has_diagram(&text) => look,
            Reading::Name => look.without_lists(),
        };
        let label = self.context.text(&text, &look)?;
        let block = Block {
            width: label.width,
            height: label.height,
            shapes: resolve_label(Point::new(0., 0.), &label),
            ..Block::default()
        };
        let padding = self.look.number("padding").unwrap_or(0.);
        Ok(block.padded(padding, padding))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{RenderOptions, budget::Budget};

    fn set(text: &str, width: Option<f64>) -> Block {
        let options = RenderOptions::default();
        let mut budget = Budget::new(&options);
        let mut context = Context::new(&mut budget);
        let look = Look::default();
        let mut typesetter = Typesetter {
            context: &mut context,
            look: &look,
        };
        let style = look.style::<&str>(&["class"], &[]);
        typesetter
            .set(
                text,
                &Manner {
                    width,
                    ..Manner::of(&style)
                },
            )
            .unwrap()
    }

    fn texts(block: &Block) -> Vec<&str> {
        let runs = block.shapes.iter().filter_map(|shape| match shape {
            crate::scene::Shape::Text(run) => Some(run.text.as_str()),
            _ => None,
        });
        runs.collect()
    }

    #[test]
    fn should_split_lines_at_escapes() {
        // given
        let text = "one\\ntwo\nthree";
        // when
        let block = set(text, None);
        // then
        assert_eq!(texts(&block), ["one", "two", "three"]);
        assert_eq!(block.height, 3. * set("one", None).height);
    }

    #[test]
    fn should_break_long_lines_between_words() {
        // given
        let text = "some words that do not fit";
        // when
        let block = set(text, Some(80.));
        // then
        assert!(block.width <= 85., "{}", block.width);
        assert_eq!(texts(&block).join(" "), text);
        assert!(block.height > set("some", None).height * 2.);
    }

    #[test]
    fn should_set_rules_lists_and_tables() {
        // given
        let text = "== Title\n----\n* item\n** inner\n|= a |= b |\n| c |<#red> d |\n<code>\n**raw**\n</code>";
        // when
        let block = set(text, None);
        // then
        assert_eq!(
            texts(&block),
            [
                "Title", "", "item", "inner", " a ", " b ", " c ", " d ", "**raw**"
            ]
        );
    }
}
