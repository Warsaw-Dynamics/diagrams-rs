//! Rich text as PlantUML's Creole and HTML-like tags write it, before it is measured.
//! Behaviour follows MIT klimt/creole. Copyright 2009-2024 Arnaud Roques.
pub(super) mod pictures;

use super::style::{Alignment, Color, Font};
use std::sync::Arc;

/// Markup nested deeper than this is shown as written.
pub(super) const DEEPEST: usize = 32;
pub(super) const MONOSPACED: &str =
    "DejaVu Sans Mono, Liberation Mono, Noto Sans Mono, Consolas, monospace";

#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq)]
pub(super) enum Script {
    #[default]
    Normal,
    Raised,
    Lowered,
}

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub(super) struct RunStyle {
    pub font: Font,
    pub underline: bool,
    pub strike: bool,
    pub wave: bool,
    /// The colour of the lines above, where it differs from the text.
    pub line_color: Option<Color>,
    pub highlight: Option<Color>,
    pub script: Script,
    pub link: Option<Arc<str>>,
    pub links: Links,
}

/// How text with a link differs from the text around it.
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub(super) struct Links {
    pub color: Color,
    pub underline: bool,
}

#[derive(Clone, Debug)]
pub(super) struct Run {
    pub text: String,
    pub style: RunStyle,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Change {
    Bold,
    Italic,
    Mono,
    Plain,
    Underline(Option<Color>),
    Strike(Option<Color>),
    Wave(Option<Color>),
    Highlight(Color),
    Font(FontChange),
    Script(Script),
    Link(Arc<str>),
    /// A tag that is understood but has no effect.
    Nothing,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct FontChange {
    pub family: Option<Arc<str>>,
    pub size: Option<u16>,
    pub color: Option<Color>,
}

/// Something drawn inside a line that is not text.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Atom {
    Icon(Icon),
    Sprite(Icon),
    /// Its name is the letter itself.
    Emoji(Icon),
    Image(Reference),
    /// The name of a picture that cannot be drawn.
    Placeholder(String),
    Space(u16),
    /// Empty space as wide as a text.
    Room(String),
    /// The dot of a list item, by the level of the list.
    Bullet(usize),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Icon {
    pub name: String,
    pub scale: f64,
    pub color: Option<Color>,
}

/// A picture by its address, which may hold the picture itself.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Reference {
    pub address: String,
    pub scale: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Rule {
    Single,
    Double,
    Dotted,
}

/// What a line starts with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Lead {
    Plain,
    Bullet(usize),
    Number { level: usize, number: usize },
    Heading(usize),
    Rule(Rule),
    Tree(usize),
    Code,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LineKind {
    pub lead: Lead,
    pub side: Option<Alignment>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Tint {
    pub background: Option<Color>,
    pub line: Option<Color>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CellKind {
    Header(Tint),
    Body(Tint),
}

#[derive(Clone, Debug)]
pub(crate) enum Inline {
    Text(String),
    Atom(Atom),
    Span(Change, Vec<Inline>),
}

#[derive(Clone, Debug)]
pub(crate) struct Line {
    pub kind: LineKind,
    pub items: Vec<Inline>,
}

#[derive(Clone, Debug)]
pub(crate) struct Cell {
    pub kind: CellKind,
    pub lines: Vec<Line>,
}

#[derive(Clone, Debug)]
pub(crate) struct Row {
    pub tint: Tint,
    pub cells: Vec<Cell>,
}

#[derive(Clone, Debug)]
pub(crate) enum Block {
    Line(Line),
    Table(Vec<Row>),
}

/// A piece of a line in a single style.
#[derive(Clone, Debug)]
pub(super) enum Piece {
    Text(Run),
    Atom(Atom, RunStyle),
}

impl RunStyle {
    pub fn plain(font: Font) -> Self {
        Self {
            font,
            underline: false,
            strike: false,
            wave: false,
            line_color: None,
            highlight: None,
            script: Script::Normal,
            link: None,
            links: Links {
                color: Color(0x2563eb),
                underline: true,
            },
        }
    }

    fn changed(&self, change: &Change) -> Self {
        let mut style = self.clone();
        match change {
            Change::Bold => style.font.weight = 700,
            Change::Italic => style.font.italic = true,
            Change::Mono => style.font.family = MONOSPACED.into(),
            Change::Plain => {
                style.font.weight = 400;
                style.font.italic = false;
            }
            Change::Underline(color) => {
                style.underline = true;
                style.line_color = *color;
            }
            Change::Strike(color) => {
                style.strike = true;
                style.line_color = *color;
            }
            Change::Wave(color) => {
                style.wave = true;
                style.line_color = *color;
            }
            Change::Highlight(color) => style.highlight = Some(*color),
            Change::Font(font) => style.font = font.applied_to(style.font),
            Change::Script(script) => {
                style.script = *script;
                style.font.size = style.font.size.saturating_sub(3).max(4);
            }
            Change::Link(address) => {
                style.link = Some(address.clone());
                style.font.color = style.links.color;
                style.underline = style.links.underline;
            }
            Change::Nothing => {}
        }
        style
    }
}

impl FontChange {
    fn applied_to(&self, font: Font) -> Font {
        let font = Font {
            size: self.size.unwrap_or(font.size),
            color: self.color.unwrap_or(font.color),
            ..font
        };
        match self.family.clone() {
            Some(family) => super::klimt::as_java_does(&Font { family, ..font }),
            None => font,
        }
    }
}

/// The font of a heading; level 0 is the largest.
pub(super) fn heading(font: Font, level: usize) -> Font {
    let larger = match level {
        0 => 4,
        1 => 2,
        2 => 1,
        _ => {
            return Font {
                italic: true,
                ..font
            };
        }
    };
    Font {
        size: font.size + larger,
        weight: 700,
        ..font
    }
}

/// Resolves nested styles; neighbours that look the same become one piece.
pub(super) fn pieces(line: &Line, style: &RunStyle) -> Vec<Piece> {
    let mut collected = Vec::new();
    collect((&line.items, line.kind.lead), style, &mut collected);
    collected
}

/// PlantUML enlarges the text of a heading once more in every span inside it, except in links.
fn restyle(style: &RunStyle, change: &Change, lead: Lead) -> RunStyle {
    let style = style.changed(change);
    match (lead, change) {
        (_, Change::Link(_)) => style,
        (Lead::Heading(level), _) => RunStyle {
            font: heading(style.font, level),
            ..style
        },
        _ => style,
    }
}

// The parser keeps spans less than DEEPEST deep.
fn collect((items, lead): (&[Inline], Lead), style: &RunStyle, pieces: &mut Vec<Piece>) {
    for item in items {
        match item {
            Inline::Span(change, items) => {
                collect((items, lead), &restyle(style, change, lead), pieces)
            }
            Inline::Atom(atom) => pieces.push(Piece::Atom(atom.clone(), style.clone())),
            Inline::Text(text) => match pieces.last_mut() {
                Some(Piece::Text(run)) if run.style == *style => run.text.push_str(text),
                _ => pieces.push(Piece::Text(Run {
                    text: text.clone(),
                    style: style.clone(),
                })),
            },
        }
    }
}
