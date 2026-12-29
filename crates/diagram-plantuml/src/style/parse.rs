//! `<style>` blocks: nested selectors, variables and declarations.
//! Accepted forms follow PlantUML MIT RawStyleParser. Copyright 2009-2024 Arnaud Roques.
use super::{
    color::ColorScheme,
    setting::{self, Rejection, Setting},
    sheet::{Depth, Rule, Selector, Sheet, clean_stereotype},
};
use std::collections::HashMap;

/// Selector lists multiply when nested; past this many alternatives the rest are dropped.
const MOST_ALTERNATIVES: usize = 256;
const DEEPEST_NESTING: usize = 32;
const MOST_RULES: usize = 20_000;

/// Something in a style that was left out, at a line of the expanded text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Problem {
    pub line: usize,
    pub message: String,
}

#[derive(Debug, Default)]
pub(crate) struct Parsed {
    pub rules: Vec<Rule>,
    pub problems: Vec<Problem>,
}

impl Parsed {
    pub fn sheet(self) -> Sheet {
        Sheet::new(self.rules)
    }

    fn without_empty_rules(mut self) -> Self {
        self.rules.retain(|rule| !rule.settings.is_empty());
        self
    }
}

/// Reads the lines between `<style>` and `</style>`, each with its line number.
/// Mistakes are reported and skipped; blocks still open at the end are closed.
pub(crate) fn parse(lines: &[(usize, &str)], scheme: ColorScheme) -> Parsed {
    let mut reader = Reader {
        scheme,
        parsed: Parsed::default(),
        blocks: Vec::new(),
        variables: HashMap::new(),
        pending: String::new(),
    };
    let mut comment = Comment::None;
    for (line, text) in lines {
        let code = strip_comments(text, &mut comment);
        reader.read_line(*line, &code);
    }
    let last = lines.last().map_or(1, |(line, _)| *line);
    reader.flush(last);
    while !reader.blocks.is_empty() {
        reader.close(last);
    }
    reader.parsed.without_empty_rules()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Comment {
    None,
    Slash,
    Quote,
}

impl Comment {
    fn closing(self) -> &'static str {
        match self {
            Self::Quote => "'/",
            Self::Slash | Self::None => "*/",
        }
    }
}

fn strip_comments(text: &str, open: &mut Comment) -> String {
    let mut code = String::new();
    let mut rest = text;
    while !rest.is_empty() {
        if *open != Comment::None {
            let Some(end) = rest.find(open.closing()) else {
                return code;
            };
            rest = &rest[end + 2..];
            *open = Comment::None;
            continue;
        }
        let next = [("/*", Comment::Slash), ("/'", Comment::Quote)]
            .into_iter()
            .filter_map(|(mark, kind)| Some((rest.find(mark)?, kind)))
            .min_by_key(|(at, _)| *at);
        let Some((at, kind)) = next else {
            code.push_str(rest);
            break;
        };
        code.push_str(&rest[..at]);
        rest = &rest[at + 2..];
        *open = kind;
    }
    let trimmed = code.trim_start();
    if trimmed.starts_with("//") || trimmed.starts_with('\'') {
        return String::new();
    }
    match code.find(" //") {
        Some(at) => code[..at].to_owned(),
        None => code,
    }
}

struct Reader {
    scheme: ColorScheme,
    parsed: Parsed,
    blocks: Vec<Block>,
    variables: HashMap<String, String>,
    /// Text since the last `{`, `}` or `;`, possibly a selector that goes on.
    pending: String,
}

struct Block {
    selectors: Vec<Selector>,
    settings: Vec<Setting>,
    applies: Applies,
    /// Where its rules stand: before those of the blocks inside it, which must win.
    first_rule: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Applies {
    Yes,
    /// Inside a `@media` rule for the other colour scheme.
    No,
}

impl Reader {
    fn read_line(&mut self, line: usize, code: &str) {
        for ch in code.chars() {
            match ch {
                '{' => self.open(line),
                '}' => self.close(line),
                ';' if self.is_declaration_done() => self.flush(line),
                _ => self.pending.push(ch),
            }
        }
        // A selector list may go on after a comma, and its brace may stand on the next line.
        let text = self.pending.trim_end();
        if text.ends_with(',') || self.may_be_selector() {
            self.pending.push(' ');
        } else {
            self.flush(line);
        }
    }

    /// `LineStyle 5;5` keeps its semicolon: only digits follow it.
    fn is_declaration_done(&self) -> bool {
        !self.pending.to_ascii_lowercase().contains("linestyle") || self.pending.ends_with(';')
    }

