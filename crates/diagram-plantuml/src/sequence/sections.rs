//! The text of a note in sections with rules between them.
//! Translated from PlantUML MIT cucadiagram/BodyEnhanced2, cucadiagram/BodyEnhancedAbstract, klimt/shape/TextBlockLineBefore
//! and klimt/shape/UHorizontalLine. Copyright 2009-2024 Arnaud Roques.
use super::studio::{Studio, at, look_of_text, no_label, plain};
use crate::{
    RenderError, draw,
    klimt::{Drawing, place_beside},
    scene::Stroke,
    style::{Alignment, Style},
    text::{Label, Look},
};

const MARGIN: f64 = 4.;
/// Right of the text below a title.
const TITLE_MARGIN: f64 = 6.;
const TITLE_SIDES: f64 = 8.;
/// Between a rule and the edges of the note.
const SKIP: f64 = 1.;
/// A title stands this much higher than its rule.
const LIFT: f64 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mark {
    Dashes,
    Equals,
    Dots,
    Underscores,
}

impl Mark {
    fn of_line(line: &str) -> Option<Self> {
        let marks = [
            ("--", Self::Dashes),
            ("==", Self::Equals),
            ("..", Self::Dots),
            ("__", Self::Underscores),
        ];
        let found = marks
            .into_iter()
            .find(|(mark, _)| line.starts_with(mark) && line.ends_with(mark));
        found.map(|(_, mark)| mark).filter(|_| line != "...")
    }
}

#[derive(Clone, Debug)]
struct Rule {
    mark: Mark,
    title: Option<Label>,
}

/// A text with the rule above it.
#[derive(Clone, Debug)]
struct Section {
    rule: Option<Rule>,
    text: Label,
}

impl Section {
    /// How far the rule is below the top of the section, and the text below the rule.
    fn tops(&self) -> (f64, f64) {
        match &self.rule {
            None => (0., 0.),
            Some(Rule { title: None, .. }) => (0., MARGIN),
            Some(Rule {
                title: Some(title), ..
            }) => (title.height / 2., title.height / 2.),
        }
    }

    fn width(&self) -> f64 {
        match self.rule.as_ref().and_then(|rule| rule.title.as_ref()) {
            Some(title) => (self.text.width + TITLE_MARGIN).max(title.width + TITLE_SIDES),
            None => self.text.width,
        }
    }

    fn height(&self) -> f64 {
        let (rule_top, text_top) = self.tops();
        match &self.rule {
            None => self.text.height,
            Some(rule) => {
                let title_height = rule.title.as_ref().map_or(0., |title| title.height);
                rule_top + (text_top + self.text.height + MARGIN).max(title_height)
            }
        }
    }
}

/// Where rules start and end, seen from the text.
#[derive(Clone, Copy, Debug)]
pub(super) struct Span {
    pub left: f64,
    pub right: f64,
}

#[derive(Clone, Debug)]
pub(super) struct Sections {
    list: Vec<Section>,
    side: Alignment,
    stroke: Option<Stroke>,
    pub width: f64,
    pub height: f64,
}

impl Sections {
    /// `text` as one section whose rules are part of it.
    pub fn whole(
        studio: &mut Studio<'_, '_>,
        text: &str,
        style: &Style,
    ) -> Result<Self, RenderError> {
        let label = studio.text(text, find_look(style))?;
        Ok(Self::stack(
            vec![Section {
                rule: None,
                text: label,
            }],
            style,
        ))
    }

    /// `text` cut at the lines that are rules.
    pub fn cut(
        studio: &mut Studio<'_, '_>,
        text: &str,
        style: &Style,
    ) -> Result<Self, RenderError> {
        let lines = split_lines(text);
        let mut list = Vec::new();
        let (mut rule, mut from, mut nested) = (None, 0, 0usize);
        for (index, line) in lines.iter().enumerate() {
            studio.context.budget.charge(line.len() + 1)?;
            nested = count_nested(nested, line);
            let Some(mark) = Mark::of_line(line).filter(|_| nested == 0) else {
                continue;
            };
            list.push(Section {
                rule: rule.take(),
                text: set_lines(studio, &lines[from..index], style)?,
            });
            rule = Some(Rule {
                mark,
                title: set_title(studio, line, style)?,
            });
            from = index + 1;
        }
        if list.is_empty() {
            return Self::whole(studio, text, style);
        }
        list.push(Section {
            rule,
            text: set_lines(studio, &lines[from..], style)?,
        });
        Ok(Self::stack(list, style))
    }

