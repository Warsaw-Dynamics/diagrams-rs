//! The styles, settings and texts from which the parts of a sequence diagram are made.
//! Translated from PlantUML MIT skin/rose/Rose, skin/AbstractTextualComponent, skin/SkinParam.
//! Copyright 2009-2024 Arnaud Roques.
use crate::{
    RenderError,
    kit::{draw::escape, skin::Skin},
    klimt::{TextBlock, as_java_does},
    scene::Stroke,
    sketch::{Point, Rect},
    style::{Alignment, Query, Style, setting::Edges},
    text::{Context, Label, Look},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Heads {
    /// With a notch at the back.
    Notched,
    Triangles,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Replies {
    /// The text stands above the arrow, as for every message.
    Above,
    Below,
}

/// On which side of its arrow the text of a message stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MessageSide {
    Fixed(Alignment),
    /// Beside the participant that the document names first.
    First,
    Direction,
    ReverseDirection,
}

/// Settings that are no styles.
#[derive(Clone, Debug)]
pub(super) struct Habits {
    pub heads: Heads,
    pub replies: Replies,
    pub message_side: MessageSide,
    /// Texts of messages are broken at this width.
    pub longest_message: Option<f64>,
    pub note_side: Option<Alignment>,
    /// On every side of every text.
    pub text_padding: f64,
    pub message_padding: Edges,
    pub message_margin: Edges,
}

impl Habits {
    fn read(context: &Context<'_>, arrow: &Style) -> Self {
        let number = |name| {
            context
                .parameter(name)?
                .parse::<f64>()
                .ok()
                .filter(|size| *size > 0.)
        };
        let edges =
            |name| number(name).map_or(Edges::default(), |size: f64| every_side(size.min(1000.)));
        let is_true = |name| {
            context
                .parameter(name)
                .is_some_and(|value| value.eq_ignore_ascii_case("true"))
        };
        Self {
            heads: if is_strict(context) {
                Heads::Triangles
            } else {
                Heads::Notched
            },
            replies: if is_true("responsemessagebelowarrow") {
                Replies::Below
            } else {
                Replies::Above
            },
            message_side: read_message_side(context, arrow),
            longest_message: number("wrapmessagewidth").or_else(|| number("maxmessagesize")),
            note_side: read_note_side(context),
            text_padding: number("padding").unwrap_or(0.).min(1000.),
            message_padding: edges("sequencemessagepadding"),
            message_margin: edges("sequencemessagemargin"),
        }
    }
}

fn read_note_side(context: &Context<'_>) -> Option<Alignment> {
    let names = ["notetextalignment", "defaulttextalignment"];
    names
        .into_iter()
        .find_map(|name| context.parameter(name).and_then(read_side))
}

fn every_side(size: f64) -> Edges {
    Edges {
        top: size,
        right: size,
        bottom: size,
        left: size,
    }
}

fn read_side(name: &str) -> Option<Alignment> {
    match name.to_ascii_lowercase().as_str() {
        "left" => Some(Alignment::Left),
        "center" => Some(Alignment::Center),
        "right" => Some(Alignment::Right),
        _ => None,
    }
}

fn read_message_side(context: &Context<'_>, arrow: &Style) -> MessageSide {
    let names = [
        "sequencemessagealignment",
        "sequencemessagealign",
        "arrowmessagealignment",
    ];
    let side = names
        .iter()
        .find_map(|name| context.parameter(name))
        .unwrap_or("");
    match side.to_ascii_lowercase().as_str() {
        "first" => MessageSide::First,
        "direction" => MessageSide::Direction,
        "reversedirection" => MessageSide::ReverseDirection,
        side => MessageSide::Fixed(read_side(side).unwrap_or(arrow.align)),
    }
}

/// `skinparam style strictuml`: triangles for heads, and no participants at the bottom.
pub(super) fn is_strict(context: &Context<'_>) -> bool {
    context
        .parameter("style")
        .is_some_and(|style| style.eq_ignore_ascii_case("strictuml"))
}

/// What the parts of a diagram are made with.
pub(super) struct Studio<'c, 'b> {
    pub context: &'c mut Context<'b>,
    pub habits: Habits,
    skin: Skin,
}

impl<'c, 'b> Studio<'c, 'b> {
    pub fn new(context: &'c mut Context<'b>, skin: Skin) -> Self {
        let arrow = skin.find(&["sequenceDiagram", "arrow"]);
        Self {
            habits: Habits::read(context, &arrow),
            context,
            skin,
        }
    }

    /// From now on styles are those above the one-based `line` of the diagram: later ones do not
    /// reach what stands there.
    pub fn turn_to(&mut self, line: usize) {
        self.skin = self.skin.as_of(line);
    }

    pub fn style(&self, names: &[&str]) -> Style {
        self.marked_style(names, &[])
    }

    /// The style of an element with stereotypes.
    pub fn marked_style(&self, names: &[&str], marks: &[String]) -> Style {
        let names: Vec<_> = ["sequenceDiagram"].iter().chain(names).copied().collect();
        self.skin.style(&Query::new(&names).with_stereotypes(marks))
    }

    /// Rich text; markup that breaks its rules is shown as it is.
    pub fn typeset(&mut self, text: &str, look: Look) -> Result<Label, RenderError> {
        let mut look = look;
        look.base.font = as_java_does(&look.base.font);
        let label = match self.context.text(text, &look) {
            Err(RenderError::InvalidSource(_) | RenderError::UnsupportedFeature(_)) => self
                .context
                .text(&escape(&text.replace("\\n", "\n")), &look),
            label => label,
        }?;
        Ok(pad(label, self.habits.text_padding))
    }

    /// The text of a part, which has no size without words.
    pub fn text(&mut self, text: &str, look: Look) -> Result<Label, RenderError> {
        if text.is_empty() {
            return Ok(no_label());
        }
        self.typeset(text, look)
    }
}

/// `label` with room on every side.
fn pad(label: Label, room: f64) -> Label {
    if room <= 0. || label.lines.is_empty() {
        return label;
    }
    let mut lines = label.lines.to_vec();
    lines.iter_mut().for_each(|line| line.x += room);
    if let Some(first) = lines.first_mut() {
        first.height += room;
        first.baseline += room;
    }
    if let Some(last) = lines.last_mut() {
        last.height += room;
    }
    Label {
        lines: lines.into(),
        width: label.width + 2. * room,
        height: label.height + 2. * room,
    }
}

pub(super) fn no_label() -> Label {
    Label {
        lines: Vec::new().into(),
        width: 0.,
        height: 0.,
    }
}

pub(super) fn look_of_text(style: &Style) -> Look {
    Look::tight(style.font.clone())
        .ruled(style.line_color)
        .on(style.align)
}

/// `label` as a block that also takes no room without words.
pub(super) fn block_of(label: &Label) -> TextBlock {
    if label.lines.is_empty() {
        return TextBlock::empty(0., 0.);
    }
    TextBlock::of_label(label)
}

pub(super) const fn at(x: f64, y: f64) -> Point {
    Point { x, y }
}

pub(super) const fn area(x: f64, y: f64, width: f64, height: f64) -> Rect {
    Rect {
        x,
        y,
        width,
        height,
    }
}

/// A plain line of another thickness in the colour of `stroke`.
pub(super) fn plain(stroke: &Option<Stroke>, width: f64) -> Option<Stroke> {
    stroke.as_ref().map(|stroke| Stroke {
        width,
        dash: Vec::new(),
        ..stroke.clone()
    })
}

pub(super) fn dashed(stroke: &Option<Stroke>, width: f64) -> Option<Stroke> {
    stroke.as_ref().map(|stroke| Stroke {
        width,
        dash: vec![2., 2.],
        ..stroke.clone()
    })
}
