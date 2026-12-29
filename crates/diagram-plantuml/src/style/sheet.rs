//! An ordered list of style rules and the lookup that merges them into one [`Style`].
//! Matching follows PlantUML MIT StyleBuilder and StyleQuery. Copyright 2009-2024 Arnaud Roques.
use super::{
    Font,
    setting::{Alignment, Edges, Marks, Setting, Shown, Slant, clean},
};
use crate::{
    kit::skin,
    scene::{Brush, Color},
};
use std::sync::Arc;

/// Names and stereotypes a rule asks for. All of them must be present, in any order.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Selector {
    pub names: Vec<String>,
    pub stereotypes: Vec<String>,
    pub depth: Option<Depth>,
}

/// A level in a tree, the root being 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Depth {
    Exactly(usize),
    /// `depth(n) *`: this level and everything below it; `*` alone is level 0.
    From(usize),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Rule {
    pub selector: Selector,
    pub settings: Vec<Setting>,
    /// How many lines of the diagram itself stand before it.
    pub after: usize,
}

/// What an element is, for example `["sequencediagram", "participant"]` with its stereotypes.
///
/// `root` is always implied, and `element` outside `document`. Names are matched in any case.
#[derive(Clone, Debug, Default)]
pub(crate) struct Query {
    names: Vec<String>,
    stereotypes: Vec<String>,
    depth: Option<usize>,
}

/// The rules of a document, defaults first. Later rules win; more stereotypes win over fewer.
#[derive(Clone, Debug, Default)]
pub(crate) struct Sheet {
    rules: Vec<Rule>,
    base: Base,
}

/// The `skin` that a document builds on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Base {
    #[default]
    Plain,
    Rose,
}

/// Only what the rules said; everything else is `None`.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Overrides {
    pub background: Option<Brush>,
    pub line_color: Option<Color>,
    pub line_thickness: Option<f64>,
    pub line_style: Option<Arc<[f64]>>,
    pub head_color: Option<Color>,
    pub font_name: Option<Arc<str>>,
    pub font_size: Option<u16>,
    pub font_weight: Option<u16>,
    pub font_slant: Option<Slant>,
    pub font_color: Option<Color>,
    pub hyperlink_color: Option<Color>,
    pub hyperlink_thickness: Option<f64>,
    pub round_corner: Option<f64>,
    pub diagonal_corner: Option<f64>,
    pub shadowing: Option<f64>,
    pub padding: Option<Edges>,
    pub margin: Option<Edges>,
    pub maximum_width: Option<f64>,
    pub minimum_width: Option<f64>,
    pub align: Option<Alignment>,
    pub show_stereotype: Option<Shown>,
    pub marks: Marks,
}

/// How one kind of element looks, with every value decided.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Style {
    /// Fully transparent when nothing is painted.
    pub background: Brush,
    pub line_color: Color,
    pub line_thickness: f64,
    /// Lengths of dashes and gaps; empty is a solid line.
    pub line_style: Arc<[f64]>,
    /// The colour of arrow heads.
    pub head_color: Color,
    pub font: Font,
    pub hyperlink_color: Color,
    /// 0 leaves links without an underline.
    pub hyperlink_thickness: f64,
    /// A diameter, as in PlantUML: the corner's radius is half of it.
    pub round_corner: f64,
    pub diagonal_corner: f64,
    /// The offset of the shadow; 0 is none.
    pub shadowing: f64,
    pub padding: Edges,
    pub margin: Edges,
    /// Text is wrapped at this width.
    pub maximum_width: Option<f64>,
    pub minimum_width: Option<f64>,
    pub align: Alignment,
    pub show_stereotype: Shown,
    pub marks: Marks,
}

impl Query {
    pub fn new(names: &[&str]) -> Self {
        Self {
            names: names.iter().map(|name| clean(name)).collect(),
            ..Self::default()
        }
    }

    /// Adds the stereotypes, written without `<<` and `>>`.
    pub fn with_stereotypes<S: AsRef<str>>(self, stereotypes: &[S]) -> Self {
        Self {
            stereotypes: stereotypes
                .iter()
                .map(|name| clean_stereotype(name.as_ref()))
                .collect(),
            ..self
        }
    }

    pub fn at_depth(self, depth: usize) -> Self {
        Self {
            depth: Some(depth),
            ..self
        }
    }
}

pub(super) fn clean_stereotype(name: &str) -> String {
    clean(name.trim()).split_whitespace().collect()
}

