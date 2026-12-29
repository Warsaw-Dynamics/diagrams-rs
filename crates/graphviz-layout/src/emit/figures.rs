/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, gvc/gvrender.c, common/utils.c, plugin/core/gvrender_core_svg.c: the pens and
//! colours of each figure.

use crate::graph::atof;
use crate::label::ImageSizes;
use crate::label::usershape::place_image;
use crate::model::{Boxf, Pointf};
use crate::shapes::draw::{Anchor, DrawOp, DrawText, Fill};
use crate::shapes::geom::pointf;

/// One step of a picture. Coordinates are points with y upwards, before [`super::Page::place`]. Colours are the texts of
/// the graph; "transparent" is one of them.
#[derive(Clone, Debug, PartialEq)]
pub enum Figure {
    Polygon(Vec<Pointf>, Paint),
    Polyline(Vec<Pointf>, Paint),
    /// Joined cubic curves: a start, then three points for each curve.
    Curves(Vec<Pointf>, Paint),
    Ellipse {
        center: Pointf,
        radii: Pointf,
        paint: Paint,
    },
    Text {
        text: DrawText,
        color: String,
    },
    /// An image to be drawn as large as it fits into the area.
    Image {
        name: String,
        area: Boxf,
    },
    /// What follows, up to the matching end, is a link or has a tooltip.
    BeginAnchor(Anchor),
    EndAnchor,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Paint {
    pub fill: Option<Ink>,
    pub line: Line,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub color: String,
    pub width: f64,
    pub dash: Dash,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Dash {
    #[default]
    Solid,
    Dashed,
    Dotted,
}

impl Dash {
    /// Lengths of dashes and gaps, whatever the width of the line.
    pub fn pattern(self) -> &'static [f64] {
        match self {
            Self::Solid => &[],
            Self::Dashed => &[5.0, 2.0],
            Self::Dotted => &[1.0, 5.0],
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Ink {
    Solid(String),
    Linear {
        colors: [String; 2],
        /// Where the colours are pure, from 0 to 1 on the way between the ends.
        offsets: [f64; 2],
        ends: [Pointf; 2],
    },
    /// Around the middle of the box of the figure, with a radius of 0.75 of the size of the box.
    Radial {
        colors: [String; 2],
        /// The place of the first colour, in parts of the box from its upper left corner.
        focus: Pointf,
    },
}

/// What decides where images go.
pub(super) struct ImagePlaces<'a> {
    pub(super) sizes: &'a dyn ImageSizes,
    /// "job->dpi"
    pub(super) dpi: f64,
}

/// The parts of `obj_state_t` for the pen.
#[derive(Clone, Debug)]
pub(super) struct Pen {
    color: String,
    width: f64,
    /// None is `PEN_NONE`: nothing is drawn at all.
    dash: Option<Dash>,
    fill: String,
    stop: String,
    angle: i32,
    frac: f64,
}

impl Default for Pen {
    fn default() -> Self {
        Self {
            color: "black".to_owned(),
            width: 1.0,
            dash: Some(Dash::Solid),
            fill: "lightgrey".to_owned(),
            stop: "black".to_owned(),
            angle: 0,
            frac: 0.0,
        }
    }
}

/// Of a colour list only the first counts.
fn first_color(name: &str) -> String {
    name.split(':').next().unwrap_or_default().to_owned()
}

impl Pen {
    /// The figures that the steps draw; the pen is then as they leave it.
    pub(super) fn draw(&mut self, ops: Vec<DrawOp>, images: &ImagePlaces) -> Vec<Figure> {
        ops.into_iter()
            .filter_map(|op| self.step(op, images))
            .collect()
    }

    fn step(&mut self, op: DrawOp, images: &ImagePlaces) -> Option<Figure> {
        match op {
            DrawOp::PenColor(color) => self.color = first_color(&color),
            DrawOp::FillColor(color) => self.fill = first_color(&color),
            DrawOp::Gradient {
                start: _,
                stop,
                angle,
                frac,
            } => {
                self.stop = stop;
                self.angle = angle;
                self.frac = frac;
            }
            DrawOp::PenWidth(width) => self.width = width,
            DrawOp::Style(items) => self.set_style(&items),
            DrawOp::BeginAnchor(anchor) => return Some(Figure::BeginAnchor(anchor)),
            DrawOp::EndAnchor => return Some(Figure::EndAnchor),
            DrawOp::Image {
                name,
                polygon,
                scale,
                position,
            } => {
                let info = images.sizes.image_info(&name)?;
                let area = place_image(info, images.dpi, &polygon, (&scale, &position))?;
                return Some(Figure::Image { name, area });
            }
            DrawOp::Text(text) => {
                self.dash?;
                return Some(Figure::Text {
                    text,
                    color: self.color.clone(),
                });
            }
            DrawOp::Polygon(points, fill) => {
                let paint = self.paint(&points, fill)?;
                return Some(Figure::Polygon(points, paint));
            }
            DrawOp::Polyline(points) => {
                let paint = self.paint(&points, Fill::None)?;
                return Some(Figure::Polyline(points, paint));
            }
            DrawOp::Bezier(points, fill) => {
                let paint = self.paint(&points, fill)?;
                return Some(Figure::Curves(points, paint));
            }
            DrawOp::Ellipse {
                center,
                corner,
                fill,
            } => {
                let radii = pointf(corner.x - center.x, corner.y - center.y);
                let opposite = pointf(center.x - radii.x, center.y - radii.y);
                let paint = self.paint(
                    &[opposite, pointf(center.x + radii.x, center.y + radii.y)],
                    fill,
                )?;
                return Some(Figure::Ellipse {
                    center,
                    radii,
                    paint,
                });
            }
        }
        None
    }

    /// `gvrender_set_style`
    fn set_style(&mut self, items: &[String]) {
        if items.is_empty() {
            // "defaultlinestyle"
            self.dash = Some(Dash::Solid);
            self.width = 1.0;
        }
        for item in items {
            match item.as_str() {
                "solid" => self.dash = Some(Dash::Solid),
                "dashed" => self.dash = Some(Dash::Dashed),
                "dotted" => self.dash = Some(Dash::Dotted),
                "invis" | "invisible" => self.dash = None,
                "bold" => self.width = 2.0,
                _ => {
                    if let Some(("setlinewidth", width)) = item.split_once('(') {
                        self.width = atof(width);
                    }
                }
            }
        }
    }

    fn paint(&self, points: &[Pointf], fill: Fill) -> Option<Paint> {
        let line = Line {
            color: self.color.clone(),
            width: self.width,
            dash: self.dash?,
        };
        let colors = || [self.fill.clone(), self.stop.clone()];
        let angle = f64::from(self.angle).to_radians();
        let fill = match fill {
            Fill::None => None,
            Fill::Solid => Some(Ink::Solid(self.fill.clone())),
            Fill::Linear => Some(Ink::Linear {
                colors: colors(),
                offsets: if self.frac > 0.0 {
                    [self.frac - 0.001, self.frac]
                } else {
                    [0.0, 1.0]
                },
                ends: gradient_ends(points, angle),
            }),
            Fill::Radial => Some(Ink::Radial {
                colors: colors(),
                focus: match self.angle {
                    0 => pointf(0.5, 0.5),
                    _ => pointf(
                        (50.0 * (1.0 + angle.cos())).round() / 100.0,
                        (50.0 * (1.0 - angle.sin())).round() / 100.0,
                    ),
                },
            }),
        };
        Some(Paint { fill, line })
    }
}

/// `get_gradient_points`
fn gradient_ends(points: &[Pointf], angle: f64) -> [Pointf; 2] {
    let Some(&first) = points.first() else {
        return [Pointf::default(); 2];
    };
    let mut bb = super::Boxf {
        ll: first,
        ur: first,
    };
    points.iter().for_each(|&p| super::expand(&mut bb, p));
    let (min, max) = (bb.ll, bb.ur);
    let center = pointf(min.x + (max.x - min.x) / 2.0, min.y + (max.y - min.y) / 2.0);
    let (x, y) = (
        (max.x - center.x) * angle.cos(),
        (max.y - center.y) * angle.sin(),
    );
    [
        pointf(center.x - x, center.y - y),
        pointf(center.x + x, center.y + y),
    ]
}
