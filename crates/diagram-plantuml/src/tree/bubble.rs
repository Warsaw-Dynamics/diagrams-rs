//! The text of a node with the box around it.
//! Follows PlantUML MIT mindmap.* and wbs.*. Copyright 2009-2024 Arnaud Roques.
use super::{build::Idea, syntax::Shape as Outline};
use crate::{
    RenderError,
    kit::draw::{Sketch, Words, area, look_of, styled_box},
    sketch::{Point, Rect, Shape},
    style::{Alignment, Style, setting::Edges},
};

pub(super) struct Bubble {
    words: Option<Words>,
    style: Style,
    outline: Outline,
    insets: Edges,
    pub width: f64,
    pub height: f64,
}

impl Bubble {
    /// `bare_insets` stand around a text without a box.
    pub fn measure(
        sketch: &mut Sketch<'_, '_>,
        idea: &Idea,
        style: Style,
        bare_insets: Edges,
    ) -> Result<Self, RenderError> {
        let style = Style {
            background: idea.color.clone().unwrap_or(style.background),
            ..style
        };
        if idea.shape == Outline::Pseudo {
            return Ok(Self {
                words: None,
                style,
                outline: idea.shape,
                insets: Edges::default(),
                width: 0.,
                height: 0.,
            });
        }
        let words = sketch.wrapped_words(&idea.label, &style)?;
        let (insets, least) = match idea.shape {
            Outline::Box => (style.padding, style.minimum_width.unwrap_or(0.)),
            _ => (bare_insets, 0.),
        };
        Ok(Self {
            width: (words.width + insets.left + insets.right).max(least),
            height: words.height + insets.top + insets.bottom,
            words: Some(words),
            outline: idea.shape,
            insets,
            style,
        })
    }

    pub fn bounds(&self, at: Point) -> Rect {
        area(at.x, at.y, self.width, self.height)
    }

    /// The shapes with the top left corner at `at`.
    pub fn draw(&self, at: Point) -> Vec<Shape> {
        let bounds = self.bounds(at);
        let look = look_of(&self.style);
        let is_drawn = look.fill.is_some() || look.stroke.is_some();
        let outline =
            (self.outline == Outline::Box && is_drawn).then(|| styled_box(bounds, &self.style));
        let text = self.words.as_ref().map(|words| {
            let left = bounds.x + self.insets.left;
            let spare = bounds.width - self.insets.left - self.insets.right - words.width;
            let x = match self.style.align {
                Alignment::Left => left,
                Alignment::Center => left + spare / 2.,
                Alignment::Right => left + spare,
            };
            let words = words.stretched(self.insets.left, self.insets.right + spare);
            words.at(Point::new(x, bounds.y + self.insets.top))
        });
        outline.into_iter().chain(text).collect()
    }
}
