//! Measured text: rich labels as lines of runs, with their pictures, tables and rules in place.
//! Layout follows PlantUML MIT klimt/creole. Copyright 2009-2024 Arnaud Roques.
use super::{
    budget::{Budget, bound},
    creole::{
        self, Atom, Block, Cell, CellKind, Lead, Line, Links, Piece, Row, Rule, Run, RunStyle,
        Script,
    },
    parser::creole::{Document, Syntax, parse},
    style::{Alignment, Color, Font, Preamble, Query},
};
use crate::{
    MeasurementReport, RenderError,
    scene::{Shape, TextMetrics},
};
use diagram_scene::internal::Measurer;
use std::{
    collections::{BTreeSet, HashMap},
    sync::Arc,
};

pub(super) mod embedded;
mod pictures;
mod tree;

#[derive(Clone, Debug)]
pub(super) struct MeasuredRun {
    pub run: Run,
    pub metrics: TextMetrics,
    /// Drawn instead of the text, relative to the left end of the run's top.
    pub art: Option<Arc<[Shape]>>,
    /// How far the run reaches below the bottom of its line.
    altitude: f64,
    /// How far its baseline is below that of the line.
    pub shift: f64,
}
impl MeasuredRun {
    fn text(run: Run, metrics: TextMetrics) -> Self {
        let altitude = match run.style.script {
            Script::Normal => 0.,
            Script::Raised => -6.,
            Script::Lowered => 3.,
        };
        Self {
            run,
            metrics,
            art: None,
            altitude,
            shift: 0.,
        }
    }

    /// Letters take at least ten pixels of height.
    fn height(&self) -> f64 {
        let height = self.metrics.ascent + self.metrics.descent;
        match self.art {
            Some(_) => height,
            None => height.max(10.),
        }
    }

    /// From the bottom of the line down to the baseline.
    fn fall(&self) -> f64 {
        self.altitude - self.height() + self.metrics.ascent
    }
}
#[derive(Clone, Debug)]
pub(super) struct MeasuredLine {
    pub runs: Vec<MeasuredRun>,
    pub height: f64,
    pub baseline: f64,
    /// Where the line starts within its label.
    pub x: f64,
    pub width: f64,
    pub rule: Option<RuleLine>,
}
/// A horizontal rule behind a line, whose text is the title in the middle of the rule.
#[derive(Clone, Copy, Debug)]
pub(super) struct RuleLine {
    pub kind: Rule,
    pub color: Color,
    pub x: f64,
    pub width: f64,
}
#[derive(Clone, Debug)]
pub(super) struct Label {
    pub lines: Arc<[MeasuredLine]>,
    pub width: f64,
    pub height: f64,
}
impl Label {
    /// Horizontal rules reach `left` and `right` beyond the text, to the edges of a box around it.
    pub fn stretched(&self, left: f64, right: f64) -> Self {
        let width = self.width + left + right;
        let lines = self.lines.iter().map(|line| {
            let rule = line.rule.map(|rule| RuleLine {
                x: -left,
                width,
                ..rule
            });
            let x = match rule {
                Some(_) => (width - line.width) / 2. - left,
                None => line.x,
            };
            MeasuredLine {
                rule,
                x,
                ..line.clone()
            }
        });
        Self {
            lines: lines.collect(),
            ..self.clone()
        }
    }

    /// The work of drawing it once more; what stands in it is copied shape by shape.
    pub fn weight(&self) -> usize {
        const WORK_FOR_A_SHAPE: usize = 8;
        let runs = self.lines.iter().flat_map(|line| &line.runs);
        let runs = runs.map(|run| {
            let shapes = run.art.as_ref().map_or(0, |art| art.len());
            1 + shapes * WORK_FOR_A_SHAPE
        });
        1 + runs.sum::<usize>()
    }

    /// The whole label moved within a box that is `spare` wider.
    fn shifted_to(&self, spare: f64, side: Option<Alignment>) -> Self {
        let offset = match side {
            Some(Alignment::Right) => spare,
            Some(Alignment::Center) => spare / 2.,
            _ => return self.clone(),
        };
        let lines = self.lines.iter().map(|line| MeasuredLine {
            x: line.x + offset,
            ..line.clone()
        });
        Self {
            lines: lines.collect(),
            ..self.clone()
        }
    }

