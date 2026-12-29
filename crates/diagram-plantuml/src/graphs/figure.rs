//! Draws each element on its own, before anything has a place.
mod activity;
mod class;
mod enclose;
mod note;
mod pseudo;
mod state;
mod symbol;
mod table;

pub(crate) use symbol::enclose_text;

pub(super) use note::{Sheet, Spike, TIP_GAP, draw_note};
pub(super) use state::{Bands, frame_state};
pub(super) use symbol::symbol_names;

use super::{
    block::{Block, reserve},
    look::Dress,
    model::{Entity, Family, Kind},
    svek::plan::{Shield, Size},
    symbols,
    syntax::{Flow, Keyword},
    typeset::{Manner, Typesetter},
    visibility::{Portion, Visibility},
};
use crate::{
    RenderError,
    scene::Shape,
    style::{setting::Alignment, sheet::Style},
};

type Drawn<T> = Result<T, RenderError>;

/// A field or method links can end at.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Anchor {
    pub text: String,
    /// Where its line starts and ends.
    pub reach: (f64, f64),
    /// The middle of its line.
    pub y: f64,
    /// Of its line.
    pub height: f64,
}

#[derive(Clone, Debug)]
pub(super) struct Figure {
    pub block: Block,
    pub anchors: Vec<Anchor>,
    /// The size of the part in the middle that takes a place in the layout, if it is not the whole block.
    pub core: Option<Size>,
    /// Room for the texts around that part.
    pub shield: Shield,
    /// The notes of [`Kind::Tips`], which get their paper once the members they point at have places.
    pub tips: Vec<Sheet>,
    pub tab: Option<super::symbols::Tab>,
}

impl Figure {
    pub fn boxed(block: Block) -> Self {
        Self {
            block: block.ruled(),
            anchors: Vec::new(),
            core: None,
            shield: Shield::default(),
            tips: Vec::new(),
            tab: None,
        }
    }

    /// The size PlantUML gives the layout.
    pub fn core_size(&self) -> Size {
        self.core
            .unwrap_or(Size::new(self.block.width, self.block.height))
    }

    /// The middle of the line that `Class::name` means.
    pub fn find_anchor(&self, name: &str) -> Option<&Anchor> {
        let exact = self.anchors.iter().find(|anchor| anchor.text == name);
        let is_called =
            |anchor: &&Anchor| super::members::Member::read(&anchor.text).is_called(name);
        exact.or_else(|| self.anchors.iter().find(is_called))
    }
}

/// What all figures are drawn with.
pub(super) struct Artist<'t, 'b> {
    pub typesetter: Typesetter<'t, 'b>,
    pub visibility: &'t Visibility,
    pub family: Family,
    pub flow: Flow,
}

impl Artist<'_, '_> {
    /// Draws an element without anything inside it.
    pub fn draw(&mut self, entity: &Entity) -> Drawn<Figure> {
        self.typesetter.context.budget.charge(1)?;
        let figure = self.draw_kind(entity)?;
        let size = (figure.block.width, figure.block.height);
        let shadow = self
            .reserve_shadow(entity, size)
            .filter(|_| figure.core.is_none());
        Ok(Figure {
            block: figure.block.with(shadow),
            ..figure
        })
    }

    /// Room for the shadow of an element of this size, which is counted but not drawn.
    pub fn reserve_shadow(&self, entity: &Entity, (width, height): (f64, f64)) -> Option<Shape> {
        let names = match entity.kind {
            Kind::Class(_) => &["class"],
            Kind::Object | Kind::Map | Kind::Json => &["object"],
            Kind::State => &["state"],
            Kind::Activity => &["activity"],
            Kind::Symbol(symbol) if symbols::is_rectangular(symbol) => symbol_names(symbol),
            _ => return None,
        };
        let reach = 2. * self.style(names, entity).shadowing - 1.;
        (reach > 0.).then(|| reserve((0., 0.), (width + reach, height + reach)))
    }

    fn draw_kind(&mut self, entity: &Entity) -> Drawn<Figure> {
        match entity.kind {
            Kind::Class(keyword) => self.draw_class(entity, keyword),
            Kind::Object => self.draw_object(entity),
            Kind::Map => self.draw_map(entity),
            Kind::Json => self.draw_json(entity),
            Kind::Symbol(symbol) => self.draw_symbol(entity, symbol),
            Kind::State => self.draw_state(entity),
            Kind::Activity => self.draw_activity(entity),
            Kind::Note => self.draw_floating_note(entity),
            Kind::Tips => self.draw_tips(entity),
            Kind::Label => self.draw_transition_label(entity),
            _ => self.draw_pseudo(entity),
        }
    }

