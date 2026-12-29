//! Reads YAML line by line, as far as PlantUML knows it: every value is a text.
//! Follows PlantUML MIT yaml.parser.*. Copyright 2009-2024 Arnaud Roques.
use super::Value;
use crate::{
    RenderError,
    budget::Budget,
    kit::report::{Report, Statement, list_statements},
    parser::{self, BodySource},
};
use std::collections::HashMap;

/// How the lines of a block become one text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Joint {
    /// `|`
    Lines,
    /// `>`
    Words,
}

/// What stands on a line after its dashes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Content<'i> {
    Key(&'i str),
    Entry(&'i str, &'i str),
    List(&'i str, Vec<String>),
    /// The text is on the lines below.
    Block(&'i str, Joint),
    Text(&'i str),
}

/// The columns of the dashes, and the column and kind of what follows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Line<'i> {
    pub dashes: Vec<usize>,
    pub content: Option<(usize, Content<'i>)>,
}

#[derive(Clone, Debug)]
enum Part<'i> {
    Dash,
    Content(Content<'i>),
    /// An entry whose text was put together from several lines.
    Whole(&'i str, String),
}

struct Piece<'i> {
    statement: Statement<'i>,
    column: usize,
    part: Part<'i>,
}

pub(super) fn read(
    body: &BodySource<'_>,
    budget: &mut Budget,
) -> Result<(Value, Vec<String>), RenderError> {
    let statements = list_statements(body);
    let mut report = Report::default();
    let pieces = split(&statements, &mut report);
    budget.charge(pieces.len())?;
    let mut reader = Reader {
        pieces: &pieces,
        next: 0,
        report: &mut report,
        budget,
    };
    let value = reader.read_document()?;
    let messages = report.finish(body.document)?;
    Ok((value, messages))
}

/// The dashes and entries of all lines, blocks of text put together.
fn split<'d>(statements: &[Statement<'d>], report: &mut Report) -> Vec<Piece<'d>> {
    let mut pieces = Vec::new();
    let mut next = 0;
    while let Some(statement) = statements.get(next).copied() {
        next += 1;
        let line = match parser::yaml::parse(statement.text) {
            Ok(line) => line,
            Err(reason) => {
                report.leave_out(statement, reason);
                continue;
            }
        };
        let place = |column, part| Piece {
            statement,
            column,
            part,
        };
        pieces.extend(line.dashes.iter().map(|column| place(*column, Part::Dash)));
        match line.content {
            Some((column, Content::Block(key, joint))) => {
                let rows = &statements[next..];
                let is_inside = |row: &&Statement<'_>| {
                    row.text.trim().is_empty() || indent_of(row.text) > column
                };
                let rows = &rows[..rows.iter().take_while(is_inside).count()];
                next += rows.len();
                pieces.push(place(column, Part::Whole(key, join(rows, joint))));
            }
            Some((column, content)) => pieces.push(place(column, Part::Content(content))),
            None => {}
        }
    }
    pieces
}

/// A tab is as wide as four spaces.
pub(super) fn indent_of(text: &str) -> usize {
    let blanks = text.chars().take_while(|ch| matches!(ch, ' ' | '\t'));
    blanks.map(|ch| if ch == '\t' { 4 } else { 1 }).sum()
}

fn join(rows: &[Statement<'_>], joint: Joint) -> String {
    let rows: Vec<&str> = rows.iter().map(|row| row.text.trim()).collect();
    match joint {
        Joint::Lines => rows.join("\n").trim_end().to_owned(),
        Joint::Words => rows.join(" ").trim_end().to_owned(),
    }
}

struct Reader<'p, 'd> {
    pieces: &'p [Piece<'d>],
    next: usize,
    report: &'p mut Report,
    budget: &'p mut Budget,
}

impl<'p, 'd> Reader<'p, 'd> {
    fn read_document(&mut self) -> Result<Value, RenderError> {
        while let Some(piece) = self.peek(0) {
            if matches!(piece.part, Part::Content(Content::Text(_))) {
                self.skip("there is no key");
            } else {
                break;
            }
        }
        self.read_block(0, 1)
    }

    /// The next piece, if it stands at `least` or further right.
    fn peek(&self, least: usize) -> Option<&'p Piece<'d>> {
        self.pieces
            .get(self.next)
            .filter(|piece| piece.column >= least)
    }

    fn skip(&mut self, reason: &str) {
        self.report
            .leave_out(self.pieces[self.next].statement, reason);
        self.next += 1;
    }

    /// Everything from here on that stands at `least` or further right.
    fn read_block(&mut self, least: usize, depth: usize) -> Result<Value, RenderError> {
        self.budget.depth(depth)?;
        let Some(first) = self.peek(least) else {
            return Ok(Value::String(String::new()));
        };
        match &first.part {
            Part::Dash => {
                let mut values = Vec::new();
                loop {
                    values.extend(self.read_list(least, depth)?);
                    if self.peek(least).is_none() {
                        return Ok(Value::Array(values));
                    }
                    self.skip("it does not belong to the list above");
                }
            }
            Part::Content(Content::Text(_)) => Ok(Value::String(self.read_text(least))),
            _ => self.read_map(least, depth),
        }
    }