    /// The first link in the text.
    pub fn link(&self) -> Option<String> {
        let mut runs = self.lines.iter().flat_map(|line| &line.runs);
        runs.find_map(|run| run.run.style.link.as_deref().map(str::to_owned))
    }
}

/// How a label is set.
#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub(super) struct Look {
    pub base: RunStyle,
    /// Lines longer than this are broken between words.
    pub wrap: Option<u32>,
    pub side: Alignment,
    /// Added to the height of each line.
    pub leading: u8,
    /// The colour of horizontal rules, that of the text without one.
    rule: Option<Color>,
    syntax: Option<Syntax>,
}
impl Look {
    /// Lines as high as the font, as PlantUML sets them.
    pub fn tight(font: Font) -> Self {
        Self {
            base: RunStyle::plain(font),
            wrap: None,
            side: Alignment::Left,
            leading: 0,
            rule: None,
            syntax: Some(Syntax::Full),
        }
    }
    /// Rules like the lines around the text.
    pub fn ruled(self, color: impl Into<Color>) -> Self {
        Self {
            rule: Some(color.into()),
            ..self
        }
    }
    pub fn on(self, side: Alignment) -> Self {
        Self { side, ..self }
    }
    /// `*` and `#` at the start of a line are text.
    pub fn without_lists(self) -> Self {
        Self {
            syntax: Some(Syntax::Inline),
            ..self
        }
    }
    pub fn wrapped(self, width: Option<f64>) -> Self {
        let wrap = width.filter(|width| *width >= 1.).map(|width| width as u32);
        Self { wrap, ..self }
    }
}

pub(super) struct Context<'a> {
    measurer: Measurer,
    pub budget: &'a mut Budget,
    font: Font,
    links: Links,
    cache: HashMap<(String, Look), Label>,
    calls: usize,
    origins: &'a super::origin::Document,
    remarks: BTreeSet<String>,
}

const MOST_REQUESTS: usize = 65_536;
const LONGEST_LABEL: usize = 64 * 1024;
const SANS: &str = "Arial, Liberation Sans, DejaVu Sans, Noto Sans, sans-serif";
/// Installed families come first: hosts resolve a bare generic name differently when they measure and paint.
const SERIF: &str = "Times New Roman, Liberation Serif, DejaVu Serif, Noto Serif, serif";

impl<'a> Context<'a> {
    pub fn new(budget: &'a mut Budget) -> Self {
        Self {
            measurer: Measurer::new(budget.text_measurement.clone()),
            budget,
            font: Preamble::default().font_in("root"),
            links: RunStyle::plain(Font::default()).links,
            cache: HashMap::new(),
            calls: 0,
            origins: &super::origin::EMPTY,
            remarks: BTreeSet::new(),
        }
    }
    pub fn with_font(mut self, font: Font) -> Self {
        self.font = font;
        self
    }
    pub fn with_origins(mut self, origins: &'a super::origin::Document) -> Self {
        self.origins = origins;
        let root = self.style(&Query::new(&[]));
        self.links = Links {
            color: root.hyperlink_color.into(),
            underline: root.hyperlink_thickness > 0.,
        };
        self
    }
    pub fn measurement_report(&self) -> MeasurementReport {
        self.measurer.report()
    }
    /// What the labels so far show differently from PlantUML.
    pub fn remarks(&self) -> impl Iterator<Item = &str> {
        self.remarks.iter().map(String::as_str)
    }
    pub fn remark(&mut self, remark: String) {
        self.remarks.insert(remark);
    }
    /// A skinparam that is not a style, by its name in lower case.
    pub fn parameter(&self, name: &str) -> Option<&str> {
        let parameters = &self.origins.preamble.parameters;
        parameters.get(name).map(|value| value.trim())
    }
    /// The last value of a `!pragma`, by its name in lower case.
    pub fn pragma(&self, name: &str) -> Option<&str> {
        let pragmas = self.origins.preamble.pragmas.iter().rev();
        let mut pragmas = pragmas.filter(|(key, _)| key.eq_ignore_ascii_case(name));
        pragmas.next().map(|(_, value)| value.trim())
    }
    /// Whether a `hide` command names `target`, and no later `show` takes it back.
    pub fn hides(&self, target: &str) -> bool {
        let commands = self.origins.preamble.visibility.iter().rev();
        let mut commands = commands.filter(|command| command.target.eq_ignore_ascii_case(target));
        commands.next().is_some_and(|last| last.command == "hide")
    }
    pub fn label(&mut self, text: &str) -> Result<Label, RenderError> {
        let look = self.loose(SANS);
        self.text(text, &look)
    }
    pub fn flow_label(&mut self, text: &str) -> Result<Label, RenderError> {
        let look = self.loose(SERIF);
        self.text(
            text,
            &Look {
                syntax: Some(Syntax::Raw),
                ..look
            },
        )
    }
    pub fn document_label(&mut self, text: &str) -> Result<Label, RenderError> {
        let mut look = self.loose(SERIF);
        look.base.font.color = Color(0);
        self.text(text, &look)
    }
    pub fn tree_label(&mut self, text: &str) -> Result<Label, RenderError> {
        self.label(text)
    }
    /// How elements with these style names look, for example `["classDiagram", "class"]`.
    pub fn style(&self, query: &Query) -> super::style::Style {
        self.origins.preamble.sheet.style(query)
    }

