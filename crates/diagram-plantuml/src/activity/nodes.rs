//! Actions, circles, bars and the diamonds of conditions.
//! Translated from PlantUML MIT activitydiagram3/ftile/vertical/FtileBox, FtileCircle*, FtileBlackBlock, FtileThinSplit, FtileDiamond*. Copyright 2009-2024 Arnaud Roques.
use super::{
    canvas::{Grip, Made, Mark, Owner, Picture},
    maker::{Maker, dress, find_style, set_padded},
    model::{Looks, Outline, Step},
    outline::{draw_outline, draw_polygon, find_shield},
    tile::{Arrow, Geometry, Tile},
};
use crate::{
    kit::draw::look_of,
    klimt::{Paint, as_java_does},
    scene::{Point, Rect, Stroke},
    style::Alignment,
    text::{Label, Look},
};

const SIZE: f64 = 20.;
pub(super) const BAR: f64 = 6.;

const fn square(size: f64, at: f64) -> Rect {
    Rect {
        x: at,
        y: at,
        width: size,
        height: size,
    }
}

impl Maker<'_, '_> {
    pub fn make_action(
        &mut self,
        (shape, text): (Outline, &str),
        looks: &Looks,
        lane: Option<usize>,
    ) -> Made<Tile> {
        let plain = [shape.name().to_owned()];
        let names = if looks.stereotypes.is_empty() && shape != Outline::Plain {
            &plain[..]
        } else {
            &looks.stereotypes
        };
        let style = dress(find_style(self.context, &["activity"], names), looks);
        let look = Look::tight(as_java_does(&style.font))
            .ruled(style.line_color)
            .on(self.find_side("defaulttextalignment", style.align));
        let label = set_padded(self.context, text, &look.wrapped(style.maximum_width))?;
        let padding = style.padding;
        let least = style.minimum_width.unwrap_or(0.);
        let width = (label.width + padding.left + padding.right).max(least);
        let height = label.height + padding.top + padding.bottom;
        let total = width + find_shield(shape);
        let mut picture = Picture::new(Owner {
            name: text.to_owned(),
            link: looks.link.clone().or(label.link()),
            ..Owner::of_kind("activity-action")
        });
        picture.marks = draw_outline(
            shape,
            (width, height),
            (look_of(&style), style.round_corner),
        );
        picture.shade(style.shadowing);
        let at = match style.align {
            Alignment::Left => Point::new(padding.left, padding.top),
            Alignment::Center => Point::new((total - label.width) / 2., padding.bottom),
            Alignment::Right => Point::new(total - label.width - padding.right, padding.bottom),
        };
        picture.write(
            at,
            &label.stretched(padding.left, total - padding.right - label.width),
        );
        let size = Geometry {
            width: total,
            left: width / 2.,
            ..Geometry::centered(width, height)
        };
        let link_in = Arrow {
            strands: self.strands.clone(),
            label: None,
        };
        Ok(Tile {
            link_in,
            ..Tile::of_picture(picture, lane, size)
        })
    }

    pub fn make_start(&mut self, step: &Step) -> Tile {
        let style = dress(
            find_style(self.context, &["circle", "start"], &[]),
            &step.looks,
        );
        let mut picture = Picture::new(Owner::of_kind("activity-start"));
        picture.push(Mark::ellipse(square(SIZE, 0.), look_of(&style)));
        picture.shade(style.shadowing);
        Tile::of_picture(picture, step.lane, Geometry::centered(SIZE, SIZE))
    }

    pub fn make_stop(&mut self, step: &Step) -> Tile {
        const RING: f64 = 22.;
        const GAP: f64 = 5.;
        let style = dress(
            find_style(self.context, &["circle", "stop"], &[]),
            &step.looks,
        );
        let paint = look_of(&style);
        let mut picture = Picture::new(Owner::of_kind("activity-stop"));
        picture.push(Mark::ellipse(
            square(RING, 0.),
            Paint {
                fill: None,
                ..paint.clone()
            },
        ));
        picture.shade(style.shadowing);
        let dot = Paint {
            stroke: Some(Stroke::solid(style.line_color, 1.)),
            ..paint
        };
        picture.push(Mark::ellipse(square(RING - 2. * GAP, GAP), dot));
        let size = Geometry {
            leave: None,
            ..Geometry::centered(RING, RING)
        };
        Tile::of_picture(picture, step.lane, size)
    }