    fn read_list(&mut self, least: usize, depth: usize) -> Result<Vec<Value>, RenderError> {
        let mut values = Vec::new();
        while let Some(piece) = self.peek(least) {
            if !matches!(piece.part, Part::Dash) {
                break;
            }
            self.budget.item()?;
            self.next += 1;
            values.push(self.read_block(piece.column + 1, depth + 1)?);
        }
        Ok(values)
    }

    fn read_text(&mut self, least: usize) -> String {
        let mut words = Vec::new();
        while let Some(piece) = self.peek(least) {
            if let Part::Content(Content::Text(text)) = &piece.part {
                self.report.understand();
                self.next += 1;
                words.push(*text);
            } else {
                self.skip("it does not belong to the text above");
            }
        }
        words.join(" ")
    }

    /// A key that comes again replaces its value.
    fn read_map(&mut self, least: usize, depth: usize) -> Result<Value, RenderError> {
        let mut entries: Vec<(String, Value)> = Vec::new();
        let mut places: HashMap<&str, usize> = HashMap::new();
        while let Some(piece) = self.peek(least) {
            let (key, value) = match &piece.part {
                Part::Whole(key, text) => (*key, Some(Value::String(text.clone()))),
                Part::Content(Content::Entry(key, text)) => {
                    (*key, Some(Value::String((*text).to_owned())))
                }
                Part::Content(Content::List(key, items)) => {
                    let items = items.iter().cloned().map(Value::String);
                    (*key, Some(Value::Array(items.collect())))
                }
                Part::Content(Content::Key(key) | Content::Block(key, _)) => (*key, None),
                Part::Dash | Part::Content(Content::Text(_)) => {
                    self.skip("it does not belong to the entries above");
                    continue;
                }
            };
            self.budget.item()?;
            self.report.understand();
            self.next += 1;
            let value = match value {
                Some(value) => value,
                None => self.read_value(piece.column, depth + 1)?,
            };
            match places.get(key) {
                Some(place) => entries[*place].1 = value,
                None => {
                    places.insert(key, entries.len());
                    entries.push((key.to_owned(), value));
                }
            }
        }
        Ok(Value::Object(entries))
    }

    /// What belongs to a key at `column`; the dashes of a list may stand right below it.
    fn read_value(&mut self, column: usize, depth: usize) -> Result<Value, RenderError> {
        let is_list = self
            .peek(column)
            .is_some_and(|piece| piece.column == column && matches!(piece.part, Part::Dash));
        if is_list {
            self.budget.depth(depth)?;
            return self.read_list(column, depth).map(Value::Array);
        }
        self.read_block(column + 1, depth)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{RenderOptions, parser::test_support};

    fn read_all(text: &str) -> (Value, Vec<String>) {
        let mut budget = Budget::new(&RenderOptions::default());
        test_support::body((text, "yaml"), &mut budget, |body, budget| {
            read(&body, budget)
        })
        .unwrap()
    }

    fn text(text: &str) -> Value {
        Value::String(text.into())
    }

    fn entry(key: &str, value: Value) -> (String, Value) {
        (key.into(), value)
    }

    #[test]
    fn should_read_nested_maps_and_lists() {
        // given
        let source = "---\na: 1\nb:\n- c: x\n  d: [p, 'q, r']\n-   e:\n      f: true\n-\n  g: y\nh:\n  - i\n  - j\nk:\na: 2";
        // when
        let (value, left_out) = read_all(source);
        // then
        let expected = Value::Object(vec![
            entry("a", text("2")),
            entry(
                "b",
                Value::Array(vec![
                    Value::Object(vec![
                        entry("c", text("x")),
                        entry("d", Value::Array(vec![text("p"), text("q, r")])),
                    ]),
                    Value::Object(vec![entry(
                        "e",
                        Value::Object(vec![entry("f", text("true"))]),
                    )]),
                    Value::Object(vec![entry("g", text("y"))]),
                ]),
            ),
            entry("h", Value::Array(vec![text("i"), text("j")])),
            entry("k", text("")),
        ]);
        assert_eq!(value, expected);
        assert!(left_out.is_empty(), "{left_out:?}");
    }

    #[test]
    fn should_put_the_lines_of_a_text_together() {
        // given
        let source =
            "a: |\n  one\n    two: 2\n\n  three\nb: >\n  four\n  five\nc:\n  six\n  seven\nd: e";
        // when
        let (value, _) = read_all(source);
        // then
        let expected = [
            ("a", "one\ntwo: 2\n\nthree"),
            ("b", "four five"),
            ("c", "six seven"),
            ("d", "e"),
        ];
        let expected = expected.map(|(key, value)| entry(key, text(value)));
        assert_eq!(value, Value::Object(expected.to_vec()));
    }

    #[test]
    fn should_leave_out_lines_that_belong_to_nothing() {
        // given
        let source = "a: [b, c]\n- lost\nd: e";
        // when
        let (value, left_out) = read_all(source);
        // then
        let Value::Object(entries) = value else {
            panic!("{value:?}");
        };
        assert_eq!(entries.len(), 2);
        assert!(left_out[0].contains("- lost"), "{left_out:?}");
    }
}