    fn loose(&self, family: &str) -> Look {
        let is_chosen = self.font.family.as_ref() != "SansSerif";
        let family = if is_chosen {
            self.font.family.clone()
        } else {
            family.into()
        };
        let mut look = Look::tight(Font {
            family,
            ..self.font.clone()
        });
        look.leading = 4;
        look
    }

    pub fn text(&mut self, text: &str, look: &Look) -> Result<Label, RenderError> {
        bound("label bytes", text.len(), LONGEST_LABEL)?;
        self.budget.charge(text.len() + 1)?;
        self.budget.text(text.len())?;
        let mut look = look.clone();
        look.base.font = with_family(look.base.font, SANS);
        look.base.links = self.links;
        let key = (text.to_owned(), look);
        if let Some(label) = self.cache.get(&key) {
            return Ok(label.clone());
        }
        let look = &key.1;
        let label = match look.syntax {
            None => self.literal(text, look)?,
            Some(syntax) if syntax != Syntax::Inline && embedded::has_diagram(text) => {
                self.with_diagrams(text, syntax, look)?
            }
            Some(syntax) => {
                let document = parse(text, syntax, self.budget)
                    .map_err(|error| self.origins.label_error(text, error))?;
                self.document(document, look)?
            }
        };
        self.cache.insert(key, label.clone());
        Ok(label)
    }

    fn literal(&mut self, text: &str, look: &Look) -> Result<Label, RenderError> {
        let mut lines = Vec::new();
        for line in text.split('\n') {
            self.budget.item()?;
            let run = Run {
                text: line.to_owned(),
                style: look.base.clone(),
            };
            let pieces = match line {
                "" => Vec::new(),
                _ => vec![Piece::Text(run)],
            };
            lines.extend(self.set_line(pieces, look)?);
        }
        Ok(stack(lines, look.side))
    }

    fn document(&mut self, document: Document, look: &Look) -> Result<Label, RenderError> {
        self.remarks.extend(document.remarks);
        let lines = self.place(document.blocks, look)?;
        Ok(stack(lines, document.side.unwrap_or(look.side)))
    }

    fn place(&mut self, blocks: Vec<Block>, look: &Look) -> Result<Vec<Placed>, RenderError> {
        let mut lines = Vec::new();
        let mut index = 0;
        while let Some(block) = blocks.get(index) {
            self.budget.item()?;
            let items: Vec<_> = blocks[index..].iter().map_while(find_item).collect();
            index += items.len().max(1);
            match block {
                _ if !items.is_empty() => lines.extend(self.set_tree(&items, look)?),
                Block::Line(line) => lines.extend(self.line(line, look)?),
                Block::Table(rows) => lines.push(self.table(rows, look)?),
            }
        }
        Ok(lines)
    }

