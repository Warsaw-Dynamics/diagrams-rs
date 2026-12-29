//! The bars, lines, areas and points of a chart.
//! Translated from PlantUML MIT chart/ChartRenderer, chart/BarRenderer, chart/LineRenderer, chart/AreaRenderer and
//! chart/ScatterRenderer. Copyright 2009-2024 Arnaud Roques.
use super::{
    Plot,
    build::{Labels, Series},
    center, find_style, format_number, rule, set_words, small_style,
    surroundings::fill,
    syntax::{Data, Grouping, Kind},
};
use crate::{
    RenderError,
    kit::draw::{Sketch, Words, area, draw_box, draw_ellipse, draw_polygon},
    scene::{Brush, Stroke, Style as Look},
    sketch::{Element, Point, Rect, Shape},
    style::{Alignment, Color, Style, setting::MarkerShape},
};

/// How much of its category a single bar and a group of bars fill.
const BAR_SHARE: f64 = 0.6;
const GROUP_SHARE: f64 = 0.8;
const LINE_WIDTH: f64 = 2.;
const MARKER_SIZE: f64 = 8.;
/// Between a bar and its value; the words themselves end a little higher.
const LABEL_GAP: f64 = 5.;
const LABEL_LIFT: f64 = 2.;
/// Between a point and its value.
const POINT_GAP: f64 = 8.;

pub(super) fn draw(sketch: &mut Sketch<'_, '_>, plot: &Plot<'_>) -> Result<(), RenderError> {
    draw_bars(sketch, plot)?;
    for series in &plot.chart.series {
        match series.kind {
            Kind::Line => draw_course(sketch, plot, series)?,
            Kind::Scatter => draw_points(sketch, plot, series)?,
            Kind::Bar | Kind::Area => {}
        }
    }
    draw_areas(sketch, plot)
}

/// The colour of a series, for its shapes and the legend.
pub(super) fn paint_of(sketch: &Sketch<'_, '_>, series: &Series) -> Brush {
    let own = series.color.as_deref().and_then(|name| sketch.brush(name));
    let style = style_of(sketch, series);
    let marker = style.marks.color.map(Brush::from);
    match series.kind {
        Kind::Scatter => marker.or(own).unwrap_or(style.line_color.into()),
        Kind::Line => own.unwrap_or(style.line_color.into()),
        Kind::Bar | Kind::Area => own.unwrap_or(style.background),
    }
}

fn style_of(sketch: &Sketch<'_, '_>, series: &Series) -> Style {
    let name = match series.kind {
        Kind::Bar => "bar",
        Kind::Line => "line",
        Kind::Area => "area",
        Kind::Scatter => "scatter",
    };
    find_style(sketch, &[name], &series.stereotypes)
}

/// The values of `series` that have a category.
fn values_of<'s>(plot: &Plot<'_>, series: &'s Series) -> &'s [f64] {
    match &series.data {
        Data::Values(values) => &values[..values.len().min(plot.chart.categories().len())],
        Data::Points(_) => &[],
    }
}

/// Several bars of a category stand upright even in a lying chart.
fn draw_bars(sketch: &mut Sketch<'_, '_>, plot: &Plot<'_>) -> Result<(), RenderError> {
    let bars = plot.chart.series.iter();
    let bars: Vec<_> = bars.filter(|series| series.kind == Kind::Bar).collect();
    match bars[..] {
        [] => Ok(()),
        [only] if plot.is_lying() => draw_lying_bars(sketch, plot, only),
        _ => draw_upright_bars(sketch, plot, &bars),
    }
}

/// `BarRenderer.drawHorizontal`.
fn draw_lying_bars(
    sketch: &mut Sketch<'_, '_>,
    plot: &Plot<'_>,
    series: &Series,
) -> Result<(), RenderError> {
    let style = style_of(sketch, series);
    let look = outline(&style, paint_of(sketch, series));
    let share = find_share(&style);
    let height = plot.category_height() * share;
    for (category, value) in values_of(plot, series).iter().enumerate() {
        let top = plot.lying_middle(category) - height / 2.;
        let width = (plot.x(plot.values(), *value) - plot.area.x).abs();
        let bar = area(plot.area.x, top, width, height);
        let label = set_value(sketch, (series, *value), Alignment::Left)?;
        let label = label.map(|words| {
            words.at(Point::new(
                bar.x + width + LABEL_GAP,
                top + height / 2. - words.height / 2.,
            ))
        });
        add(
            sketch,
            ("chart-bar", series),
            paint_bar(bar, &look).into_iter().chain(label),
        )?;
    }
    Ok(())
}

/// Where the bars of a category stand.
struct Bars<'p, 'c> {
    plot: &'p Plot<'c>,
    grouping: Grouping,
    /// How far the first bar is from the left of its category.
    first: f64,
    width: f64,
    zero: f64,
}