    pub fn make_end(&mut self, step: &Step) -> Tile {
        const THICKNESS: f64 = 2.5;
        let style = dress(
            find_style(self.context, &["circle", "end"], &[]),
            &step.looks,
        );
        let mut picture = Picture::new(Owner::of_kind("activity-end"));
        picture.push(Mark::ellipse(
            square(SIZE, 0.),
            Paint {
                fill: None,
                ..look_of(&style)
            },
        ));
        picture.shade(style.shadowing);
        let length = (SIZE - THICKNESS) / 2_f64.sqrt();
        let near = (SIZE - length) / 2.;
        let stroke = Some(Stroke::solid(style.line_color, THICKNESS));
        let line = |from: (f64, f64), to: (f64, f64)| {
            Mark::line(
                Point::new(from.0, from.1),
                Point::new(to.0, to.1),
                stroke.clone(),
            )
        };
        picture.push(line((near, near), (near + length, near + length)));
        picture.push(line(
            (near, SIZE - near),
            (near + length, SIZE - near - length),
        ));
        let size = Geometry {
            leave: None,
            ..Geometry::centered(SIZE, SIZE)
        };
        Tile::of_picture(picture, step.lane, size)
    }

    pub fn make_spot(&mut self, letter: &str, step: &Step) -> Made<Tile> {
        let style = dress(
            find_style(self.context, &["circle", "spot"], &[]),
            &step.looks,
        );
        let mut picture = Picture::new(Owner {
            name: letter.to_owned(),
            ..Owner::of_kind("activity-spot")
        });
        picture.push(Mark::ellipse(square(SIZE, 0.), look_of(&style)));
        picture.shade(style.shadowing);
        let label = self
            .context
            .text(letter, &Look::tight(as_java_does(&style.font)))?;
        let at = Point::new((SIZE - label.width) / 2., (SIZE - label.height) / 2.);
        for mark in Mark::list_text(at, &label) {
            picture.push(mark.gripped(Grip::Ghost));
        }
        Ok(Tile::of_picture(
            picture,
            step.lane,
            Geometry::centered(SIZE, SIZE),
        ))
    }

    /// The bar where branches start or end.
    pub fn make_bar(
        &mut self,
        (width, lane): (f64, Option<usize>),
        looks: &Looks,
        label: Option<&Label>,
    ) -> Tile {
        const GAP: f64 = 5.;
        let style = dress(find_style(self.context, &["activitybar"], &[]), looks);
        let mut picture = Picture::new(Owner::of_kind("activity-fork"));
        let fill = look_of(&style).fill;
        let stroke = fill
            .as_ref()
            .map(|fill| Stroke::solid(first_color(fill), 1.));
        let bounds = Rect {
            x: 0.,
            y: 0.,
            width,
            height: BAR,
        };
        picture.push(Mark::rect(bounds, 5., Paint { fill, stroke }).gripped(Grip::Bar));
        picture.shade(style.shadowing);
        let mut size = Geometry::centered(width, BAR);
        if let Some(label) = label {
            picture.write(Point::new(width + GAP, -label.height / 2.), label);
            size.width += if label.width > 0. {
                label.width + GAP
            } else {
                0.
            };
        }
        Tile::of_picture(picture, lane, size)
    }
}

pub(super) fn first_color(brush: &crate::scene::Brush) -> crate::scene::Color {
    match brush {
        crate::scene::Brush::Solid(color) => *color,
        crate::scene::Brush::Linear(gradient) => gradient.stops[0].color,
    }
}

/// The thin line from the first branch to the last.
pub(super) fn draw_thin_line((first, last): (f64, f64), stroke: Option<Stroke>) -> Picture {
    let mut picture = Picture::new(Owner::of_kind("activity-fork"));
    picture.push(Mark::line(
        Point::new(first, 0.),
        Point::new(last, 0.),
        stroke,
    ));
    picture
}

pub(super) const POINT: f64 = 12.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DiamondShape {
    /// Its text is above it.
    Bare,
    /// Six corners; the labels take no room.
    Hexagon,
    /// Six corners, as wide as the label below it needs.
    WideHexagon,
    /// Four corners around the text.
    Square,
}

/// A condition, or the place where its branches meet, with the texts around it.
#[derive(Clone, Debug)]
pub(super) struct Diamond {
    pub shape: DiamondShape,
    pub words: Option<Label>,
    pub paint: Paint,
    pub lane: Option<usize>,
    pub north: Option<Label>,
    pub south: Option<Label>,
    pub west: Option<Label>,
    pub east: Option<Label>,
    pub link: Option<String>,
}

