//! Takes styles, titles and settings out of a preprocessed diagram, wherever they stand.
//! Which commands exist follows PlantUML MIT CommonCommands and StyleExtractor.
//! Copyright 2009-2024 Arnaud Roques.
mod raw;

use super::{
    budget::Budget,
    origin::{Line, Place, describe},
    source::Wrapper,
    style::{
        Alignment, Placement, Preamble, Region, Role, Scale, Sprite, Visibility,
        color::ColorScheme,
        parse::{self, Problem},
        sheet::{Base, Rule, Sheet},
        skinparam,
    },
};
use crate::RenderError;
use raw::{RawBlock, find_raw_block};
use std::sync::Arc;

/// How far the end of a block is searched, which keeps many unclosed blocks cheap.
const LONGEST_BLOCK: usize = 2000;

pub(super) struct Extracted {
    pub body: Vec<Line>,
    pub preamble: Preamble,
}

/// What a diagram family leaves to this module.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Reach {
    /// All commands, up to the end.
    Everywhere,
    /// `<style>` anywhere, a few commands above the data.
    AboveData,
    /// The text belongs to the family alone.
    Nowhere,
}

fn reach(wrapper: Wrapper) -> Reach {
    match wrapper {
        Wrapper::Json | Wrapper::Yaml | Wrapper::Hcl => Reach::AboveData,
        Wrapper::Git
        | Wrapper::Creole
        | Wrapper::Ditaa
        | Wrapper::Dot
        | Wrapper::Math
        | Wrapper::Latex => Reach::Nowhere,
        _ => Reach::Everywhere,
    }
}

/// What reading depends on, besides the lines.
#[derive(Clone, Copy)]
pub(super) struct Reading<'f> {
    pub wrapper: Wrapper,
    /// Names of the files the lines come from.
    pub files: &'f [String],
    pub scheme: ColorScheme,
    pub includes: Includes,
    pub budget: &'f Budget,
}

/// Whether every included file was found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Includes {
    Complete,
    /// Lines may call macros that were never defined.
    Partial,
}

pub(super) fn extract(lines: Vec<Line>, reading: Reading<'_>) -> Result<Extracted, RenderError> {
    let budget = reading.budget;
    let wrapper = reading.wrapper;
    let reach = reach(wrapper);
    let mut extractor = Extractor {
        lines: &lines,
        next: 0,
        wrapper,
        reading,
        depth: 0,
        rules: Vec::new(),
        base: Base::Plain,
        body: Vec::new(),
        preamble: Preamble::default(),
    };
    while extractor.next < lines.len() {
        budget.checkpoint()?;
        let is_data = reach == Reach::AboveData && extractor.has_content();
        match reach {
            Reach::Nowhere => extractor.keep(1),
            _ if is_data => extractor.read_data(),
            _ => extractor.read_command(),
        }
    }
    let Extractor {
        rules,
        base,
        body,
        preamble,
        ..
    } = extractor;
    Ok(Extracted {
        body,
        preamble: preamble.with_sheet(Arc::new(Sheet::new(rules).on(base))),
    })
}

struct Extractor<'l> {
    lines: &'l [Line],
    next: usize,
    wrapper: Wrapper,
    reading: Reading<'l>,
    /// Open braces of a Salt table or a network, whose cells and names may look like commands.
    depth: usize,
    rules: Vec<Rule>,
    base: Base,
    body: Vec<Line>,
    preamble: Preamble,
}

