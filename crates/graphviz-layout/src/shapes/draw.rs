/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! The calls the original makes to gvc/gvrender.c, recorded as values instead of drawn.

use std::f64::consts::PI;
use std::sync::Arc;

use super::ellipse::elliptic_wedge;
use super::geom::{Boxf, Pointf, mid_pointf, pointf};
use super::utils::strtod;
use crate::graph::atof;
use crate::text::TextFont;

/// How the inside of a figure is painted, with the colours of the last "DrawOp::FillColor" or "DrawOp::Gradient".
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Fill {
    #[default]
    None,
    Solid,
    Linear,
    Radial,
}

/// The first two colours of a colour list, for a gradient.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ColorStop {
    pub(crate) start: String,
    pub(crate) stop: String,
    /// Part of the way that the first colour takes, or 0.
    pub(crate) frac: f64,
}

pub(crate) struct ColorSegment {
    pub(crate) color: Option<String>,
    pub(crate) t: f64,
    has_fraction: bool,
}

/// "AEQ0"
pub(crate) fn is_zero(x: f64) -> bool {
    const EPS: f64 = 1E-5;
    x < EPS && x > -EPS
}

/// Splits "red;0.3:blue", and says whether the parts are more than the whole. None for a list with errors.
fn parse_parts(clrs: &str) -> Option<(Vec<ColorSegment>, bool)> {
    let mut is_too_long = false;
    let mut segs: Vec<ColorSegment> = Vec::new();
    let mut left = 1.0;
    let mut skipping = false;
    for text in clrs.split(':') {
        // separators in a row count as one
        if text.is_empty() && skipping {
            continue;
        }
        skipping = text.is_empty() && !segs.is_empty();
        let (color, length) = text.split_once(';').unwrap_or((text, "0"));
        let (mut v, read) = strtod(length.as_bytes());
        if read == 0 || v < 0.0 || v.is_nan() {
            return None;
        }
        let del = v - left;
        if del > 0.0 {
            is_too_long |= !is_zero(del);
            v = left;
        }
        left -= v;
        segs.push(ColorSegment {
            color: (!color.is_empty()).then(|| color.to_owned()),
            t: v,
            has_fraction: v > 0.0,
        });
        if is_zero(left) {
            left = 0.0;
            break;
        }
    }
    if left > 0.0 {
        let open: Vec<_> = segs.iter_mut().filter(|seg| seg.t <= 0.0).collect();
        let delta = left / open.len() as f64;
        if open.is_empty() {
            segs.last_mut()?.t += left;
        } else {
            open.into_iter().for_each(|seg| seg.t = delta);
        }
    }
    let count = segs
        .iter()
        .rposition(|seg| seg.t > 0.0)
        .map_or(0, |i| i + 1);
    segs.truncate(count);
    Some((segs, is_too_long))
}

/// "parseSegs": what is more than the whole is cut off.
pub(crate) fn parse_segs(clrs: &str) -> Option<Vec<ColorSegment>> {
    parse_parts(clrs).map(|(segs, _)| segs)
}

/// "findStopColor": the gradient that a colour list describes, None for a single colour.
pub(crate) fn find_stop_color(colorlist: &str) -> Option<ColorStop> {
    let (segs, _) = parse_parts(colorlist).filter(|&(_, is_too_long)| !is_too_long)?;
    let [first, second, ..] = segs.as_slice() else {
        return None;
    };
    let frac = if first.has_fraction {
        first.t
    } else if second.has_fraction {
        1.0 - second.t
    } else {
        0.0
    };
    Some(ColorStop {
        start: first.color.clone()?,
        stop: second.color.clone().unwrap_or_else(|| "black".to_owned()),
        frac,
    })
}

