//! The colours, fonts and corners of graph diagrams: PlantUML's own by default, changed by the document.
use crate::{
    kit::skin,
    library,
    scene::{Brush, Color, Stroke, Style as Painted},
    style::{
        Color as Ink, Font, Sprite,
        color::{self, ColorScheme, TRANSPARENT},
        sheet::{Query, Sheet, Style},
    },
};
use std::{collections::BTreeMap, sync::Arc};

/// What the document says about its look, over the defaults.
#[derive(Clone, Debug, Default)]
pub(crate) struct Look {
    pub sheet: Arc<Sheet>,
    /// Skinparams that are no styles, by names in lower case.
    pub parameters: BTreeMap<String, String>,
    pub sprites: Vec<Sprite>,
}

impl Look {
    pub fn style<S: AsRef<str>>(&self, names: &[&str], stereotypes: &[S]) -> Style {
        let query = Query::new(names).with_stereotypes(stereotypes);
        self.sheet
            .overrides(&query)
            .complete(skin::find(self.sheet.base(), &query))
    }

    /// The brush the document chose for these names, if any.
    pub fn chosen_background(&self, names: &[&str]) -> Option<Brush> {
        self.sheet.overrides(&Query::new(names)).background
    }

    pub fn parameter(&self, name: &str) -> Option<&str> {
        self.parameters.get(name).map(|value| value.trim())
    }

    pub fn has_sprite(&self, name: &str) -> bool {
        self.sprites.iter().any(|sprite| sprite.name == name)
            || library::find_sprite(name).is_some()
    }

    pub fn number(&self, name: &str) -> Option<f64> {
        let number = self.parameter(name)?.parse::<f64>().ok()?;
        (0. ..=1000.).contains(&number).then_some(number)
    }

    /// What stands around stereotypes.
    pub fn guillemets(&self) -> (&str, &str) {
        match self.parameter("guillemet") {
            Some(value) if value.eq_ignore_ascii_case("false") => ("<<", ">>"),
            Some(value) if value.eq_ignore_ascii_case("none") => ("", ""),
            Some(value) => value.split_once(' ').unwrap_or(("«", "»")),
            None => ("«", "»"),
        }
    }
}

/// The fill and outline of a style.
pub(super) fn paint(style: &Style) -> Painted {
    Painted {
        fill: visible(style.background.clone()),
        stroke: stroke(style),
    }
}

/// The outline of a style without its fill.
pub(super) fn trace(style: &Style) -> Painted {
    Painted {
        fill: None,
        stroke: stroke(style),
    }
}

fn stroke(style: &Style) -> Option<Stroke> {
    let is_drawn =
        style.line_color != TRANSPARENT && style.line_color.alpha > 0 && style.line_thickness > 0.;
    is_drawn.then(|| {
        Stroke::solid(style.line_color, style.line_thickness).with_dash(style.line_style.to_vec())
    })
}

fn visible(brush: Brush) -> Option<Brush> {
    match brush {
        Brush::Solid(color) if color.alpha == 0 => None,
        brush => Some(brush),
    }
}

/// Colours written behind one element: `#red`, `#back:red;line:blue;line.dashed`, `##[dotted]green`.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Dress {
    pub background: Option<Brush>,
    pub header: Option<Brush>,
    pub line: Option<Color>,
    pub text: Option<Color>,
    pub thickness: Option<f64>,
    pub dash: Option<Arc<[f64]>>,
}

impl Dress {
    pub fn read(colors: &[String], outlines: &[String]) -> Self {
        let dress = colors
            .iter()
            .flat_map(|color| color.split(';'))
            .fold(Self::default(), Self::with_part);
        outlines
            .iter()
            .fold(dress, |dress, outline| dress.with_outline(outline))
    }

    fn with_part(self, part: &str) -> Self {
        let part = part.trim();
        let color = |text: &str| color::parse(text.trim_start_matches('#'), ColorScheme::Light);
        match part.split_once(':') {
            Some(("line" | "border", value)) => Self {
                line: color(value).or(self.line),
                ..self
            },
            Some(("text", value)) => Self {
                text: color(value).or(self.text),
                ..self
            },
            Some(("header", value)) => Self {
                header: read_brush(value).or(self.header),
                ..self
            },
            Some(("back", value)) => Self {
                background: read_brush(value).or(self.background),
                ..self
            },
            // `line.dashed:blue`
            Some((key, value)) => match key.strip_prefix("line.") {
                Some(style) => Self {
                    line: color(value).or(self.line),
                    ..self
                }
                .with_line_style(style),
                None => self,
            },
            None => match part.strip_prefix("line.") {
                Some(style) => self.with_line_style(style),
                None => Self {
                    background: read_brush(part).or(self.background),
                    ..self
                },
            },
        }
    }

    fn with_outline(self, outline: &str) -> Self {
        let (style, color) = match outline
            .strip_prefix('[')
            .and_then(|rest| rest.split_once(']'))
        {
            Some((style, color)) => (style, color),
            None => ("", outline),
        };
        let line = color::parse(color, ColorScheme::Light).or(self.line);
        Self { line, ..self }.with_line_style(style)
    }

    fn with_line_style(self, style: &str) -> Self {
        match style.to_ascii_lowercase().as_str() {
            "dashed" => Self {
                dash: Some(Arc::from(DASHED)),
                thickness: self.thickness.or(Some(1.)),
                ..self
            },
            "dotted" => Self {
                dash: Some(Arc::from(DOTTED)),
                thickness: self.thickness.or(Some(1.)),
                ..self
            },
            "bold" => Self {
                thickness: Some(2.),
                ..self
            },
            _ => self,
        }
    }

    pub fn wear(&self, style: Style) -> Style {
        let line_color = self.line.unwrap_or(style.line_color);
        Style {
            background: self.background.clone().unwrap_or(style.background),
            line_color,
            line_thickness: self.thickness.unwrap_or(style.line_thickness),
            line_style: self.dash.clone().unwrap_or(style.line_style),
            font: self.wear_font(style.font),
            ..style
        }
    }

    pub fn wear_font(&self, font: Font) -> Font {
        Font {
            color: self.text.map_or(font.color, Ink::from),
            ..font
        }
    }
}

pub(super) const DASHED: [f64; 2] = [7., 7.];
pub(super) const DOTTED: [f64; 2] = [1., 3.];

fn read_brush(text: &str) -> Option<Brush> {
    color::parse_brush(text.trim_start_matches('#'), ColorScheme::Light)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::parse;

    #[test]
    fn should_put_the_document_over_the_defaults() {
        // given
        let lines = [(1, "class { LineColor red }")];
        let look = Look {
            sheet: Arc::new(parse::parse(&lines, ColorScheme::Light).sheet()),
            ..Look::default()
        };
        // when
        let style = look.style::<&str>(&["classDiagram", "class"], &[]);
        // then
        assert_eq!(style.line_color, Color::from_rgb(0xff0000));
        assert_eq!((style.round_corner, style.line_thickness), (5., 0.5));
    }

    #[test]
    fn should_read_the_colours_of_one_element() {
        // given
        let colors = ["back:red;line:blue;line.dashed;text:green".to_owned()];
        // when
        let dress = Dress::read(&colors, &["[bold]yellow".to_owned()]);
        // then
        assert_eq!(dress.background, Some(Color::from_rgb(0xff0000).into()));
        assert_eq!(dress.line, Some(Color::from_rgb(0xffff00)));
        assert_eq!(dress.text, Some(Color::from_rgb(0x008000)));
        assert_eq!(
            (dress.thickness, dress.dash.as_deref()),
            (Some(2.), Some(&DASHED[..]))
        );
    }
}