    fn may_be_selector(&self) -> bool {
        let text = self.pending.trim();
        text.is_empty()
            || (text.split_whitespace().count() == 1 && !text.contains(':'))
            || text.starts_with('@')
            || text.ends_with('*')
    }

    fn open(&mut self, line: usize) {
        let text = std::mem::take(&mut self.pending);
        // The last piece names the block; what precedes it is a declaration without an end.
        let text = text.trim().trim_end_matches(':').trim();
        let parent = self.blocks.last();
        let applies = match parent {
            Some(block) if block.applies == Applies::No => Applies::No,
            _ => self.read_media(text),
        };
        let selectors = if text.starts_with('@') {
            parent.map_or_else(
                || vec![Selector::default()],
                |block| block.selectors.clone(),
            )
        } else {
            let own = read_selectors(text);
            let outer = parent.map_or_else(
                || vec![Selector::default()],
                |block| block.selectors.clone(),
            );
            combine(&outer, &own)
        };
        let first_rule = self.parsed.rules.len();
        let applies = if self.blocks.len() >= DEEPEST_NESTING || first_rule >= MOST_RULES {
            self.report(
                line,
                format!("style block {text:?} is one too many or too deep"),
            );
            Applies::No
        } else {
            applies
        };
        self.parsed
            .rules
            .extend(selectors.iter().map(|selector| Rule {
                selector: selector.clone(),
                settings: Vec::new(),
                after: 0,
            }));
        self.blocks.push(Block {
            selectors,
            settings: Vec::new(),
            applies,
            first_rule,
        });
    }

    fn read_media(&self, text: &str) -> Applies {
        let lower = text.to_ascii_lowercase();
        let wanted = match self.scheme {
            ColorScheme::Light => "light",
            ColorScheme::Dark => "dark",
        };
        if lower.starts_with("@media") && !lower.contains(wanted) {
            return Applies::No;
        }
        Applies::Yes
    }

    fn close(&mut self, line: usize) {
        self.flush(line);
        if let Some(block) = self.blocks.pop() {
            self.keep(block);
        }
    }

    fn keep(&mut self, block: Block) {
        if block.applies == Applies::No {
            return;
        }
        let rules = self.parsed.rules[block.first_rule..].iter_mut();
        for rule in rules.take(block.selectors.len()) {
            rule.settings = block.settings.clone();
        }
    }

    /// Takes the pending text as a declaration.
    fn flush(&mut self, line: usize) {
        let text = std::mem::take(&mut self.pending);
        let text = text.trim().trim_end_matches(';').trim();
        if text.is_empty() {
            return;
        }
        let (name, value) = split_declaration(text);
        if let Some(variable) = name.strip_prefix("--") {
            self.variables.insert(variable.to_owned(), value.to_owned());
            return;
        }
        let value = self.substitute(value);
        if self.blocks.is_empty() {
            self.report(line, format!("style property {text:?} is outside a block"));
            return;
        }
        match setting::read(name, &value, self.scheme) {
            Ok(settings) => self.add(settings),
            Err(reason) => self.report(line, describe(name, &value, reason)),
        }
    }

    fn add(&mut self, settings: Vec<Setting>) {
        if let Some(block) = self.blocks.last_mut() {
            block.settings.extend(settings);
        }
    }

    fn substitute(&self, value: &str) -> String {
        let Some(start) = value.find("var(") else {
            return value.to_owned();
        };
        let Some(length) = value[start..].find(')') else {
            return value.to_owned();
        };
        let name = value[start + 4..start + length]
            .trim()
            .trim_start_matches('-');
        let known = self.variables.get(name).map_or("", String::as_str);
        format!("{}{known}{}", &value[..start], &value[start + length + 1..])
    }