/// "parse_style": the items of a style attribute, with their arguments in parentheses. None when it has errors.
pub(crate) fn parse_style(s: &str) -> Option<Vec<String>> {
    const FUNLIMIT: usize = 64;
    let is_space = |c: char| c.is_ascii_whitespace() || c == '\x0b';
    let mut items: Vec<String> = Vec::new();
    let mut arguments = 0;
    let mut in_parens = false;
    let mut rest = s;
    loop {
        rest = rest.trim_start_matches(|c| is_space(c) || c == ',');
        let Some(first) = rest.chars().next() else {
            break;
        };
        match first {
            '(' | ')' if in_parens == (first == '(') => return None,
            '(' => {
                in_parens = true;
                arguments = 0;
                rest = &rest[1..];
            }
            ')' => {
                in_parens = false;
                if let Some(item) = items.last_mut().filter(|_| arguments > 0) {
                    item.push(')');
                }
                rest = &rest[1..];
            }
            _ => {
                let end = rest.find(['(', ')', ',']).unwrap_or(rest.len());
                let (token, after) = rest.split_at(end);
                rest = after;
                if !in_parens {
                    if items.len() == FUNLIMIT - 1 {
                        return Some(items);
                    }
                    items.push(token.to_owned());
                } else if let Some(item) = items.last_mut() {
                    item.push(if arguments == 0 { '(' } else { ',' });
                    item.push_str(token);
                    arguments += 1;
                }
            }
        }
    }
    (!in_parens).then_some(items)
}

/// One step of a drawing. Coordinates are points with y upwards. Colours are the texts of the graph.
#[derive(Clone, Debug, PartialEq)]
pub enum DrawOp {
    /// "transparent" for no line.
    PenColor(String),
    FillColor(String),
    Gradient {
        start: String,
        stop: String,
        angle: i32,
        frac: f64,
    },
    PenWidth(f64),
    /// Items of a style attribute, such as "dashed"; empty for a plain solid line.
    Style(Vec<String>),
    Polygon(Vec<Pointf>, Fill),
    Polyline(Vec<Pointf>),
    /// Control points of joined cubic curves.
    Bezier(Vec<Pointf>, Fill),
    Ellipse {
        center: Pointf,
        /// The upper right corner of the box around the ellipse.
        corner: Pointf,
        fill: Fill,
    },
    Text(DrawText),
    /// An image to be fitted into the polygon.
    Image {
        name: String,
        polygon: Vec<Pointf>,
        scale: String,
        position: String,
    },
    /// What follows, up to the matching end, is a link or has a tooltip.
    BeginAnchor(Anchor),
    EndAnchor,
}

impl DrawOp {
    /// Roughly the bytes in memory.
    pub(crate) fn size(&self) -> usize {
        let points = |points: &Vec<Pointf>| points.len() * size_of::<Pointf>();
        size_of::<Self>()
            + match self {
                Self::Polygon(vertices, _)
                | Self::Polyline(vertices)
                | Self::Bezier(vertices, _) => points(vertices),
                Self::Text(text) => text.text.len(),
                _ => 0,
            }
    }
}

/// Where a part of the drawing leads, and the text that explains it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Anchor {
    pub url: Option<String>,
    /// Only one that was given: the original falls back to the label.
    pub tooltip: Option<String>,
    pub target: Option<String>,
}

/// One line of text in one font.
#[derive(Clone, Debug, PartialEq)]
pub struct DrawText {
    /// Origin on the baseline: left end, middle or right end according to "just".
    pub p: Pointf,
    /// b'l', b'n' for centred, or b'r'.
    pub just: u8,
    pub text: String,
    pub font: Arc<TextFont>,
    pub width: f64,
    /// Renderers without a text layout engine move the text up by this.
    pub yoffset_centerline: f64,
}

/// The place of "GVJ_t" in the original.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drawing {
    pub ops: Vec<DrawOp>,
}

impl Drawing {
    pub(crate) fn set_pencolor(&mut self, color: &str) {
        self.ops.push(DrawOp::PenColor(color.to_owned()));
    }

    pub(crate) fn set_fillcolor(&mut self, color: &str) {
        self.ops.push(DrawOp::FillColor(color.to_owned()));
    }

    pub(crate) fn set_gradient(&mut self, stop: &ColorStop, angle: i32) {
        self.ops.push(DrawOp::Gradient {
            start: stop.start.clone(),
            stop: stop.stop.clone(),
            angle,
            frac: stop.frac,
        });
    }

    pub(crate) fn usershape(&mut self, name: &str, a: &[Pointf], scale: &str, position: &str) {
        if name.is_empty() {
            return;
        }
        self.ops.push(DrawOp::Image {
            name: name.to_owned(),
            polygon: a.to_vec(),
            scale: scale.to_owned(),
            position: position.to_owned(),
        });
    }

    pub(crate) fn set_penwidth(&mut self, penwidth: f64) {
        self.ops.push(DrawOp::PenWidth(penwidth));
    }

    pub(crate) fn set_style(&mut self, style: Vec<String>) {
        self.ops.push(DrawOp::Style(style));
    }

    /// "job->gvc->defaultlinestyle"
    pub(crate) fn set_default_style(&mut self) {
        self.set_style(Vec::new());
    }