    /// The name of the diagram's block in a style sheet.
    pub fn diagram_name(&self) -> &'static str {
        match self.family {
            Family::Class => "classDiagram",
            Family::Description => "componentDiagram",
            Family::State => "stateDiagram",
            Family::Activity => "activityDiagram",
        }
    }

    /// The style of an element, without its own colours.
    fn style(&self, names: &[&str], entity: &Entity) -> Style {
        let names: Vec<_> = [self.diagram_name()].iter().chain(names).copied().collect();
        self.typesetter
            .look
            .style(&names, &entity.style_stereotypes())
    }

    /// The stereotypes to show above the title of a container.
    pub fn draw_group_stereotypes(&mut self, entity: &Entity, symbol: Keyword) -> Drawn<Block> {
        self.draw_stereotypes(entity, symbol_names(symbol))
    }

    /// The stereotypes to show, each on its line and centred.
    fn draw_stereotypes(&mut self, entity: &Entity, names: &[&str]) -> Drawn<Block> {
        let labels = entity.stereotype_labels();
        if labels.is_empty() {
            return Ok(Block::default());
        }
        let names: Vec<_> = names.iter().chain(&["stereotype"]).copied().collect();
        let style = self.style(&names, entity);
        let dress = Dress::read(&entity.colors, &entity.outlines);
        let manner = Manner::of(&dress.wear(style)).aligned(Alignment::Center);
        let is_sprite = |label: &String| {
            let name = label
                .strip_prefix('$')
                .and_then(|name| name.split(['{', '*', ',']).next());
            name.is_some_and(|name| self.typesetter.look.has_sprite(name))
        };
        let symbols = labels
            .iter()
            .filter(|_| entity.kind == Kind::Symbol(Keyword::Archimate));
        let mut sprites = labels
            .iter()
            .cloned()
            .chain(symbols.map(|label| format!("$archimate/{label}")));
        if let Some(sprite) = sprites.find(is_sprite) {
            let sprite = format!("<{sprite}>");
            return self
                .typesetter
                .set(&sprite, &manner.sized(SPRITE_FONT_SIZE));
        }
        // A picture is shown even where stereotypes are hidden.
        if !self.visibility.shows(entity, Portion::Stereotype, false) {
            return Ok(Block::default());
        }
        let (open, close) = self.typesetter.look.guillemets();
        let lines: Vec<_> = labels
            .iter()
            .map(|label| format!("{open}{label}{close}"))
            .collect();
        self.typesetter.set(&lines.join("\n"), &manner)
    }
}

/// The letter or sprite in front of a stereotype: `(E,#FF7700) entity`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Spot {
    pub letter: String,
    pub color: Option<String>,
}

/// Sprites in a text of this size keep their own.
const SPRITE_FONT_SIZE: u16 = 13;

impl Entity {
    /// Stereotypes as style sheets name them.
    pub fn style_stereotypes(&self) -> Vec<String> {
        self.stereotypes
            .iter()
            .map(|text| split_spot(text).1.to_owned())
            .filter(|text| !text.is_empty())
            .collect()
    }

    /// Whether the document gave no text besides the name.
    pub fn is_shown_by_name(&self) -> bool {
        self.body.is_empty() && self.short_name == self.title
    }

    fn stereotype_labels(&self) -> Vec<String> {
        self.style_stereotypes()
    }

    pub fn spot(&self) -> Option<Spot> {
        self.stereotypes.iter().find_map(|text| split_spot(text).0)
    }
}

fn split_spot(text: &str) -> (Option<Spot>, &str) {
    let text = text.trim();
    let Some((inside, label)) = text.strip_prefix('(').and_then(|rest| rest.split_once(')')) else {
        return (None, text);
    };
    let (letter, color) = match inside.split_once(',') {
        Some((letter, color)) => (
            letter,
            Some(color.trim().trim_start_matches('#').to_owned()),
        ),
        None => (inside, None),
    };
    let letter = letter.trim();
    let is_letter = letter.chars().count() == 1;
    if !is_letter && !letter.starts_with('$') {
        return (None, text);
    }
    let letter = if is_letter { letter } else { "" };
    let spot = Spot {
        letter: letter.to_owned(),
        color,
    };
    (Some(spot), label.trim())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_split_the_spot_off_a_stereotype() {
        // given
        let cases = ["(S,#FF7700) Singleton", "plain", "(some) words"];
        // when
        let split = cases.map(split_spot);
        // then
        let spot = Spot {
            letter: "S".into(),
            color: Some("FF7700".into()),
        };
        assert_eq!(
            split,
            [
                (Some(spot), "Singleton"),
                (None, "plain"),
                (None, "(some) words")
            ]
        );
    }
}