pub(super) fn width_of(label: &Option<Label>) -> f64 {
    label.as_ref().map_or(0., |label| label.width)
}

pub(super) fn height_of(label: &Option<Label>) -> f64 {
    label.as_ref().map_or(0., |label| label.height)
}

impl Diamond {
    pub fn new(shape: DiamondShape, paint: Paint, lane: Option<usize>) -> Self {
        Self {
            shape,
            words: None,
            paint,
            lane,
            north: None,
            south: None,
            west: None,
            east: None,
            link: None,
        }
    }

    /// Without the labels.
    fn measure(&self) -> (f64, f64) {
        const LEAST: f64 = 2. * POINT;
        let words = self
            .words
            .as_ref()
            .filter(|words| words.width != 0. && words.height != 0.);
        match (words, self.shape) {
            (Some(words), DiamondShape::Square) => (words.width + LEAST, words.height + LEAST),
            (Some(words), DiamondShape::Hexagon | DiamondShape::WideHexagon) => {
                (words.width.max(LEAST) + LEAST, words.height.max(LEAST))
            }
            _ => (LEAST, LEAST),
        }
    }

    pub fn size(&self) -> Geometry {
        let (width, height) = self.measure();
        let north = (width_of(&self.north), height_of(&self.north));
        let size = Geometry::centered(width, height);
        match self.shape {
            DiamondShape::Square => size,
            DiamondShape::Hexagon => Geometry {
                height: height + north.1,
                ..size
            },
            DiamondShape::Bare => Geometry {
                height: height + north.1,
                enter: north.1,
                leave: Some(height + north.1),
                ..size
            },
            DiamondShape::WideHexagon => {
                let wide = if north.0 > size.left {
                    size.left + north.0
                } else {
                    width
                };
                Geometry {
                    width: wide,
                    height: height + north.1,
                    ..size
                }
            }
        }
    }

    pub fn into_tile(self) -> Tile {
        let (width, height) = self.measure();
        let kind = if self.words.is_some() {
            "activity-if"
        } else {
            "activity-merge"
        };
        let mut picture = Picture::new(Owner {
            link: self.link.clone(),
            ..Owner::of_kind(kind)
        });
        let top = if self.shape == DiamondShape::Bare {
            height_of(&self.north)
        } else {
            0.
        };
        picture.push(
            draw_polygon(&self.list_corners((width, height)), self.paint.clone())
                .translated(Point::new(0., top)),
        );
        let below = match self.shape {
            DiamondShape::Bare => (1.5 * POINT, top + height),
            _ => (4. + width / 2., height),
        };
        let north = if self.shape == DiamondShape::Bare {
            (below.0, 0.)
        } else {
            below
        };
        let middle = if self.shape == DiamondShape::Square {
            POINT
        } else {
            top + height / 2.
        };
        let lower = if self.shape == DiamondShape::Square {
            5.
        } else {
            0.
        };
        let (west, east) = (
            (width_of(&self.west), height_of(&self.west)),
            height_of(&self.east),
        );
        let words = (width_of(&self.words), height_of(&self.words));
        let labels = [
            (&self.north, north),
            (&self.south, below),
            (
                &self.words,
                ((width - words.0) / 2., (height - words.1) / 2.),
            ),
            (&self.west, (-west.0, middle - west.1)),
            (&self.east, (width, middle - east + lower)),
        ];
        for (label, (x, y)) in labels {
            if let Some(label) = label {
                picture.write(Point::new(x, y), label);
            }
        }
        Tile::of_picture(picture, self.lane, self.size())
    }

    fn list_corners(&self, (width, height): (f64, f64)) -> Vec<(f64, f64)> {
        let middle = height / 2.;
        match self.shape {
            DiamondShape::Bare => vec![
                (POINT, 0.),
                (width, POINT),
                (POINT, height),
                (0., POINT),
                (POINT, 0.),
            ],
            DiamondShape::Square => vec![
                (width / 2., 0.),
                (width, middle),
                (width / 2., height),
                (0., middle),
            ],
            DiamondShape::Hexagon | DiamondShape::WideHexagon => vec![
                (POINT, 0.),
                (width - POINT, 0.),
                (width, middle),
                (width - POINT, height),
                (POINT, height),
                (0., middle),
                (POINT, 0.),
            ],
        }
    }
}