impl<'p, 'c> Bars<'p, 'c> {
    fn new(plot: &'p Plot<'c>, (count, style): (usize, &Style), axis: &super::Axis) -> Self {
        let category = plot.category_width();
        let zero = plot.y(axis, 0.);
        let grouping = plot.chart.grouping;
        let is_group = count > 1 && grouping == Grouping::Grouped;
        let (all, width) = match is_group {
            true => (
                category * GROUP_SHARE,
                category * GROUP_SHARE / count as f64,
            ),
            false => (category * find_share(style), category * find_share(style)),
        };
        Self {
            plot,
            grouping: if count > 1 {
                grouping
            } else {
                Grouping::Grouped
            },
            first: (category - all) / 2.,
            width,
            zero: match count > 1 && grouping == Grouping::Stacked {
                true => zero,
                false => zero.clamp(plot.area.y, plot.bottom()),
            },
        }
    }

    /// The bar of the value whose end is at `end`, on the `(positive, negative)` ends of the stack so far.
    fn place(
        &self,
        (category, index): (usize, usize),
        (value, end): (f64, f64),
        stack: &mut (f64, f64),
    ) -> Rect {
        let start = self.plot.area.x + category as f64 * self.plot.category_width() + self.first;
        let is_below = value < 0.;
        let height = if is_below {
            end - self.zero
        } else {
            self.zero - end
        };
        if self.grouping == Grouping::Grouped {
            let top = if is_below { self.zero } else { end };
            return area(start + index as f64 * self.width, top, self.width, height);
        }
        let top = if is_below { stack.1 } else { stack.0 - height };
        match is_below {
            true => stack.1 += height,
            false => stack.0 = top,
        }
        area(start, top, self.width, height)
    }
}

/// `BarRenderer.drawVertical`, `drawGrouped` and `drawStacked`.
fn draw_upright_bars(
    sketch: &mut Sketch<'_, '_>,
    plot: &Plot<'_>,
    series: &[&Series],
) -> Result<(), RenderError> {
    let axis = plot.axis_of(series[0]);
    // The outline of one series is its own; several share theirs.
    let style = match series {
        [only] => style_of(sketch, only),
        _ => find_style(sketch, &["bar"], &[]),
    };
    let looks: Vec<_> = series
        .iter()
        .map(|series| outline(&style, paint_of(sketch, series)))
        .collect();
    let bars = Bars::new(plot, (series.len(), &style), axis);
    for category in 0..plot.chart.categories().len() {
        sketch.context.budget.charge(series.len())?;
        let mut stack = (bars.zero, bars.zero);
        for (index, (series, look)) in series.iter().zip(&looks).enumerate() {
            let Some(value) = values_of(plot, series).get(category) else {
                continue;
            };
            let bar = bars.place(
                (category, index),
                (*value, plot.y(axis, *value)),
                &mut stack,
            );
            let label = label_bar(sketch, (series, *value), bar)?;
            add(
                sketch,
                ("chart-bar", series),
                paint_bar(bar, look).into_iter().chain(label),
            )?;
        }
    }
    Ok(())
}

/// The width of a bar as a part of its category.
fn find_share(style: &Style) -> f64 {
    let share = style
        .marks
        .bar_width
        .filter(|share| *share > 0. && *share <= 1.);
    share.unwrap_or(BAR_SHARE)
}

fn outline(style: &Style, paint: Brush) -> Look {
    Look::filled(paint).with_stroke(Stroke::solid(style.line_color, style.line_thickness))
}

/// Nothing for a bar without a size, or one that ends below the axis.
fn paint_bar(bar: Rect, look: &Look) -> Option<Shape> {
    (bar.width > 0. && bar.height > 0.).then(|| draw_box(bar, 0., look.clone()))
}

fn label_bar(
    sketch: &mut Sketch<'_, '_>,
    (series, value): (&Series, f64),
    bar: Rect,
) -> Result<Option<Shape>, RenderError> {
    let words = set_value(sketch, (series, value), Alignment::Center)?;
    let y = if value < 0. {
        bar.y + bar.height + LABEL_GAP
    } else {
        bar.y - LABEL_GAP
    };
    Ok(words.map(|words| lift(&words, bar.x + bar.width / 2., y)))
}

/// `drawLabel`: `words` over `(x, y)`.
fn lift(words: &Words, x: f64, y: f64) -> Shape {
    center(words, x, y - words.height - LABEL_LIFT)
}

/// The value in words, if `series` shows them.
fn set_value(
    sketch: &mut Sketch<'_, '_>,
    (series, value): (&Series, f64),
    side: Alignment,
) -> Result<Option<Words>, RenderError> {
    if series.labels == Labels::Hidden {
        return Ok(None);
    }
    let whole = find_style(sketch, &[], &[]);
    let style = small_style(&whole, Color(0), 700);
    set_words(sketch, &format_number(value, 2), (&style, side)).map(Some)
}

/// Where the values of a line or a scatter are, with the values.
fn locate(plot: &Plot<'_>, series: &Series) -> Vec<(Point, f64)> {
    let axis = plot.axis_of(series);
    let base = &plot.chart.horizontal;
    match &series.data {
        Data::Points(points) => {
            let places = points.iter();
            places
                .map(|(x, y)| (Point::new(plot.x(base, *x), plot.y(axis, *y)), *y))
                .collect()
        }
        Data::Values(_) => {
            let values = values_of(plot, series).iter().enumerate();
            values
                .map(|(index, value)| {
                    (Point::new(plot.middle(index), plot.y(axis, *value)), *value)
                })
                .collect()
        }
    }
}