    fn line(&mut self, line: &Line, look: &Look) -> Result<Vec<Placed>, RenderError> {
        let mut style = look.base.clone();
        match line.kind.lead {
            Lead::Heading(level) => style.font = creole::heading(style.font, level),
            Lead::Code => style.font.family = creole::MONOSPACED.into(),
            _ => {}
        }
        let mut pieces = lead_pieces(line.kind.lead, &style);
        pieces.extend(creole::pieces(line, &style));
        let mut lines = self.set_line(pieces, look)?;
        if let Lead::Rule(kind) = line.kind.lead {
            let line = &mut lines[0].line;
            if line.width == 0. {
                line.height = 10.;
                line.baseline = 8.;
            }
            line.rule = Some(RuleLine {
                kind,
                color: look.rule.unwrap_or(style.font.color),
                x: 0.,
                width: 0.,
            });
        }
        for placed in &mut lines {
            placed.side = line.kind.side;
        }
        Ok(lines)
    }

    /// One line, or several when it has to be wrapped.
    fn set_line(&mut self, pieces: Vec<Piece>, look: &Look) -> Result<Vec<Placed>, RenderError> {
        let mut runs = Vec::new();
        for piece in pieces {
            match piece {
                Piece::Text(run) if run.text.contains('\t') => runs.extend(self.tabbed(&run)?),
                piece => runs.push(self.piece(piece)?),
            }
        }
        let width: f64 = runs.iter().map(|run| run.metrics.advance).sum();
        let lines = match look.wrap {
            Some(limit) if width > f64::from(limit) => self.wrap(runs, f64::from(limit))?,
            _ => vec![runs],
        };
        lines
            .into_iter()
            .map(|runs| self.finish_line(runs, look))
            .collect()
    }

    fn finish_line(
        &mut self,
        mut runs: Vec<MeasuredRun>,
        look: &Look,
    ) -> Result<Placed, RenderError> {
        if runs.is_empty() {
            self.budget.item()?;
            runs.push(self.blank(look)?);
        }
        Ok(Placed {
            line: stack_line(runs, look),
            side: None,
        })
    }

    fn blank(&mut self, look: &Look) -> Result<MeasuredRun, RenderError> {
        let run = Run {
            text: String::new(),
            style: look.base.clone(),
        };
        let metrics = match look.leading {
            0 => TextMetrics {
                advance: 0.,
                ..self.gauge(" ", &look.base)?
            },
            _ => TextMetrics::default(),
        };
        Ok(MeasuredRun::text(run, metrics))
    }

    fn piece(&mut self, piece: Piece) -> Result<MeasuredRun, RenderError> {
        match piece {
            Piece::Text(run) => {
                let metrics = self.gauge(&run.text, &run.style)?;
                Ok(MeasuredRun::text(run, metrics))
            }
            Piece::Atom(atom, style) => self.atom(&atom, style),
        }
    }

    /// The parts between tabs, which reach the next multiple of the size of a tab.
    fn tabbed(&mut self, run: &Run) -> Result<Vec<MeasuredRun>, RenderError> {
        let count = self.parameter("tabsize").and_then(|size| size.parse().ok());
        let count = count.filter(|count| (1..7).contains(count)).unwrap_or(8);
        let blank = self.gauge(&" ".repeat(count), &run.style)?;
        let part = |text: &str| Run {
            text: text.to_owned(),
            style: run.style.clone(),
        };
        let mut runs = Vec::new();
        let mut x = 0.;
        for text in run.text.split_inclusive('\t') {
            let words = text.trim_end_matches('\t');
            if !words.is_empty() {
                let measured = self.piece(Piece::Text(part(words)))?;
                x += measured.metrics.advance;
                runs.push(measured);
            }
            if words.len() < text.len() && blank.advance > 0. {
                let advance = blank.advance - x % blank.advance;
                x += advance;
                let gap = MeasuredRun::text(part(""), TextMetrics { advance, ..blank });
                runs.push(MeasuredRun {
                    art: Some(Arc::from([])),
                    ..gap
                });
            }
        }
        Ok(runs)
    }

    fn gauge(&mut self, text: &str, style: &RunStyle) -> Result<TextMetrics, RenderError> {
        bound("measurement requests", self.calls + 1, MOST_REQUESTS)?;
        self.budget.checkpoint()?;
        let metrics = self.measurer.measure(&style.font.resolve(), text);
        self.calls += 1;
        self.budget.checkpoint()?;
        Ok(metrics)
    }

