//! What a diagram looks like: colours, fonts, style rules and the texts around it.
//! Based on PlantUML MIT's style and skin packages. Copyright 2009-2024 Arnaud Roques.
pub(super) mod color;
pub(super) mod parse;
pub(super) mod setting;
pub(super) mod sheet;
pub(super) mod skinparam;

pub(super) use setting::Alignment;

pub(super) use sheet::{Query, Sheet, Style};

pub(super) use super::scaling::Scale;
use crate::scene;
use std::{collections::BTreeMap, sync::Arc};

/// Nothing painted.
pub(super) fn is_transparent(color: scene::Color) -> bool {
    color.alpha == 0
}

/// `0xTTRRGGBB`, where `TT` is transparency: plain `0xRRGGBB` is opaque.
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub(super) struct Color(pub u32);
impl From<Color> for scene::Color {
    fn from(color: Color) -> Self {
        Self::from_rgb(color.0 & 0xffffff).with_alpha(255 - (color.0 >> 24) as u8)
    }
}
impl From<scene::Color> for Color {
    fn from(color: scene::Color) -> Self {
        let [_, red, green, blue] = [0, color.red, color.green, color.blue].map(u32::from);
        Self(u32::from(255 - color.alpha) << 24 | red << 16 | green << 8 | blue)
    }
}

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub(super) struct Font {
    pub family: Arc<str>,
    pub size: u16,
    pub weight: u16,
    pub italic: bool,
    pub color: Color,
}
impl Font {
    /// The font as painters get it, with a generic family at the end.
    pub fn resolve(&self) -> scene::Font {
        let families = self
            .family
            .split(", ")
            .map(str::to_owned)
            .collect::<Vec<_>>();
        let fallback = find_generic(&families).map(str::to_owned);
        scene::Font {
            families: families.into_iter().chain(fallback).collect(),
            size: self.size.into(),
            weight: self.weight,
            italic: self.italic,
        }
    }
}

/// The kind of font to use where none of `families` is installed.
pub(super) fn find_generic(families: &[String]) -> Option<&'static str> {
    const GENERIC: [&str; 3] = ["sans-serif", "serif", "monospace"];
    let is_generic = |family: &String| GENERIC.contains(&family.as_str());
    if families.iter().any(is_generic) {
        return None;
    }
    let names = families.join(",").to_ascii_lowercase();
    let has = |words: &[&str]| words.iter().any(|word| names.contains(word));
    // "Lucida Sans Unicode" is no coding font
    if has(&["mono", "courier", "consol", "menlo", "code"]) && !has(&["unicode"]) {
        return Some("monospace");
    }
    if has(&["sans-serif"]) {
        return Some("sans-serif");
    }
    if has(&["times", "georgia", "garamond", "palatino", "serif"]) {
        return Some("serif");
    }
    Some("sans-serif")
}

impl Default for Font {
    fn default() -> Self {
        Self {
            family: Arc::from(""),
            size: 14,
            weight: 400,
            italic: false,
            color: Color(0x172033),
        }
    }
}

/// The texts with a font of their own. `Element` is everything inside the diagram.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Role {
    Title,
    Legend,
    Header,
    Footer,
    Caption,
    Mainframe,
}
impl Role {
    pub fn name(self) -> &'static str {
        match self {
            Self::Title => "title",
            Self::Legend => "legend",
            Self::Header => "header",
            Self::Footer => "footer",
            Self::Caption => "caption",
            Self::Mainframe => "mainframe",
        }
    }

    /// The names this text has in a style sheet.
    pub fn query(self) -> Query {
        match self {
            Self::Mainframe => Query::new(&["document", "mainframe"]),
            other => Query::new(&["document", other.name()]),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Placement {
    Above,
    Below,
}

/// A title, header, footer, caption, legend or main frame around the diagram.
#[derive(Clone, Debug)]
pub(super) struct Region {
    pub role: Role,
    /// Lines are separated by `\n` as in labels.
    pub text: String,
    /// As the command says; otherwise the style decides.
    pub align: Option<Alignment>,
    /// Only a legend has a choice.
    pub placement: Placement,
}

/// A `hide`, `show`, `remove` or `restore` command, for the diagram family to apply in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Visibility {
    pub command: String,
    /// The rest of the line, for example `empty members` or `<<stereotype>> circle`.
    pub target: String,
    /// Where the command stands, for messages.
    pub place: String,
}

/// A `sprite` definition as written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Sprite {
    pub name: String,
    /// Everything after the word `sprite` on its line.
    pub header: String,
    /// The lines between the braces, if any.
    pub rows: Vec<String>,
}

/// Everything a document says about its look, apart from the diagram itself.
#[derive(Clone, Debug, Default)]
pub(super) struct Preamble {
    /// `None` when the document does not choose one.
    pub background: Option<scene::Brush>,
    pub regions: Vec<Region>,
    pub sheet: Arc<Sheet>,
    pub scale: Scale,
    pub visibility: Vec<Visibility>,
    /// Skinparams that are not styles, such as `linetype`, by names in lower case without `_` and `.`.
    pub parameters: BTreeMap<String, String>,
    /// `!pragma` names and values in order.
    pub pragmas: Vec<(String, String)>,
    /// `!option` names and values in order.
    pub options: Vec<(String, String)>,
    pub sprites: Vec<Sprite>,
    /// The paths of `#highlight` lines.
    pub highlights: Vec<String>,
    pub diagnostics: Vec<String>,
}

impl Preamble {
    pub fn with_sheet(self, sheet: Arc<Sheet>) -> Self {
        Self {
            background: sheet.overrides(&Query::new(&["document"])).background,
            sheet,
            ..self
        }
    }

    /// Takes the page's colour from the block of this diagram, for example `classDiagram`, if it has one.
    pub fn on_page_of(self, diagram: &str) -> Self {
        let background = self
            .sheet
            .overrides(&Query::new(&["document", diagram]))
            .background;
        Self { background, ..self }
    }

    /// What `scale` and `skinparam dpi` do to a page of this size.
    pub fn scale_factor(&self, size: (f64, f64)) -> f64 {
        const SCREEN: f64 = 96.;
        let dpi = self
            .parameters
            .get("dpi")
            .and_then(|dpi| dpi.trim().parse::<u16>().ok());
        let density = dpi
            .filter(|dpi| *dpi > 0)
            .map_or(1., |dpi| f64::from(dpi) / SCREEN);
        self.scale.factor(size) * density.min(20.)
    }

    /// The font inside a diagram whose style name is, for example, `classDiagram`.
    pub fn font_in(&self, diagram: &str) -> Font {
        self.sheet.style(&Query::new(&[diagram])).font
    }
}