impl Selector {
    /// How strongly this selector fits; `None` when it does not match.
    fn weigh(&self, query: &Query) -> Option<usize> {
        // Titles and the like are no elements.
        let is_element = !query.names.iter().any(|name| name == "document");
        let named = self.names.iter().all(|name| match name.as_str() {
            "root" => true,
            "element" => is_element,
            _ => query.names.contains(name),
        });
        let marked = self
            .stereotypes
            .iter()
            .all(|name| query.stereotypes.contains(name));
        let level = match (self.depth, query.depth) {
            (None, _) => true,
            (Some(Depth::Exactly(wanted)), Some(depth)) => wanted == depth,
            (Some(Depth::From(least)), depth) => least <= depth.unwrap_or(0),
            (Some(Depth::Exactly(_)), None) => false,
        };
        (named && marked && level).then_some(self.stereotypes.len())
    }

    /// The selector for `inner` nested in this one.
    pub(super) fn nest(&self, inner: &Self) -> Self {
        let join = |outer: &[String], inner: &[String]| {
            let added = inner.iter().filter(|name| !outer.contains(name));
            outer.iter().chain(added).cloned().collect()
        };
        Self {
            names: join(&self.names, &inner.names),
            stereotypes: join(&self.stereotypes, &inner.stereotypes),
            depth: inner.depth.or(self.depth),
        }
    }
}

impl Sheet {
    pub fn new(rules: Vec<Rule>) -> Self {
        Self {
            rules,
            base: Base::Plain,
        }
    }

    pub fn on(self, base: Base) -> Self {
        Self { base, ..self }
    }

    pub fn base(&self) -> Base {
        self.base
    }

    /// Whether the document has no style rules of its own.
    pub fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }

    /// What the document's own rules say about `query`.
    pub fn overrides(&self, query: &Query) -> Overrides {
        self.overrides_before(query, usize::MAX)
    }

    /// What the rules above the one-based `line` of the diagram say about `query`.
    pub fn overrides_before(&self, query: &Query, line: usize) -> Overrides {
        let mut matching: Vec<_> = self
            .rules
            .iter()
            .filter(|rule| rule.after < line)
            .filter_map(|rule| Some((rule.selector.weigh(query)?, rule)))
            .collect();
        matching.sort_by_key(|(weight, _)| *weight);
        matching
            .into_iter()
            .flat_map(|(_, rule)| &rule.settings)
            .fold(Overrides::default(), Overrides::with)
    }

    /// What the rules ending with `*` say about everything below `query`.
    pub fn bequeathed(&self, query: &Query) -> Overrides {
        let is_broad = |rule: &&Rule| matches!(rule.selector.depth, Some(Depth::From(_)));
        let rules = self.rules.iter().filter(is_broad).cloned();
        Self::new(rules.collect()).overrides(query)
    }

    /// The complete look of `query`: the document's rules over the built-in defaults.
    pub fn style(&self, query: &Query) -> Style {
        self.overrides(query).complete(skin::find(self.base, query))
    }
}

impl Overrides {
    fn with(mut self, setting: &Setting) -> Self {
        match setting.clone() {
            Setting::Background(brush) => self.background = Some(brush),
            Setting::LineColor(color) => self.line_color = Some(color),
            Setting::LineThickness(width) => self.line_thickness = Some(width),
            Setting::LineStyle(lengths) => self.line_style = Some(lengths),
            Setting::HeadColor(color) => self.head_color = Some(color),
            Setting::FontName(name) => self.font_name = Some(name),
            Setting::FontSize(size) => self.font_size = Some(size),
            Setting::FontWeight(weight) => self.font_weight = Some(weight),
            Setting::FontSlant(slant) => self.font_slant = Some(slant),
            Setting::FontColor(color) => self.font_color = Some(color),
            Setting::HyperlinkColor(color) => self.hyperlink_color = Some(color),
            Setting::HyperlinkThickness(width) => self.hyperlink_thickness = Some(width),
            Setting::RoundCorner(size) => self.round_corner = Some(size),
            Setting::DiagonalCorner(size) => self.diagonal_corner = Some(size),
            Setting::Shadowing(size) => self.shadowing = Some(size),
            Setting::Padding(edges) => self.padding = Some(edges),
            Setting::Margin(edges) => self.margin = Some(edges),
            Setting::MaximumWidth(width) => self.maximum_width = Some(width),
            Setting::MinimumWidth(width) => self.minimum_width = Some(width),
            Setting::Align(side) => self.align = Some(side),
            Setting::ShowStereotype(shown) => self.show_stereotype = Some(shown),
            Setting::MarkerColor(color) => self.marks.color = Some(color),
            Setting::MarkerShape(shape) => self.marks.shape = Some(shape),
            Setting::MarkerSize(size) => self.marks.size = Some(size),
            Setting::BarWidth(share) => self.marks.bar_width = Some(share),
        }
        self
    }