    pub(crate) fn polygon(&mut self, points: &[Pointf], filled: Fill) {
        self.ops.push(DrawOp::Polygon(points.to_vec(), filled));
    }

    pub(crate) fn draw_box(&mut self, b: Boxf, filled: Fill) {
        let points = [b.ll, pointf(b.ll.x, b.ur.y), b.ur, pointf(b.ur.x, b.ll.y)];
        self.polygon(&points, filled);
    }

    pub(crate) fn polyline(&mut self, points: &[Pointf]) {
        self.ops.push(DrawOp::Polyline(points.to_vec()));
    }

    pub(crate) fn beziercurve(&mut self, points: &[Pointf], filled: Fill) {
        self.ops.push(DrawOp::Bezier(points.to_vec(), filled));
    }

    pub(crate) fn ellipse(&mut self, pf: [Pointf; 2], fill: Fill) {
        self.ops.push(DrawOp::Ellipse {
            center: mid_pointf(pf[0], pf[1]),
            corner: pf[1],
            fill,
        });
    }

    /// "job->obj->penwidth"
    pub(crate) fn penwidth(&self) -> f64 {
        const NORMAL: f64 = 1.0;
        const BOLD: f64 = 2.0;
        let width_of = |op: &DrawOp| match op {
            DrawOp::PenWidth(width) => Some(*width),
            DrawOp::Style(items) if items.is_empty() => Some(NORMAL),
            DrawOp::Style(items) => {
                items
                    .iter()
                    .rev()
                    .find_map(|item| match item.split_once('(') {
                        Some(("setlinewidth", width)) => Some(atof(width)),
                        None if item == "bold" => Some(BOLD),
                        _ => None,
                    })
            }
            _ => None,
        };
        self.ops.iter().rev().find_map(width_of).unwrap_or(NORMAL)
    }

    /// Draws with a line that is not wider than "THIN_LINE".
    fn draw_thin(&mut self, draw: impl FnOnce(&mut Self)) {
        const THIN_LINE: f64 = 0.5;
        let penwidth = self.penwidth();
        if penwidth > THIN_LINE {
            self.set_penwidth(THIN_LINE);
        }
        draw(self);
        if penwidth > THIN_LINE {
            self.set_penwidth(penwidth);
        }
    }

    /// "stripedBox": fills the box with vertical stripes in the colours of the list, from its first corner.
    pub(crate) fn stripes(&mut self, af: [Pointf; 4], colors: &str) {
        let Some(segs) = parse_segs(colors) else {
            return;
        };
        let mut pts = af;
        let lastx = pts[1].x;
        let xdelta = pts[1].x - pts[0].x;
        self.draw_thin(|job| {
            for (i, seg) in segs.iter().enumerate() {
                let Some(color) = &seg.color else {
                    break;
                };
                if seg.t <= 0.0 {
                    continue;
                }
                job.set_fillcolor(color);
                let end = if i + 1 == segs.len() {
                    lastx
                } else {
                    pts[0].x + xdelta * seg.t
                };
                pts[1].x = end;
                pts[2].x = end;
                job.polygon(&pts, Fill::Solid);
                pts[0].x = end;
                pts[3].x = end;
            }
        });
    }

    /// "wedgedEllipse": fills the ellipse with wedges in the colours of the list.
    pub(crate) fn wedges(&mut self, pf: [Pointf; 2], colors: &str) {
        let Some(segs) = parse_segs(colors) else {
            return;
        };
        let ctr = mid_pointf(pf[0], pf[1]);
        let semi = (pf[1].x - ctr.x, pf[1].y - ctr.y);
        self.draw_thin(|job| {
            let mut angle0 = 0.0;
            for (i, seg) in segs.iter().enumerate() {
                let Some(color) = &seg.color else {
                    break;
                };
                if seg.t <= 0.0 {
                    continue;
                }
                job.set_fillcolor(color);
                let angle1 = if i + 1 == segs.len() {
                    2.0 * PI
                } else {
                    angle0 + 2.0 * PI * seg.t
                };
                job.beziercurve(&elliptic_wedge(ctr, semi, (angle0, angle1)), Fill::Solid);
                angle0 = angle1;
            }
        });
    }

    pub(crate) fn textspan(&mut self, text: DrawText) {
        if text.text.is_empty() {
            return;
        }
        self.ops.push(DrawOp::Text(text));
    }
}