    fn report(&mut self, line: usize, message: String) {
        self.parsed.problems.push(Problem { line, message });
    }
}

pub(super) fn describe(name: &str, value: &str, reason: Rejection) -> String {
    match reason {
        Rejection::UnknownProperty => format!("unknown style property {name:?}"),
        Rejection::BadValue => format!("style property {name} cannot be {value:?}"),
        Rejection::NotDrawn => format!("style property {name} is not drawn"),
    }
}

fn split_declaration(text: &str) -> (&str, &str) {
    let end = text
        .find(|ch: char| ch.is_whitespace() || ch == ':')
        .unwrap_or(text.len());
    let value = text[end..].trim_start().trim_start_matches(':').trim();
    (&text[..end], value)
}

fn read_selectors(text: &str) -> Vec<Selector> {
    text.split(',')
        .map(read_selector)
        .take(MOST_ALTERNATIVES)
        .collect()
}

fn read_selector(text: &str) -> Selector {
    let text = text.trim();
    let every_level = text.ends_with('*');
    let selector = text
        .trim_end_matches('*')
        .split_whitespace()
        .fold(Selector::default(), |selector, word| {
            selector.nest(&read_word(word.trim_start_matches(':'), every_level))
        });
    let below = every_level.then_some(Depth::From(0));
    Selector {
        depth: selector.depth.or(below),
        ..selector
    }
}

fn read_word(word: &str, every_level: bool) -> Selector {
    let lower = word.to_ascii_lowercase();
    if let Some(level) = lower
        .strip_prefix("depth(")
        .and_then(|rest| rest.strip_suffix(')'))
        && let Ok(level) = level.trim().parse()
    {
        let depth = if every_level {
            Depth::From(level)
        } else {
            Depth::Exactly(level)
        };
        return Selector {
            depth: Some(depth),
            ..Selector::default()
        };
    }
    let mut parts = word.split('.');
    Selector {
        names: parts
            .next()
            .map(setting::clean)
            .filter(|name| !name.is_empty())
            .into_iter()
            .collect(),
        stereotypes: parts.map(clean_stereotype).collect(),
        depth: None,
    }
}

fn combine(outer: &[Selector], inner: &[Selector]) -> Vec<Selector> {
    outer
        .iter()
        .flat_map(|outer| inner.iter().map(|inner| outer.nest(inner)))
        .take(MOST_ALTERNATIVES)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{super::sheet::Query, *};
    use crate::scene::Color;

    fn read(source: &str) -> Parsed {
        let lines: Vec<_> = source.lines().enumerate().collect();
        parse(&lines, ColorScheme::Light)
    }

    #[test]
    fn should_nest_selectors_lists_and_stereotypes() {
        // given
        let source = "sequenceDiagram {
  actor, participant {
    LineColor red
    .hot { LineColor: blue; LineThickness 2 }
  }
}
node.cold
{
  BackgroundColor #eee
";
        // when
        let sheet = read(source).sheet();
        // then
        let line = |names: &[&str], marks: &[&str]| {
            sheet
                .overrides(&Query::new(names).with_stereotypes(marks))
                .line_color
        };
        assert_eq!(
            line(&["sequenceDiagram", "actor"], &[]),
            Some(Color::from_rgb(0xff0000))
        );
        assert_eq!(
            line(&["sequenceDiagram", "participant"], &["hot"]),
            Some(Color::from_rgb(0x0000ff))
        );
        assert_eq!(line(&["classDiagram", "actor"], &[]), None);
        let node = sheet.overrides(&Query::new(&["node"]).with_stereotypes(&["cold"]));
        assert_eq!(node.background, Some(Color::from_rgb(0xeeeeee).into()));
    }

    #[test]
    fn should_replace_variables_and_drop_comments() {
        // given
        let source = "root {
  --main: #123456;
  ' a comment
  /* FontSize 80 */ FontColor var(--main) // tail
  /' several
  lines '/ LineStyle 5;5
}";
        // when
        let parsed = read(source);
        // then
        assert_eq!(parsed.problems, []);
        let style = parsed.sheet().overrides(&Query::default());
        assert_eq!(style.font_color, Some(Color::from_rgb(0x123456)));
        assert_eq!(style.font_size, None);
        assert_eq!(style.line_style.as_deref(), Some(&[5., 5.][..]));
    }

    #[test]
    fn should_report_mistakes_with_their_line_and_keep_the_rest() {
        // given
        let source = "root {
  Wobble 3
  FontSize huge
  LineThickness 2
}
stray value";
        // when
        let parsed = read(source);
        // then
        let lines: Vec<_> = parsed.problems.iter().map(|problem| problem.line).collect();
        assert_eq!(lines, [1, 2, 5]);
        assert!(parsed.problems[0].message.contains("Wobble"));
        assert_eq!(parsed.rules.len(), 1);
    }

    #[test]
    fn should_choose_media_rules_by_colour_scheme() {
        // given
        let source = "root { LineThickness 1 }
@media (prefers-color-scheme: dark) {
  root { LineThickness 4 }
}";
        let lines: Vec<_> = source.lines().enumerate().collect();
        // when
        let widths = [ColorScheme::Light, ColorScheme::Dark].map(|scheme| {
            parse(&lines, scheme)
                .sheet()
                .overrides(&Query::default())
                .line_thickness
        });
        // then
        assert_eq!(widths, [Some(1.), Some(4.)]);
    }
}