    /// Fills the gaps from `base`.
    pub fn complete(self, base: Style) -> Style {
        let line_color = self.line_color.unwrap_or(base.line_color);
        Style {
            font: self.font(&base.font),
            background: self.background.unwrap_or(base.background),
            line_color,
            line_thickness: self.line_thickness.unwrap_or(base.line_thickness),
            line_style: self.line_style.unwrap_or(base.line_style),
            head_color: self.head_color.unwrap_or(line_color),
            hyperlink_color: self.hyperlink_color.unwrap_or(base.hyperlink_color),
            hyperlink_thickness: self.hyperlink_thickness.unwrap_or(base.hyperlink_thickness),
            round_corner: self.round_corner.unwrap_or(base.round_corner),
            diagonal_corner: self.diagonal_corner.unwrap_or(base.diagonal_corner),
            shadowing: self.shadowing.unwrap_or(base.shadowing),
            padding: self.padding.unwrap_or(base.padding),
            margin: self.margin.unwrap_or(base.margin),
            maximum_width: self.maximum_width.or(base.maximum_width),
            minimum_width: self.minimum_width.or(base.minimum_width),
            align: self.align.unwrap_or(base.align),
            show_stereotype: self.show_stereotype.unwrap_or(base.show_stereotype),
            marks: Marks {
                color: self.marks.color.or(base.marks.color),
                shape: self.marks.shape.or(base.marks.shape),
                size: self.marks.size.or(base.marks.size),
                bar_width: self.marks.bar_width.or(base.marks.bar_width),
            },
        }
    }

    /// `base` with this rule set's font properties.
    pub fn font(&self, base: &Font) -> Font {
        Font {
            family: self
                .font_name
                .clone()
                .unwrap_or_else(|| base.family.clone()),
            size: self.font_size.unwrap_or(base.size),
            weight: self.font_weight.unwrap_or(base.weight),
            italic: self
                .font_slant
                .map_or(base.italic, |slant| slant == Slant::Italic),
            color: self.font_color.map_or(base.color, super::Color::from),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(names: &[&str], stereotypes: &[&str], setting: Setting) -> Rule {
        Rule {
            selector: Selector {
                names: names.iter().map(ToString::to_string).collect(),
                stereotypes: stereotypes.iter().map(ToString::to_string).collect(),
                depth: None,
            },
            settings: vec![setting],
            after: 0,
        }
    }

    #[test]
    fn should_know_the_look_above_a_line() {
        // given
        let plain = rule(&["task"], &[], Setting::LineThickness(1.));
        let late = Rule {
            after: 3,
            ..rule(&["task"], &[], Setting::LineThickness(4.))
        };
        let sheet = Sheet::new(vec![plain, late]);
        // when
        let widths = [3, 4].map(|line| {
            sheet
                .overrides_before(&Query::new(&["task"]), line)
                .line_thickness
        });
        // then
        assert_eq!(widths, [Some(1.), Some(4.)]);
    }

    #[test]
    fn should_let_later_rules_win_and_more_stereotypes_win_over_order() {
        // given
        let sheet = Sheet::new(vec![
            rule(&["participant"], &["hot"], Setting::LineThickness(3.)),
            rule(&["participant"], &[], Setting::LineThickness(1.)),
            rule(&["root"], &[], Setting::LineThickness(2.)),
            rule(&["actor"], &[], Setting::LineThickness(9.)),
        ]);
        let plain = Query::new(&["sequenceDiagram", "participant"]);
        let marked = plain.clone().with_stereotypes(&["Hot"]);
        // when
        let widths = [plain, marked].map(|query| sheet.style(&query).line_thickness);
        // then
        assert_eq!(widths, [2., 3.]);
    }

    #[test]
    fn should_match_tree_levels() {
        // given
        let at = |depth, width| Rule {
            selector: Selector {
                names: vec!["mindmapdiagram".into()],
                stereotypes: Vec::new(),
                depth: Some(depth),
            },
            settings: vec![Setting::LineThickness(width)],
            after: 0,
        };
        let sheet = Sheet::new(vec![at(Depth::From(1), 5.), at(Depth::Exactly(2), 7.)]);
        // when
        let widths = [0, 1, 2, 3].map(|depth| {
            sheet
                .overrides(&Query::new(&["mindmapDiagram"]).at_depth(depth))
                .line_thickness
        });
        // then
        assert_eq!(widths, [None, Some(5.), Some(7.), Some(5.)]);
    }
}