/// A line between every two points that follow each other.
fn join(points: &[Point], paint: &Brush) -> Vec<Shape> {
    let stroke = Stroke::solid(paint.clone(), LINE_WIDTH);
    let pairs = points.windows(2);
    pairs
        .map(|pair| rule(&stroke, (pair[0].x, pair[0].y), (pair[1].x, pair[1].y)))
        .collect()
}

fn draw_course(
    sketch: &mut Sketch<'_, '_>,
    plot: &Plot<'_>,
    series: &Series,
) -> Result<(), RenderError> {
    let points: Vec<_> = locate(plot, series).into_iter().map(|(at, _)| at).collect();
    let lines = join(&points, &paint_of(sketch, series));
    add(sketch, ("chart-line", series), lines)
}

fn draw_points(
    sketch: &mut Sketch<'_, '_>,
    plot: &Plot<'_>,
    series: &Series,
) -> Result<(), RenderError> {
    let size = style_of(sketch, series)
        .marks
        .size
        .filter(|size| *size > 0.)
        .unwrap_or(MARKER_SIZE);
    let paint = paint_of(sketch, series);
    let marker = marker_of(sketch, series);
    for (at, value) in locate(plot, series) {
        let words = set_value(sketch, (series, value), Alignment::Center)?;
        let words = words.map(|words| lift(&words, at.x, at.y - size / 2. - POINT_GAP));
        let shape = draw_marker(marker, (at, size), &paint);
        add(
            sketch,
            ("chart-point", series),
            [shape].into_iter().chain(words),
        )?;
    }
    Ok(())
}

/// The style's marker comes before the statement's.
pub(super) fn marker_of(sketch: &Sketch<'_, '_>, series: &Series) -> MarkerShape {
    style_of(sketch, series)
        .marks
        .shape
        .unwrap_or(series.marker)
}

pub(super) fn draw_marker(marker: MarkerShape, (at, size): (Point, f64), paint: &Brush) -> Shape {
    let look = fill(paint.clone());
    let half = size / 2.;
    let bounds = area(at.x - half, at.y - half, size, size);
    match marker {
        MarkerShape::Circle => draw_ellipse(bounds, look),
        MarkerShape::Square => draw_box(bounds, 0., look),
        MarkerShape::Triangle => {
            let corners = [(0., -half), (-half, half), (half, half)];
            draw_polygon(&corners.map(|(x, y)| Point::new(at.x + x, at.y + y)), look)
        }
    }
}

/// Each area stands on the ones before it, all of them along the axis of the first.
fn draw_areas(sketch: &mut Sketch<'_, '_>, plot: &Plot<'_>) -> Result<(), RenderError> {
    let areas = plot.chart.series.iter();
    let areas: Vec<_> = areas.filter(|series| series.kind == Kind::Area).collect();
    let mut floor: Vec<f64> = Vec::new();
    for series in &areas {
        let axis = plot.axis_of(areas[0]);
        let values = values_of(plot, series);
        let below = |index: usize| floor.get(index).copied();
        let tops = values.iter().enumerate();
        let tops: Vec<f64> = tops
            .map(|(index, value)| below(index).map_or(*value, |floor| floor + value))
            .collect();
        let place =
            |(index, value): (usize, f64)| Point::new(plot.middle(index), plot.y(axis, value));
        let upper: Vec<Point> = tops.iter().copied().enumerate().map(place).collect();
        let lower = (0..values.len())
            .rev()
            .map(|index| place((index, below(index).unwrap_or(axis.from))));
        let corners: Vec<Point> = upper.iter().copied().chain(lower).collect();
        draw_area(sketch, series, (&corners, values))?;
        let kept = floor.split_off(tops.len().min(floor.len()));
        floor = tops.into_iter().chain(kept).collect();
    }
    Ok(())
}

/// The area inside `corners`, of which the first are the tops of the values.
fn draw_area(
    sketch: &mut Sketch<'_, '_>,
    series: &Series,
    (corners, values): (&[Point], &[f64]),
) -> Result<(), RenderError> {
    let tops = &corners[..values.len()];
    let paint = paint_of(sketch, series);
    let body = (!corners.is_empty()).then(|| draw_polygon(corners, fill(paint.clone())));
    let mut shapes: Vec<Shape> = body.into_iter().chain(join(tops, &paint)).collect();
    for (top, value) in tops.iter().zip(values) {
        let words = set_value(sketch, (series, *value), Alignment::Center)?;
        shapes.extend(words.map(|words| lift(&words, top.x, top.y - POINT_GAP)));
    }
    add(sketch, ("chart-area", series), shapes)
}

fn add(
    sketch: &mut Sketch<'_, '_>,
    (kind, series): (&'static str, &Series),
    shapes: impl IntoIterator<Item = Shape>,
) -> Result<(), RenderError> {
    sketch.add_element(Element {
        name: series.name.clone(),
        shapes: shapes.into_iter().collect(),
        ..Element::new("", kind)
    })
}