    fn wrap(
        &mut self,
        runs: Vec<MeasuredRun>,
        limit: f64,
    ) -> Result<Vec<Vec<MeasuredRun>>, RenderError> {
        let mut lines: Vec<Vec<MeasuredRun>> = vec![Vec::new()];
        let mut width = 0.;
        for run in runs {
            for word in self.words(run)? {
                let is_space = word.art.is_none() && word.run.text.trim().is_empty();
                if width > 0. && width + word.metrics.advance > limit && !is_space {
                    lines.push(Vec::new());
                    width = 0.;
                }
                if is_space && width == 0. && lines.len() > 1 {
                    continue;
                }
                width += word.metrics.advance;
                lines.last_mut().unwrap().push(word);
            }
        }
        lines
            .into_iter()
            .map(|words| self.join_words(words))
            .collect()
    }

    fn words(&mut self, run: MeasuredRun) -> Result<Vec<MeasuredRun>, RenderError> {
        if run.art.is_some() {
            return Ok(vec![run]);
        }
        split_words(&run.run.text)
            .into_iter()
            .map(|word| {
                self.piece(Piece::Text(Run {
                    text: word.to_owned(),
                    style: run.run.style.clone(),
                }))
            })
            .collect()
    }

    fn join_words(&mut self, words: Vec<MeasuredRun>) -> Result<Vec<MeasuredRun>, RenderError> {
        let mut runs: Vec<MeasuredRun> = Vec::new();
        for word in words {
            match runs.last_mut() {
                Some(last)
                    if last.art.is_none()
                        && word.art.is_none()
                        && last.run.style == word.run.style =>
                {
                    last.run.text.push_str(&word.run.text);
                }
                _ => runs.push(word),
            }
        }
        if let Some(last) = runs.last_mut().filter(|run| run.art.is_none()) {
            last.run.text.truncate(last.run.text.trim_end().len());
        }
        for run in runs.iter_mut().filter(|run| run.art.is_none()) {
            run.metrics = self.gauge(&run.run.text, &run.run.style)?;
        }
        Ok(runs)
    }
}

/// A finished line and the side its author chose for it.
struct Placed {
    line: MeasuredLine,
    side: Option<Alignment>,
}

fn with_family(font: Font, family: &str) -> Font {
    if font.family.is_empty() {
        return Font {
            family: family.into(),
            ..font
        };
    }
    font
}

/// The level of an item in a tree and its text.
fn find_item(block: &Block) -> Option<(usize, &Line)> {
    match block {
        Block::Line(line) => match line.kind.lead {
            Lead::Tree(level) => Some((level, line)),
            _ => None,
        },
        Block::Table(_) => None,
    }
}

fn lead_pieces(lead: Lead, style: &RunStyle) -> Vec<Piece> {
    match lead {
        Lead::Bullet(level) => vec![Piece::Atom(Atom::Bullet(level), style.clone())],
        Lead::Number { level, number } => {
            let room = |text: &str| Piece::Atom(Atom::Room(text.to_owned()), style.clone());
            let text = Piece::Text(Run {
                text: format!("{number}."),
                style: style.clone(),
            });
            vec![room(&"9. ".repeat(level)), text, room(".")]
        }
        _ => Vec::new(),
    }
}

/// Words with the spaces between them as pieces of their own.
fn split_words(text: &str) -> Vec<&str> {
    let mut words = Vec::new();
    let mut start = 0;
    let mut last: Option<char> = None;
    for (place, ch) in text.char_indices() {
        let breaks = last.is_some_and(|last| {
            last.is_whitespace() != ch.is_whitespace() || is_ideograph(last) || is_ideograph(ch)
        });
        if breaks {
            words.push(&text[start..place]);
            start = place;
        }
        last = Some(ch);
    }
    words.push(&text[start..]);
    words
}

fn is_ideograph(ch: char) -> bool {
    matches!(ch, '\u{2e80}'..='\u{9fff}' | '\u{f900}'..='\u{faff}' | '\u{ff00}'..='\u{ff60}')
}