impl<'l> Extractor<'l> {
    fn text(&self, index: usize) -> &'l str {
        self.lines[index].text.trim()
    }

    fn next_text(&self) -> &'l str {
        self.lines
            .get(self.next + 1)
            .map_or("", |line| line.text.trim())
    }

    fn has_content(&self) -> bool {
        self.body.iter().any(|line| !line.text.trim().is_empty())
    }

    fn keep(&mut self, count: usize) {
        let end = (self.next + count).min(self.lines.len());
        self.body.extend_from_slice(&self.lines[self.next..end]);
        self.next = end;
    }

    fn report(&mut self, index: usize, message: &str) {
        let place = self
            .lines
            .get(index)
            .map_or(Place::default(), |line| line.place);
        let place = describe(place, self.reading.files);
        self.preamble
            .diagnostics
            .push(format!("PlantUML at {place}: {message}"));
    }

    fn report_all(&mut self, problems: Vec<Problem>) {
        for problem in problems {
            self.report(problem.line, &problem.message);
        }
    }

    /// The first line from `from` on that `matches` accepts.
    fn find(&self, from: usize, matches: impl Fn(&str) -> bool) -> Option<usize> {
        let end = self.lines.len().min(from + LONGEST_BLOCK);
        (from..end).find(|&index| matches(self.text(index)))
    }

    fn read_data(&mut self) {
        let text = self.text(self.next);
        if is_style_start(text) {
            return self.read_style();
        }
        if let Some(path) = text.strip_prefix("#highlight ") {
            self.preamble.highlights.push(path.to_owned());
            self.next += 1;
            return;
        }
        self.keep(1);
    }

    fn read_command(&mut self) {
        let text = self.text(self.next);
        if is_style_start(text) || text.starts_with("#highlight ") {
            return self.read_data();
        }
        if matches!(self.wrapper, Wrapper::Salt | Wrapper::Nwdiag) && self.is_inside_table(text) {
            return self.keep(1);
        }
        let (word, rest) = split_word(text);
        let word = word.to_ascii_lowercase();
        if text.is_empty() || is_arrow(rest) || !self.accepts(&word, text) {
            return self.keep_text(text);
        }
        match word.as_str() {
            "skinparam" => self.read_skinparam(),
            "title" => self.read_region((Role::Title, None), rest),
            "caption" => self.read_region((Role::Caption, None), rest),
            "header" => self.read_region((Role::Header, None), rest),
            "footer" => self.read_region((Role::Footer, None), rest),
            "left" | "right" | "center" => self.read_aligned(&word, rest),
            "legend" => self.read_legend(rest),
            "mainframe" => self.read_region((Role::Mainframe, None), rest),
            "scale" => self.read_scale(rest),
            "hide" | "show" | "remove" | "restore" => self.read_visibility(&word, rest),
            "sprite" => self.read_sprite(rest),
            "skin" if rest.trim().eq_ignore_ascii_case("rose") => {
                self.base = Base::Rose;
                self.next += 1;
            }
            "skin" => self.drop_with("an unknown skin"),
            "page" | "rotate" | "minwidth" => self.drop_with("a page setting"),
            "allowmixing" | "allow_mixing" => self.read_pragma("allowmixing true"),
            "!assume" => self.next += 1,
            "!pragma" => self.read_pragma(rest),
            "!option" => self.read_option(rest),
            _ if self.is_lost_call(text) => self.drop_with("a call of an unknown macro"),
            _ if is_directive(text) => self.drop_with("an unknown directive"),
            _ => self.keep_text(text),
        }
    }

    fn read_option(&mut self, rest: &str) {
        let (name, value) = rest
            .trim()
            .split_once(char::is_whitespace)
            .unwrap_or((rest.trim(), ""));
        if matches!(name, "useDescriptiveNames" | "language" | "handwritten") {
            let option = (name.to_owned(), value.trim().to_owned());
            self.preamble.options.push(option);
            self.next += 1;
            return;
        }
        self.drop_with("an option");
    }

    /// Whether `word` is a command here, and not the family's own word or a name.
    fn accepts(&self, word: &str, text: &str) -> bool {
        match self.wrapper {
            Wrapper::Json | Wrapper::Yaml | Wrapper::Hcl => {
                let known = [
                    "title",
                    "skinparam",
                    "scale",
                    "hide",
                    "skin",
                    "!pragma",
                    "!assume",
                    "!option",
                ];
                let has_value = text[word.len()..].starts_with([' ', '\t']);
                let opens_block = self.wrapper == Wrapper::Hcl
                    && (text.contains('{') || self.next_text().starts_with('{'));
                known.contains(&word) && has_value && !opens_block
            }
            Wrapper::Chart => word != "legend",
            Wrapper::Ebnf | Wrapper::Regex if text.starts_with('!') => {
                matches!(word, "!pragma" | "!option" | "!assume")
            }
            Wrapper::Ebnf | Wrapper::Regex => !text.contains('='),
            Wrapper::Uml => !is_about_time_axis(text),
            _ => true,
        }
    }

    /// `$name(…)` alone on a line, or `Name(…)` when a file that may define it is missing.
    fn is_lost_call(&self, text: &str) -> bool {
        let Some(open) = text.find('(').filter(|_| text.ends_with(')')) else {
            return false;
        };
        let name = &text[..open];
        let is_name = |name: &str| {
            !name.is_empty() && name.chars().all(|ch| ch.is_alphanumeric() || ch == '_')
        };
        name.strip_prefix('$').is_some_and(is_name)
            || self.reading.includes == Includes::Partial
                && self.wrapper == Wrapper::Uml
                && is_name(name)
    }

    fn is_inside_table(&mut self, text: &str) -> bool {
        let was_inside = self.depth > 0;
        let opened = text.matches('{').count();
        let closed = text.matches('}').count();
        let is_command = !was_inside && text.contains(' ') && split_word(text).0 == "skinparam";
        if !is_command {
            self.depth = (self.depth + opened).saturating_sub(closed);
        }
        was_inside || self.depth > 0 && !is_command
    }

    /// Keeps a line of the diagram, with the lines it owns.
    fn keep_text(&mut self, text: &str) {
        let following = self.lines[self.next + 1..]
            .iter()
            .take(LONGEST_BLOCK)
            .map(|line| line.text.trim());
        match find_raw_block(text, following) {
            RawBlock::None => self.keep(1),
            RawBlock::Lines(count) => self.keep(count + 1),
        }
    }

    fn drop_with(&mut self, what: &str) {
        let text = self.text(self.next);
        self.report(self.next, &format!("left out {what}: {text:?}"));
        self.next += 1;
    }

    fn add_rules(&mut self, rules: Vec<Rule>) {
        // The `@start` line stands above the body.
        let after = self.body.len() + 1;
        self.rules
            .extend(rules.into_iter().map(|rule| Rule { after, ..rule }));
    }

    fn read_style(&mut self) {
        let first = self.next;
        let is_end = |text: &str| text.to_ascii_lowercase().contains("</style>");
        let end = self.find(first, is_end).unwrap_or(self.lines.len());
        let lines: Vec<_> = (first..=end)
            .filter_map(|index| Some((index, self.lines.get(index)?.text.as_str())))
            .map(|(index, text)| (index, strip_tags(text)))
            .collect();
        let lines: Vec<_> = lines
            .iter()
            .map(|(index, text)| (*index, text.as_str()))
            .collect();
        let parsed = parse::parse(&lines, self.reading.scheme);
        self.add_rules(parsed.rules);
        self.report_all(parsed.problems);
        self.next = (end + 1).min(self.lines.len());
    }

    fn read_skinparam(&mut self) {
        let first = self.next;
        let mut depth = 0usize;
        let mut end = first;
        // The brace of a block may stand on the next line.
        let has_value = self.text(first).split_whitespace().count() > 2;
        if self.next_text() == "{" && !self.text(first).ends_with('{') && !has_value {
            end += 1;
        }
        for index in first..self.lines.len() {
            let text = self.text(index);
            depth += usize::from(text.ends_with('{'));
            depth = depth.saturating_sub(usize::from(text.starts_with('}') || closes_inline(text)));
            if depth == 0 && index >= end {
                end = index;
                break;
            }
            end = index;
        }
        let lines: Vec<_> = (first..=end)
            .map(|index| (index, self.text(index)))
            .collect();
        let lowered = skinparam::lower(&skinparam::read(&lines), self.reading.scheme);
        self.add_rules(lowered.rules);
        self.preamble.parameters.extend(lowered.parameters);
        self.report_all(lowered.problems);
        self.next = end + 1;
    }

    fn read_aligned(&mut self, side: &str, rest: &str) {
        let align = match side {
            "left" => Some(Alignment::Left),
            "right" => Some(Alignment::Right),
            _ => Some(Alignment::Center),
        };
        let (word, rest) = split_word(rest);
        match word.to_ascii_lowercase().as_str() {
            "header" => self.read_region((Role::Header, align), rest),
            "footer" => self.read_region((Role::Footer, align), rest),
            _ => self.keep(1),
        }
    }

    fn read_region(&mut self, head: (Role, Option<Alignment>), rest: &str) {
        let (role, align) = head;
        let text = rest.strip_prefix(':').unwrap_or(rest).trim();
        let region = |text: String| Region {
            role,
            align,
            text,
            placement: Placement::Above,
        };
        if text.is_empty() {
            return self.read_lines(role.name(), region);
        }
        let is_quoted = text.len() > 1 && text.starts_with('"') && text.ends_with('"');
        let text = if is_quoted {
            &text[1..text.len() - 1]
        } else {
            text
        };
        self.set_region(region(text.to_owned()));
        self.next += 1;
    }

    fn read_legend(&mut self, rest: &str) {
        let rest = rest.strip_prefix(':').unwrap_or(rest).trim();
        let words: Vec<_> = rest
            .split_whitespace()
            .map(str::to_ascii_lowercase)
            .collect();
        let sides = ["top", "bottom", "left", "right", "center"];
        let is_head = words.iter().all(|word| sides.contains(&word.as_str()));
        let has = |side: &str| words.iter().any(|word| word == side);
        let region = |text: String| Region {
            role: Role::Legend,
            align: match () {
                () if is_head && has("left") => Some(Alignment::Left),
                () if is_head && has("right") => Some(Alignment::Right),
                () => Some(Alignment::Center),
            },
            text,
            placement: if is_head && has("top") {
                Placement::Above
            } else {
                Placement::Below
            },
        };
        if is_head {
            return self.read_lines("legend", region);
        }
        self.set_region(region(rest.to_owned()));
        self.next += 1;
    }

    /// Reads up to `end name`. Without that line the command is left out.
    fn read_lines(&mut self, name: &str, region: impl FnOnce(String) -> Region) {
        let first = self.next;
        let Some(end) = self.find(first + 1, |text| is_end_of(text, name)) else {
            if self.wrapper != Wrapper::Uml {
                return self.keep(1);
            }
            self.report(
                first,
                &format!("{name:?} has no text and no \"end {name}\""),
            );
            self.next += 1;
            return;
        };
        let lines: Vec<_> = self.lines[first + 1..end]
            .iter()
            .map(|line| line.text.as_str())
            .collect();
        let lines: Vec<_> = match name {
            "header" | "footer" => lines.iter().map(|line| line.trim()).collect(),
            "legend" => cut_common_indent(&cut_first_indent(&lines)),
            _ => cut_common_indent(&lines),
        };
        self.set_region(region(lines.join("\\n")));
        self.next = end + 1;
    }

    /// The last title, header, footer, caption or legend replaces the ones before it.
    fn set_region(&mut self, region: Region) {
        self.preamble.regions.retain(|old| old.role != region.role);
        if !region.text.trim().is_empty() {
            self.preamble.regions.push(region);
        }
    }

    fn read_scale(&mut self, rest: &str) {
        match Scale::parse(rest) {
            Some(scale) => {
                self.preamble.scale = scale;
                self.next += 1;
            }
            None => self.drop_with("a scale that cannot be read"),
        }
    }

    fn read_visibility(&mut self, word: &str, rest: &str) {
        self.preamble.visibility.push(Visibility {
            command: word.to_owned(),
            target: rest.to_owned(),
            place: describe(self.lines[self.next].place, self.reading.files),
        });
        self.next += 1;
    }

    fn read_pragma(&mut self, rest: &str) {
        let (name, value) = split_word(rest);
        let entry = (name.to_ascii_lowercase(), value.to_owned());
        self.preamble.pragmas.push(entry);
        self.next += 1;
    }

    fn read_sprite(&mut self, rest: &str) {
        let first = self.next;
        let is_svg = rest.contains("<svg");
        let end = if rest.ends_with('{') {
            self.find(first + 1, |text| text == "}").unwrap_or(first)
        } else if is_svg {
            self.find(first, |text| text.contains("</svg>"))
                .unwrap_or(first)
        } else {
            first
        };
        let (name, _) = split_word(rest);
        self.preamble.sprites.push(Sprite {
            name: name.trim_start_matches('$').to_owned(),
            header: rest.to_owned(),
            rows: self.lines[(first + 1).min(end)..end + usize::from(is_svg && end > first)]
                .iter()
                .map(|line| line.text.trim().to_owned())
                .collect(),
        });
        self.next = end + 1;
    }
}

