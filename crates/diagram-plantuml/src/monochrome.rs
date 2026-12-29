//! `skinparam monochrome`: a finished picture in shades of grey.
use super::style::Preamble;
use crate::scene::{Brush, Color, Element, Scene, Shape, Style};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Shades {
    Grey,
    /// Light and dark change places.
    Reversed,
}

impl Shades {
    /// What the document asks for, if anything.
    pub fn read(preamble: &Preamble) -> Option<Self> {
        let value = preamble.parameters.get("monochrome")?;
        match value.to_ascii_lowercase().as_str() {
            "true" => Some(Self::Grey),
            "reverse" => Some(Self::Reversed),
            _ => None,
        }
    }

    pub fn apply(self, scene: Scene) -> Scene {
        let elements = scene.elements.into_iter();
        Scene {
            background: scene.background.map(|brush| self.shade_brush(brush)),
            elements: elements
                .map(|element| self.shade_element(element))
                .collect(),
            ..scene
        }
    }

    fn shade(self, color: Color) -> Color {
        let [red, green, blue] = [color.red, color.green, color.blue].map(u32::from);
        let light = ((red * 299 + green * 587 + blue * 114) / 1000) as u8;
        let light = match self {
            Self::Grey => light,
            Self::Reversed => 255 - light,
        };
        Color {
            red: light,
            green: light,
            blue: light,
            alpha: color.alpha,
        }
    }

    fn shade_brush(self, brush: Brush) -> Brush {
        match brush {
            Brush::Solid(color) => Brush::Solid(self.shade(color)),
            Brush::Linear(mut gradient) => {
                for stop in &mut gradient.stops {
                    stop.color = self.shade(stop.color);
                }
                Brush::Linear(gradient)
            }
        }
    }

    fn shade_style(self, style: Style) -> Style {
        Style {
            fill: style.fill.map(|brush| self.shade_brush(brush)),
            stroke: style.stroke.map(|mut stroke| {
                stroke.brush = self.shade_brush(stroke.brush);
                stroke
            }),
        }
    }

    fn shade_element(self, element: Element) -> Element {
        let shapes = element.shapes.into_iter();
        Element {
            shapes: shapes.map(|shape| self.shade_shape(shape)).collect(),
            ..element
        }
    }

    fn shade_shape(self, shape: Shape) -> Shape {
        match shape {
            Shape::Rect(mut rect) => {
                rect.style = self.shade_style(rect.style);
                Shape::Rect(rect)
            }
            Shape::Ellipse { bounds, style } => Shape::Ellipse {
                bounds,
                style: self.shade_style(style),
            },
            Shape::Path(mut path) => {
                path.style = self.shade_style(path.style);
                Shape::Path(path)
            }
            Shape::Text(mut run) => {
                run.color = self.shade(run.color);
                Shape::Text(run)
            }
            image @ Shape::Image(_) => image,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_keep_only_the_lightness_of_a_color() {
        for (shades, expected) in [(Shades::Grey, 76), (Shades::Reversed, 179)] {
            // given
            let red = Color::from_rgb(0xff0000);
            // when
            let shaded = shades.shade(red);
            // then
            let rgb = [shaded.red, shaded.green, shaded.blue];
            assert_eq!(rgb, [expected; 3], "{shades:?}");
        }
    }
}