fn stack(lines: Vec<Placed>, side: Alignment) -> Label {
    let width = lines
        .iter()
        .map(|placed| placed.line.width)
        .fold(0., f64::max);
    let height = lines.iter().map(|placed| placed.line.height).sum();
    let lines = lines.into_iter().map(|placed| {
        let spare = width - placed.line.width;
        let x = match placed.side.unwrap_or(side) {
            Alignment::Left => 0.,
            Alignment::Center => spare / 2.,
            Alignment::Right => spare,
        };
        MeasuredLine { x, ..placed.line }
    });
    Label {
        lines: lines.collect(),
        width,
        height,
    }
    .stretched(0., 0.)
}

/// Lines of plain diagrams keep all letters on one baseline and some space between each other.
fn stack_line(runs: Vec<MeasuredRun>, look: &Look) -> MeasuredLine {
    if look.leading == 0 {
        return stand_line(runs);
    }
    let tallest = |part: fn(&TextMetrics) -> f64| {
        runs.iter().map(|run| part(&run.metrics)).fold(0., f64::max)
    };
    let ascent = tallest(|metrics| metrics.ascent);
    let ink = ascent + tallest(|metrics| metrics.descent);
    let height = ink.max(f64::from(look.base.font.size)) + f64::from(look.leading);
    let runs = runs.into_iter().map(|run| {
        let size = f64::from(run.run.style.font.size);
        let shift = match run.run.style.script {
            Script::Normal => 0.,
            Script::Raised => -size * 0.45,
            Script::Lowered => size * 0.25,
        };
        MeasuredRun { shift, ..run }
    });
    set_runs(runs.collect(), (height, (height - ink) / 2. + ascent))
}

/// All runs stand on the bottom of the line, whatever their fonts.
/// Follows PlantUML MIT klimt.creole.Sea. Copyright 2009-2024 Arnaud Roques.
fn stand_line(runs: Vec<MeasuredRun>) -> MeasuredLine {
    let highest = |rise: f64, run: &MeasuredRun| rise.max(run.height() - run.altitude);
    let rise = runs.iter().fold(f64::MIN, highest);
    let lowest = runs.iter().map(|run| run.altitude).fold(f64::MIN, f64::max);
    let letters = runs.iter().find(|run| run.art.is_none());
    let fall = letters.or(runs.first()).map_or(0., MeasuredRun::fall);
    let runs = runs.into_iter().map(|run| MeasuredRun {
        shift: run.fall() - fall,
        ..run
    });
    set_runs(runs.collect(), (rise + lowest, rise + fall))
}

fn set_runs(runs: Vec<MeasuredRun>, (height, baseline): (f64, f64)) -> MeasuredLine {
    MeasuredLine {
        width: runs.iter().map(|run| run.metrics.advance).sum(),
        runs,
        height,
        baseline,
        x: 0.,
        rule: None,
    }
}