fn split_word(text: &str) -> (&str, &str) {
    let end = text
        .find(|ch: char| ch.is_whitespace() || ch == ':')
        .unwrap_or(text.len());
    (&text[..end], text[end..].trim())
}

/// `title -> B` is a message between participants and no title.
fn is_arrow(rest: &str) -> bool {
    let first = rest.split_whitespace().next().unwrap_or("");
    if first.parse::<f64>().is_ok() {
        return false;
    }
    let rest = first.trim_start_matches(['<', '>', 'o', 'x', '*', '\\', '/', '|', '+', '^', '#']);
    first.contains(['-', '.', '=', '~'])
        && rest.starts_with(['-', '.', '=', '~'])
        && first
            .chars()
            .all(|ch| !ch.is_alphabetic() || matches!(ch, 'o' | 'x'))
}

fn is_style_start(text: &str) -> bool {
    text.get(..7)
        .is_some_and(|tag| tag.eq_ignore_ascii_case("<style>"))
}

fn strip_tags(text: &str) -> String {
    let lower = text.to_ascii_lowercase();
    let end = lower.find("</style>").unwrap_or(text.len());
    let start = lower.find("<style>").map_or(0, |start| start + 7);
    text.get(start..end).unwrap_or("").to_owned()
}

/// `skinparam x { color red }` on one line.
fn closes_inline(text: &str) -> bool {
    text.ends_with('}') && !text.starts_with('}') && !text.contains('{')
}

