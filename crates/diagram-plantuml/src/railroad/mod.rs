//! Railroad diagrams of EBNF rules and regular expressions. Follows PlantUML MIT ebnf.PSystemEbnf and
//! regexdiagram.PSystemRegex. Copyright 2009-2024 Arnaud Roques.
mod names;
mod part;
pub(super) mod tile;

use super::{
    kit::{
        Input,
        draw::{NOTE_MARGIN, Sketch, draw_note},
        report::{Report, Statement, list_statements},
    },
    parser,
    sketch::{Element, Frame, Point, Shape},
    style::Style,
};
use crate::RenderError;
use part::{Looks, Pen};
use tile::Tile;

type Messages = Result<Vec<String>, RenderError>;

/// Above and below the rails of a rule.
const RULE_MARGIN: (f64, f64) = (10., 15.);
/// Above and below a comment that stands alone.
const NOTE_GAPS: (f64, f64) = (5., 15.);
/// Around a regular expression, inside the page's margin.
const INSET: f64 = 5.;
const PAGE_MARGIN: f64 = 10.;

/// A part of the source that is read as a whole.
struct Chunk<'d> {
    first: Statement<'d>,
    text: String,
}

pub(super) fn draw_ebnf(input: &Input<'_>, sketch: &mut Sketch<'_, '_>) -> Messages {
    let mut report = Report::default();
    let limit = sketch.context.budget.limits.nesting_depth;
    let mut page = Page::new(sketch);
    for chunk in split_rules(&list_statements(&input.body)) {
        page.sketch.context.budget.charge(chunk.text.len())?;
        if let Some(note) = read_note(&chunk.text) {
            page.add_note(note)?;
            report.understand();
            continue;
        }
        match parser::ebnf::parse(&chunk.text, limit) {
            Ok(rules) => {
                report.understand();
                for rule in rules {
                    page.add_rule(&rule)?;
                }
            }
            Err(reason) => {
                match parser::ebnf::find_unjoined(&chunk.text) {
                    Some(name) => page.add_named_error(name)?,
                    None => page.add_error()?,
                }
                report.leave_out(chunk.first, reason);
            }
        }
    }
    let Page { width, next, .. } = page;
    sketch.scene.frame = Some(Frame::new(width, next, PAGE_MARGIN));
    report.finish(input.body.document)
}

pub(super) fn draw_regex(input: &Input<'_>, sketch: &mut Sketch<'_, '_>) -> Messages {
    let mut report = Report::default();
    let limit = sketch.context.budget.limits.nesting_depth;
    let mut last: Option<(Statement<'_>, Tile)> = None;
    for statement in list_statements(&input.body) {
        let text = statement.text.trim();
        if text.is_empty() {
            continue;
        }
        sketch.context.budget.charge(text.len())?;
        match parser::regex::parse(text, limit) {
            Ok(tile) => {
                report.understand();
                if let Some((covered, _)) = last.replace((statement, tile)) {
                    report.remark(covered.line, "only the last expression is drawn");
                }
            }
            Err(reason) => report.leave_out(statement, reason),
        }
    }
    if let Some((_, tile)) = last {
        let mut page = Page::new(sketch);
        page.looks.names = names::find(&input.preamble.options);
        page.add_expression(&tile)?;
    }
    report.finish(input.body.document)
}

/// Rules end with the line that ends with `;`; a comment alone on its lines stands for itself.
fn split_rules<'d>(statements: &[Statement<'d>]) -> Vec<Chunk<'d>> {
    let mut chunks: Vec<Chunk<'d>> = Vec::new();
    let mut is_open = false;
    for statement in statements {
        let line = statement.text.trim();
        match chunks.last_mut().filter(|_| is_open) {
            Some(chunk) => {
                chunk.text.push('\n');
                chunk.text.push_str(statement.text.trim_end());
            }
            None if line.is_empty() => continue,
            None => chunks.push(Chunk {
                first: *statement,
                text: line.to_owned(),
            }),
        }
        let text = chunks.last().map_or("", |chunk| chunk.text.as_str());
        let is_comment = text.starts_with("(*") && text.matches("(*").count() == 1;
        let ends = if is_comment && !text.contains('=') {
            "*)"
        } else {
            ";"
        };
        is_open = !line.ends_with(ends) && read_note(text).is_none();
    }
    chunks
}

/// The text of a comment that is all of `text`.
fn read_note(text: &str) -> Option<&str> {
    let inside = text.strip_prefix("(*")?.strip_suffix("*)")?;
    let inside = inside.trim_matches('*');
    (!inside.contains("*)")).then(|| inside.trim())
}

/// Puts one thing below the other.
struct Page<'s, 'c, 'b> {
    sketch: &'s mut Sketch<'c, 'b>,
    looks: Looks,
    title: Style,
    next: f64,
    width: f64,
    count: usize,
}

impl<'s, 'c, 'b> Page<'s, 'c, 'b> {
    fn new(sketch: &'s mut Sketch<'c, 'b>) -> Self {
        let looks = Looks::find(sketch);
        let mut title = looks.name.clone();
        title.font.weight = 700;
        Self {
            sketch,
            looks,
            title,
            next: 0.,
            width: 0.,
            count: 0,
        }
    }

