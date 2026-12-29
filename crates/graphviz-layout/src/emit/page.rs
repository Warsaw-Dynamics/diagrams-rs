/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, common/emit.c: size, margins, scale and turning of the page.

use crate::graph::{Gv, strtod};
use crate::model::*;
use crate::shapes::geom::pointf;

/// The page and how the drawing lies on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Page {
    pub width: i32,
    pub height: i32,
    pub scale: f64,
    /// Whether the drawing is turned by 90 degrees counterclockwise.
    pub is_landscape: bool,
    /// Added to a point before it is turned and scaled.
    pub translation: Pointf,
    /// The part of the drawing that the page shows.
    pub(super) clip: Boxf,
}

const POINTS_PER_INCH: f64 = 72.0;
const DEFAULT_PAD: f64 = 4.0;

/// Numbers with commas between, as `sscanf` reads "%lf,%lf"; also gives the rest behind them.
fn scan_list(text: &str, most: usize) -> (Vec<f64>, &str) {
    let mut numbers = Vec::new();
    let mut rest = text;
    while numbers.len() < most {
        let (value, length) = strtod(rest);
        if length == 0 {
            break;
        }
        numbers.push(value);
        rest = rest.get(length..).unwrap_or_default();
        let Some(next) = rest.strip_prefix(',') else {
            break;
        };
        rest = next;
    }
    (numbers, rest)
}

fn scan_inches(gv: &Gv, g: GraphId, name: &str) -> Option<Pointf> {
    let (numbers, _) = scan_list(gv.agget(g, name)?.as_str(), 2);
    let x = numbers.first()? * POINTS_PER_INCH;
    Some(pointf(x, numbers.get(1).map_or(x, |y| y * POINTS_PER_INCH)))
}

fn exchange(p: Pointf) -> Pointf {
    pointf(p.y, p.x)
}

/// `init_job_viewport`
struct Viewport {
    view: Pointf,
    zoom: f64,
    focus: Pointf,
}

impl Viewport {
    fn new(gv: &Gv, g: GraphId, pad: Pointf) -> Self {
        let info = &gv[g];
        let (ll, ur) = (info.bb.ll, info.bb.ur);
        let mut sz = (ur + pad) - (ll - pad);
        let mut zoom = 1.0;
        if let Some(drawing) = &info.drawing
            && drawing.size.x > 0.001
            && drawing.size.y > 0.001
        {
            let size = drawing.size;
            if sz.x <= 0.001 {
                sz.x = size.x;
            }
            if sz.y <= 0.001 {
                sz.y = size.y;
            }
            if size.x < sz.x || size.y < sz.y || (drawing.filled && size.x > sz.x && size.y > sz.y)
            {
                zoom = fmin(size.x / sz.x, size.y / sz.y);
            }
        }
        let sum = ll + ur;
        let natural = Self {
            view: pointf(zoom * sz.x, zoom * sz.y),
            zoom,
            focus: pointf(0.5 * sum.x, 0.5 * sum.y),
        };
        match gv.agget(g, "viewport") {
            Some(text) => natural.overridden(gv, g, text.as_str()),
            None => natural,
        }
    }

    fn overridden(mut self, gv: &Gv, g: GraphId, text: &str) -> Self {
        let (numbers, rest) = scan_list(text, 5);
        for (place, &number) in [&mut self.view.x, &mut self.view.y, &mut self.zoom]
            .into_iter()
            .zip(&numbers)
        {
            *place = number;
        }
        match numbers[..] {
            [_, _, _, x] => self.focus.x = x,
            [_, _, _, x, y] => self.focus = pointf(x, y),
            _ => {}
        }
        if numbers.len() == 3 {
            let quoted = rest
                .strip_prefix('\'')
                .and_then(|rest| rest.split('\'').next());
            let name = quoted.unwrap_or(rest);
            if let Some(n) = gv.agfindnode(gv.agroot(g), name) {
                self.focus = gv[n].coord;
            }
        }
        self
    }
}

/// "job->dpi" of SVG
pub(super) fn output_dpi(gv: &Gv, g: GraphId) -> f64 {
    let drawing = gv[g].drawing.as_deref();
    drawing
        .map(|drawing| drawing.dpi)
        .filter(|&dpi| dpi > 0.0)
        .unwrap_or(POINTS_PER_INCH)
}

impl Page {
    /// For a renderer like that of SVG: no margins of its own, one page.
    pub(crate) fn new(gv: &Gv, g: GraphId) -> Self {
        let pad = scan_inches(gv, g, "pad").unwrap_or(pointf(DEFAULT_PAD, DEFAULT_PAD));
        let margin = scan_inches(gv, g, "margin").unwrap_or_default();
        let Viewport { view, zoom, focus } = Viewport::new(gv, g, pad);
        let drawing = gv[g].drawing.as_deref();
        let is_landscape = drawing.is_some_and(|drawing| drawing.landscape);
        let dpi = output_dpi(gv, g);

        let turned = |p: Pointf| if is_landscape { exchange(p) } else { p };
        // in page orientation
        let page_size = pointf(fmax(0.0, turned(view).x), fmax(0.0, turned(view).y));
        let extent =
            |size: f64, margin: f64| round_int((size + 2.0 * margin) * dpi / POINTS_PER_INCH);
        // "canvasBox.LL": exchanged to graph orientation and back
        let canvas = margin;
        let half = pointf(view.x / zoom * 0.5, view.y / zoom * 0.5);
        let ll = pointf(focus.x - half.x, focus.y - half.y);
        let clip = Boxf {
            ll,
            ur: pointf(ll.x + view.x / zoom, ll.y + view.y / zoom),
        };
        let translation = if is_landscape {
            pointf(-clip.ur.x - canvas.x / zoom, -clip.ur.y - canvas.y / zoom)
        } else {
            pointf(-clip.ll.x + canvas.x / zoom, -clip.ur.y - canvas.y / zoom)
        };
        Self {
            width: extent(page_size.x, margin.x),
            height: extent(page_size.y, margin.y),
            scale: zoom * dpi / POINTS_PER_INCH,
            is_landscape,
            translation,
            clip,
        }
    }

    /// The place on the page, whose y axis points down.
    pub fn place(&self, p: Pointf) -> Pointf {
        let (x, y) = (p.x + self.translation.x, -p.y - self.translation.y);
        let (x, y) = if self.is_landscape { (y, -x) } else { (x, y) };
        pointf(x * self.scale, y * self.scale)
    }
}