/// `line` without at most `count` blanks at its start.
fn cut_blanks(line: &str, count: usize) -> &str {
    &line[count_blanks(line).min(count)..]
}

fn count_blanks(line: &str) -> usize {
    line.len() - line.trim_start_matches([' ', '\t']).len()
}

/// `BlocLines.trimSmart`: every line without the indentation of the first one.
fn cut_first_indent<'l>(lines: &[&'l str]) -> Vec<&'l str> {
    let indent = lines.first().map_or(0, |line| count_blanks(line));
    lines.iter().map(|line| cut_blanks(line, indent)).collect()
}

/// `BlocLines.removeEmptyColumns`.
fn cut_common_indent<'l>(lines: &[&'l str]) -> Vec<&'l str> {
    let written = lines.iter().filter(|line| count_blanks(line) < line.len());
    let indent = written
        .map(|line| count_blanks(line))
        .min()
        .unwrap_or(usize::MAX);
    lines.iter().map(|line| cut_blanks(line, indent)).collect()
}

fn is_end_of(text: &str, name: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    lower
        .strip_prefix("end")
        .is_some_and(|rest| rest.trim() == name)
}

/// `scale 100 as 50 pixels` and `hide time-axis` of timing diagrams.
pub(super) fn is_about_time_axis(text: &str) -> bool {
    let (word, rest) = split_word(text.trim_start());
    let mut words = rest.split_whitespace();
    match word.to_ascii_lowercase().as_str() {
        "scale" => words.any(|word| word.eq_ignore_ascii_case("as")),
        "hide" => words
            .next()
            .is_some_and(|word| word.to_ascii_lowercase().starts_with("time")),
        _ => false,
    }
}