    fn add_note(&mut self, text: &str) -> Result<(), RenderError> {
        let words = self.sketch.words(text, &self.looks.note)?;
        let top = self.next + NOTE_GAPS.0;
        let shapes = draw_note(Point::new(0., top), &words, &self.looks.note);
        self.next = top + words.height + NOTE_MARGIN.1 + NOTE_GAPS.1;
        self.width = self.width.max(words.width + NOTE_MARGIN.0);
        self.sketch.add("railroad-note", shapes)
    }

    /// What stands in the place of a rule that cannot be read.
    fn add_error(&mut self) -> Result<(), RenderError> {
        let words = self.sketch.words("Syntax error!", &self.looks.name)?;
        let shape = words.at(Point::new(0., self.next));
        self.next += words.height;
        self.width = self.width.max(words.width);
        self.sketch.add("railroad-error", vec![shape])
    }

    /// The same below the name of the rule.
    fn add_named_error(&mut self, name: &str) -> Result<(), RenderError> {
        const ABOVE: f64 = 10.;
        const BELOW: f64 = 15.;
        let title = self.sketch.plain_words(name, &self.title)?;
        let shape = title.at(Point::new(0., self.next));
        self.next += title.height + ABOVE;
        self.width = self.width.max(title.width);
        self.sketch.add("railroad-error", vec![shape])?;
        self.add_error()?;
        self.next += BELOW;
        Ok(())
    }

    fn add_rule(&mut self, rule: &parser::ebnf::Rule) -> Result<(), RenderError> {
        let title = self.sketch.plain_words(&rule.name, &self.title)?;
        let look = self.looks.note.clone();
        let mut note = |text: &Option<String>| {
            let words = text.as_deref().map(|text| self.sketch.words(text, &look));
            words.transpose()
        };
        let above = note(&rule.notes.above)?;
        let below = note(&rule.notes.below)?;
        let notes = [&above, &below].into_iter().flatten();
        let width = notes.fold(title.width, |width, words| {
            width.max(words.width + NOTE_MARGIN.0)
        });
        let mut shapes: Vec<Shape> = Vec::new();
        if let Some(words) = &above {
            let left = (width - words.width - NOTE_MARGIN.0) / 2.;
            shapes.extend(draw_note(Point::new(left, self.next), words, &look));
            self.next += words.height + NOTE_MARGIN.1;
        }
        shapes.push(title.at(Point::new((width - title.width) / 2., self.next)));
        self.next += title.height;
        if let Some(words) = &below {
            let left = (width - words.width - NOTE_MARGIN.0) / 2.;
            shapes.extend(draw_note(Point::new(left, self.next), words, &look));
            self.next += words.height + NOTE_MARGIN.1;
        }
        self.sketch.add_element(Element {
            name: rule.name.clone(),
            shapes,
            ..Element::new(format!("rule-{}", self.count), "railroad-rule")
        })?;
        let part = part::measure(&rule.tile, self.sketch, &self.looks)?;
        self.width = self.width.max(width).max(part.width + 2. * part::LEAD);
        let line = self.next + RULE_MARGIN.0 + part.above;
        let mut pen = Pen::new(&self.looks, 1.5);
        pen.draw_between_circles(&part, line);
        let elements = pen.elements;
        self.next = line + part.below + RULE_MARGIN.1;
        self.add_drawn(elements)
    }

    fn add_expression(&mut self, tile: &Tile) -> Result<(), RenderError> {
        let part = part::measure(tile, self.sketch, &self.looks)?;
        let line = INSET + part.above;
        let mut pen = Pen::new(&self.looks, 1.);
        pen.draw(&part, Point::new(INSET, line));
        let elements = pen.elements;
        let (width, height) = (
            part.width + 2. * INSET,
            part.above + part.below + 2. * INSET,
        );
        self.sketch.scene.frame = Some(Frame::new(width, height, PAGE_MARGIN));
        self.add_drawn(elements)
    }

    fn add_drawn(&mut self, elements: Vec<Element>) -> Result<(), RenderError> {
        self.count += 1;
        for element in elements {
            self.sketch.add_element(element)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_split_rules_and_comments() {
        // given
        let lines = [
            "",
            "(* alone *)",
            "a = b,",
            "  c;",
            "(* x *) d = e;",
            "(* two",
            "lines *)",
            "f = g",
        ];
        let statements: Vec<_> = lines
            .iter()
            .enumerate()
            .map(|(index, text)| Statement {
                text,
                line: index + 1,
            })
            .collect();
        // when
        let chunks = split_rules(&statements);
        // then
        let texts: Vec<_> = chunks.iter().map(|chunk| chunk.text.as_str()).collect();
        let expected = [
            "(* alone *)",
            "a = b,\n  c;",
            "(* x *) d = e;",
            "(* two\nlines *)",
            "f = g",
        ];
        assert_eq!(texts, expected);
        assert_eq!(chunks[1].first.line, 3);
        assert_eq!(read_note(texts[3]), Some("two\nlines"));
        assert_eq!(read_note(texts[2]), None);
    }
}
