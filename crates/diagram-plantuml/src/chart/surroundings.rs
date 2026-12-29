//! The legend and the annotations of a chart.
//! Translated from PlantUML MIT chart/ChartRenderer. Copyright 2009-2024 Arnaud Roques.
use super::{
    AXIS_SPACE, MARGIN, Plot,
    build::{Annotation, Chart, Series, Spot},
    center, find_style, line_of, rule,
    series::{draw_marker, marker_of, paint_of},
    set_words,
    syntax::{Kind, Pointer, Side},
};
use crate::{
    RenderError,
    kit::draw::{Sketch, Words, area, draw_box, draw_polygon},
    scene::{Brush, Stroke, Style as Look},
    sketch::{Element, Point, Shape},
    style::Alignment,
};

const LEGEND_MARGIN: f64 = 10.;
const SYMBOL: f64 = 12.;
/// Between a symbol and its name, and between two series.
const NAME_GAP: f64 = 5.;
const ITEM_GAP: f64 = 15.;
/// From an annotated point to the words with an arrow.
const POINTER: f64 = 40.;
/// Between an arrow and what it joins.
const POINTER_GAP: f64 = 5.;

/// The names of the series, if they are shown, and the room they take.
pub(super) struct Legend {
    side: Option<Side>,
    names: Vec<Words>,
    width: f64,
    height: f64,
}

impl Legend {
    /// `calculateLegendDimension`.
    pub fn measure(sketch: &mut Sketch<'_, '_>, chart: &Chart) -> Result<Self, RenderError> {
        let side = chart.legend.filter(|_| !chart.series.is_empty());
        let style = find_style(sketch, &["legend"], &[]);
        let series = chart.series.iter().filter(|_| side.is_some());
        let names = series.map(|series| set_words(sketch, &series.name, (&style, Alignment::Left)));
        let names = names.collect::<Result<Vec<_>, _>>()?;
        let is_column = matches!(side, Some(Side::Left | Side::Right));
        let largest = |size: fn(&Words) -> f64| names.iter().map(size).fold(0., f64::max);
        let (width, height) = if is_column {
            let height = names.iter().map(|name| name.height + ITEM_GAP).sum();
            let width = largest(|name| name.width) + SYMBOL + NAME_GAP + LEGEND_MARGIN * 2.;
            (width, height)
        } else {
            let width = names
                .iter()
                .map(|name| name.width + SYMBOL + NAME_GAP + ITEM_GAP)
                .sum();
            (width, largest(|name| name.height) + LEGEND_MARGIN * 2.)
        };
        Ok(Self {
            side,
            names,
            width,
            height,
        })
    }

    /// How much wider and higher it makes the chart.
    pub fn find_room(&self) -> (f64, f64) {
        match self.side {
            None => (0., 0.),
            Some(Side::Left | Side::Right) => (self.width + LEGEND_MARGIN, 0.),
            Some(Side::Top | Side::Bottom) => (0., self.height + LEGEND_MARGIN),
        }
    }

    /// How far it moves the plot to the right and down.
    pub fn find_shift(&self) -> (f64, f64) {
        match self.side {
            Some(Side::Left | Side::Top) => self.find_room(),
            _ => (0., 0.),
        }
    }

    fn find_start(&self, plot: &Plot<'_>) -> Option<Point> {
        let second = plot.chart.second().map_or(0., |_| AXIS_SPACE);
        let corner = plot.area;
        Some(match self.side? {
            Side::Left => Point::new(MARGIN, corner.y),
            Side::Right => Point::new(corner.x + corner.width + second + LEGEND_MARGIN, corner.y),
            Side::Top => Point::new(corner.x, MARGIN),
            Side::Bottom => Point::new(corner.x, plot.bottom() + AXIS_SPACE + LEGEND_MARGIN),
        })
    }
}