/// `!word` left over by the preprocessor.
fn is_directive(text: &str) -> bool {
    text.strip_prefix('!')
        .is_some_and(|rest| rest.starts_with(|ch: char| ch.is_ascii_alphabetic() || ch == '$'))
}

#[cfg(test)]
mod tests {
    use super::{super::style::sheet::Query, *};
    use crate::scene::Color;

    fn read(source: &str, wrapper: Wrapper) -> Extracted {
        let lines = source
            .lines()
            .enumerate()
            .map(|(index, text)| Line {
                text: text.to_owned(),
                place: Place {
                    line: index + 1,
                    ..Place::default()
                },
            })
            .collect();
        let reading = Reading {
            wrapper,
            files: &[String::new()],
            scheme: ColorScheme::Light,
            includes: Includes::Partial,
            budget: &Budget::new(&crate::RenderOptions::default()),
        };
        extract(lines, reading).unwrap()
    }

    fn body(extracted: &Extracted) -> Vec<&str> {
        extracted
            .body
            .iter()
            .map(|line| line.text.as_str())
            .collect()
    }

    #[test]
    fn should_take_styles_and_titles_from_anywhere() {
        // given
        let source = "A -> B
title Hello
skinparam participant {
  BorderColor red
}
B -> A
<style>
actor { LineColor blue }
</style>
legend top left
one
two
end legend
right footer: tail
hide footbox
scale 1.5
!pragma teoz true
title -> B";
        // when
        let extracted = read(source, Wrapper::Uml);
        // then
        assert_eq!(body(&extracted), ["A -> B", "B -> A", "title -> B"]);
        let preamble = &extracted.preamble;
        assert_eq!(preamble.diagnostics, Vec::<String>::new());
        let regions: Vec<_> = preamble
            .regions
            .iter()
            .map(|region| (region.role, region.align, region.text.as_str()))
            .collect();
        assert_eq!(
            regions,
            [
                (Role::Title, None, "Hello"),
                (Role::Legend, Some(Alignment::Left), "one\\ntwo"),
                (Role::Footer, Some(Alignment::Right), "tail"),
            ]
        );
        for (name, color) in [("participant", 0xff0000), ("actor", 0x0000ff)] {
            let style = preamble.sheet.overrides(&Query::new(&[name]));
            assert_eq!(style.line_color, Some(Color::from_rgb(color)));
        }
        assert_eq!(preamble.visibility[0].target, "footbox");
        assert_eq!(preamble.scale, Scale::Factor(1.5));
        assert_eq!(preamble.pragmas, [("teoz".to_owned(), "true".to_owned())]);
    }