pub(super) fn validate_label(text: &str, _line: usize) -> Result<(), RenderError> {
    bound("label bytes", text.len(), 16 * 1024)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        RenderOptions, TextMeasurement, TextMeasurer,
        scene::{self, TextMetrics},
    };
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct Count(Arc<AtomicUsize>);
    impl TextMeasurer for Count {
        fn measure(&self, _: &scene::Font, _: &str) -> Option<TextMetrics> {
            self.0.fetch_add(1, Ordering::Relaxed);
            None
        }
    }

    fn set(text: &str, look: &Look) -> Label {
        let mut budget = Budget::new(&RenderOptions::default());
        Context::new(&mut budget).text(text, look).unwrap()
    }

    fn texts(label: &Label) -> Vec<String> {
        let lines = label.lines.iter();
        lines
            .map(|line| line.runs.iter().map(|run| run.run.text.as_str()).collect())
            .collect()
    }

    #[test]
    fn should_bound_measurement_requests_before_the_host_call() {
        // given
        let calls = Arc::new(AtomicUsize::new(0));
        let options = RenderOptions {
            text_measurement: TextMeasurement::Host(Arc::new(Count(calls.clone()))),
            ..RenderOptions::default()
        };
        let mut budget = Budget::new(&options);
        let mut context = Context::new(&mut budget);
        context.calls = MOST_REQUESTS - 1;
        context.label("last body").unwrap();
        // when
        let result = context.label("a title");
        // then
        let error = result.unwrap_err().to_string();
        assert!(
            error.contains("measurement requests value 65537"),
            "{error}"
        );
        assert_eq!(calls.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn should_reject_oversized_label_before_scanning_or_retaining_it() {
        // given
        let mut budget = Budget::new(&RenderOptions::default());
        let mut context = Context::new(&mut budget);
        let text = "*".repeat(LONGEST_LABEL + 1);
        // when
        let error = context.label(&text).unwrap_err();
        // then
        assert!(error.to_string().contains("label bytes"));
        assert_eq!(context.budget.work, 0);
        assert_eq!(context.calls, 0);
        assert!(context.cache.is_empty());
    }

    #[test]
    fn should_measure_equal_neighbours_once_and_remember_labels() {
        // given
        let mut budget = Budget::new(&RenderOptions::default());
        let mut context = Context::new(&mut budget);
        // when
        let first = context.label("**same**<b>same</b>").unwrap();
        context.label("**same**<b>same</b>").unwrap();
        // then
        assert_eq!(texts(&first), ["samesame"]);
        assert_eq!(first.lines[0].runs.len(), 1);
        assert_eq!(context.calls, 1);
    }

    #[test]
    fn should_reach_the_next_tab_stop() {
        // given
        let look = Look::tight(Font::default());
        let blank = set("[        ]", &look).width - set("[]", &look).width;
        // when
        let label = set("a\\tb\\t\\tc", &look);
        // then
        let runs = &label.lines[0].runs;
        let reached: Vec<_> = (0..runs.len())
            .map(|end| {
                runs[..end]
                    .iter()
                    .map(|run| run.metrics.advance)
                    .sum::<f64>()
            })
            .collect();
        assert!(
            (reached[2] - blank).abs() < 0.01 && (reached[5] - 3. * blank).abs() < 0.01,
            "{reached:?} {blank}"
        );
        assert_eq!(texts(&label), ["abc"]);
    }

    #[test]
    fn should_wrap_between_words_and_keep_long_ones_whole() {
        // given
        let look = Look::tight(Font::default()).wrapped(Some(60.));
        // when
        let label = set("some words **and** unbreakablyLongOnes end", &look);
        // then
        assert_eq!(
            texts(&label),
            ["some", "words", "and", "unbreakablyLongOnes", "end"]
        );
        assert!(label.width > 60.);
    }

    #[test]
    fn should_align_lines_within_the_label() {
        // given
        let look = Look::tight(Font::default()).on(Alignment::Center);
        // when
        let centred = set("wide line here\nx", &look);
        let right = set("wide line here\\rx", &look);
        // then
        let spare = centred.width - centred.lines[1].width;
        assert_eq!(centred.lines[1].x, spare / 2.);
        assert_eq!(right.lines[1].x, spare);
    }

    #[test]
    fn should_stretch_rules_over_the_box_and_centre_their_titles() {
        // given
        let label = set("some text\n--t--\n----", &Look::tight(Font::default()));
        // when
        let stretched = label.stretched(10., 30.);
        // then
        let rule = stretched.lines[2].rule.unwrap();
        assert_eq!((rule.x, rule.width), (-10., label.width + 40.));
        let title = &stretched.lines[1];
        assert_eq!(title.x + title.width / 2., -10. + (label.width + 40.) / 2.);
    }

    #[test]
    fn should_size_tables_by_their_widest_cells() {
        // given
        let look = Look::tight(Font::default());
        // when
        let label = set("|= a |= b |\n| much wider | c |\nend", &look);
        // then
        assert_eq!(label.lines.len(), 2);
        let table = &label.lines[0].runs[0];
        let art = table.art.as_ref().unwrap();
        let texts = art.iter().filter(|shape| matches!(shape, Shape::Text(_)));
        assert_eq!(texts.count(), 4);
        for shape in art.iter() {
            let bounds = shape.bounds().unwrap();
            assert!(bounds.right() <= table.metrics.advance, "{shape:?}");
            assert!(bounds.bottom() <= table.metrics.ascent + 0.01, "{shape:?}");
        }
    }

    #[test]
    fn should_not_take_unicode_fonts_for_code_fonts() {
        // given
        let fonts = ["Arial Unicode MS", "Fira Code", "Georgia"].map(str::to_owned);
        // when
        let kinds = fonts.map(|font| crate::style::find_generic(&[font]));
        // then
        assert_eq!(
            kinds,
            [Some("sans-serif"), Some("monospace"), Some("serif")]
        );
    }
}