pub(super) fn draw_legend(
    sketch: &mut Sketch<'_, '_>,
    (plot, legend): (&Plot<'_>, &Legend),
) -> Result<(), RenderError> {
    let Some(mut at) = legend.find_start(plot) else {
        return Ok(());
    };
    let is_column = matches!(legend.side, Some(Side::Left | Side::Right));
    for (series, name) in plot.chart.series.iter().zip(&legend.names) {
        let symbol = draw_symbol(sketch, series, at);
        let words = name.at(Point::new(at.x + SYMBOL + NAME_GAP, at.y));
        sketch.add_element(Element {
            name: series.name.clone(),
            shapes: vec![symbol, words],
            ..Element::new("", "chart-legend")
        })?;
        at = match is_column {
            true => Point::new(at.x, at.y + name.height + ITEM_GAP),
            false => Point::new(at.x + SYMBOL + NAME_GAP + name.width + ITEM_GAP, at.y),
        };
    }
    Ok(())
}

fn draw_symbol(sketch: &Sketch<'_, '_>, series: &Series, at: Point) -> Shape {
    let paint = paint_of(sketch, series);
    let middle = Point::new(at.x + SYMBOL / 2., at.y + SYMBOL / 2.);
    match series.kind {
        Kind::Bar | Kind::Area => draw_box(area(at.x, at.y, SYMBOL, SYMBOL), 0., fill(paint)),
        Kind::Line => rule(
            &Stroke::solid(paint, 2.),
            (at.x, middle.y),
            (at.x + SYMBOL, middle.y),
        ),
        Kind::Scatter => draw_marker(marker_of(sketch, series), (middle, SYMBOL * 0.7), &paint),
    }
}

/// Inside and outline in the same colour.
pub(super) fn fill(paint: Brush) -> Look {
    let stroke = Stroke::solid(paint.clone(), 1.);
    Look::filled(paint).with_stroke(stroke)
}

pub(super) fn draw_annotations(
    sketch: &mut Sketch<'_, '_>,
    plot: &Plot<'_>,
) -> Result<(), RenderError> {
    for annotation in &plot.chart.annotations {
        if let Some(at) = find_place(plot, annotation) {
            draw_annotation(sketch, annotation, (at, plot.area.y))?;
        }
    }
    Ok(())
}

/// The annotated point; `None` for a category that does not exist. PlantUML measures numbers along the axis of the
/// values, whichever way they go.
fn find_place(plot: &Plot<'_>, annotation: &Annotation) -> Option<Point> {
    let axis = plot.values();
    let index = match &annotation.place {
        Spot::Category(name) => {
            let mut categories = plot.chart.categories().iter();
            Ok(categories.position(|category| category == name)?)
        }
        Spot::Number(value) => Err(*value),
    };
    Some(match (index, plot.is_lying()) {
        (Ok(index), true) => Point::new(plot.x(axis, annotation.value), plot.lying_middle(index)),
        (Err(value), true) => Point::new(plot.x(axis, annotation.value), plot.y(axis, value)),
        (Ok(index), false) => Point::new(plot.middle(index), plot.y(axis, annotation.value)),
        (Err(value), false) => Point::new(plot.x(axis, value), plot.y(axis, annotation.value)),
    })
}

fn draw_annotation(
    sketch: &mut Sketch<'_, '_>,
    annotation: &Annotation,
    (at, top): (Point, f64),
) -> Result<(), RenderError> {
    let style = find_style(sketch, &["annotation"], &[]);
    let words = set_words(sketch, &annotation.text, (&style, Alignment::Left))?;
    let shapes = match annotation.pointer {
        Pointer::None => vec![center(&words, at.x, at.y - words.height - 5.)],
        Pointer::Arrow => {
            let has_room_above = at.y - top > words.height + POINTER;
            let (up, words_top) = match has_room_above {
                true => (-1., at.y - words.height - POINTER),
                false => (1., at.y + POINTER),
            };
            let point = |x: f64, away: f64| Point::new(at.x + x, at.y + up * away);
            let start = at.y + up * (POINTER - POINTER_GAP);
            let line = rule(
                &line_of(&style),
                (at.x, start),
                (at.x, at.y + up * POINTER_GAP),
            );
            let head = [point(0., 5.), point(-5., 13.), point(5., 13.)];
            let head = draw_polygon(&head, fill(style.line_color.into()));
            vec![center(&words, at.x, words_top), line, head]
        }
    };
    sketch.add_element(Element {
        name: annotation.text.clone(),
        shapes,
        ..Element::new("", "chart-annotation")
    })
}