    #[test]
    fn should_leave_text_that_belongs_to_the_diagram() {
        for source in [
            "note over A\ntitle of the book\nend note",
            "class A {\nhide me\ntitle : String\n}",
            ":one\nscale 3\ntwo;",
            "component C [\ntitle here\n]",
        ] {
            // given
            let expected: Vec<_> = source.lines().collect();
            // when
            let extracted = read(source, Wrapper::Uml);
            // then
            assert_eq!(body(&extracted), expected);
        }
    }

    #[test]
    fn should_leave_data_alone_below_its_first_line() {
        // given
        let source = "title Data\n<style>\nnode { FontSize 9 }\n</style>\ntitle: x\nscale 3";
        // when
        let extracted = read(source, Wrapper::Yaml);
        // then
        assert_eq!(body(&extracted), ["title: x", "scale 3"]);
        assert_eq!(extracted.preamble.regions[0].text, "Data");
    }

    #[test]
    fn should_report_what_it_leaves_out() {
        // given
        let source =
            "!wobble\nskinparam wibble 3\nLost(a, b)\nsprite s <svg>\n<path/>\n</svg>\nA -> B";
        // when
        let extracted = read(source, Wrapper::Uml);
        // then
        assert_eq!(body(&extracted), ["A -> B"]);
        let diagnostics = &extracted.preamble.diagnostics;
        assert!(diagnostics[0].contains("line 1") && diagnostics[0].contains("wobble"));
        assert!(diagnostics[1].contains("line 2") && diagnostics[1].contains("wibble"));
        assert!(diagnostics[2].contains("Lost"));
        assert_eq!(extracted.preamble.sprites[0].rows, ["<path/>", "</svg>"]);
    }
}