    fn stack(list: Vec<Section>, style: &Style) -> Self {
        let widest = list.iter().map(Section::width).fold(0., f64::max);
        Self {
            width: widest.max(style.minimum_width.unwrap_or(0.)),
            height: list.iter().map(Section::height).sum(),
            side: style.align,
            stroke: draw::paint(style).stroke,
            list,
        }
    }

    pub fn link(&self) -> Option<String> {
        self.list.iter().find_map(|section| section.text.link())
    }

    /// Everything with the top left corner of the text at the origin.
    pub fn draw(&self, span: Span) -> Drawing {
        let mut drawing = Drawing::default();
        let mut top = 0.;
        for section in &self.list {
            let left = place_beside(self.side, self.width - section.width());
            let (rule_top, text_top) = section.tops();
            if let Some(rule) = &section.rule {
                self.draw_rule(&mut drawing, rule, (top + rule_top, span));
            }
            if !section.text.lines.is_empty() {
                let right = span.right - left - section.text.width;
                drawing.text(
                    at(left, top + rule_top + text_top),
                    &section.text.stretched(left - span.left, right),
                );
            }
            top += section.height();
        }
        drawing
    }

    fn draw_rule(&self, drawing: &mut Drawing, rule: &Rule, (y, span): (f64, Span)) {
        let (start, end) = (span.left + SKIP, span.right - SKIP);
        let title_width = rule.title.as_ref().map_or(0., |title| title.width);
        let half = (end - start - title_width) / 2.;
        let spans = match &rule.title {
            None => vec![(start, end)],
            Some(_) => vec![(start, start + half), (end - half, end)],
        };
        let rows: &[f64] = if rule.mark == Mark::Equals {
            &[0., 2.]
        } else {
            &[0.]
        };
        let stroke = self.find_stroke(rule.mark);
        for (from, to) in spans {
            rows.iter().for_each(|row| {
                drawing.line(&[at(from, y + row), at(to, y + row)], stroke.clone())
            });
        }
        if let Some(title) = &rule.title {
            drawing.text(at(start + half, y - title.height / 2. - LIFT), title);
        }
    }

    fn find_stroke(&self, mark: Mark) -> Option<Stroke> {
        match mark {
            Mark::Underscores => self.stroke.clone(),
            Mark::Dots => plain(&self.stroke, 1.).map(|stroke| Stroke {
                dash: vec![1., 2.],
                ..stroke
            }),
            Mark::Dashes | Mark::Equals => plain(&self.stroke, 1.),
        }
    }
}

fn find_look(style: &Style) -> Look {
    look_of_text(style).wrapped(style.maximum_width)
}

fn set_lines(
    studio: &mut Studio<'_, '_>,
    lines: &[&str],
    style: &Style,
) -> Result<Label, RenderError> {
    if lines.is_empty() {
        return Ok(no_label());
    }
    studio.typeset(&lines.join("\n"), find_look(style))
}

fn set_title(
    studio: &mut Studio<'_, '_>,
    line: &str,
    style: &Style,
) -> Result<Option<Label>, RenderError> {
    let title = line
        .get(2..line.len().saturating_sub(2))
        .map_or("", str::trim);
    if title.is_empty() {
        return Ok(None);
    }
    studio
        .typeset(title, look_of_text(style).on(Alignment::Left))
        .map(Some)
}

/// How many diagrams are open behind `line`; what they hold is no text.
fn count_nested(open: usize, line: &str) -> usize {
    match line.trim() {
        "}}" => open.saturating_sub(1),
        line if line.starts_with("{{") => open + 1,
        _ => open,
    }
}

/// The lines of a text, which end at line feeds and at `\n`; a doubled backslash stands for itself.
fn split_lines(text: &str) -> Vec<&str> {
    let mut lines = Vec::new();
    let (mut start, mut at) = (0, 0);
    let bytes = text.as_bytes();
    while let Some(byte) = bytes.get(at) {
        let used = match (byte, bytes.get(at + 1)) {
            (b'\n', _) => 1,
            (b'\\', Some(b'n')) => 2,
            (b'\\', Some(b'\\')) => {
                at += 2;
                continue;
            }
            _ => {
                at += 1;
                continue;
            }
        };
        lines.push(&text[start..at]);
        at += used;
        start = at;
    }
    lines.push(&text[start..]);
    lines
}
