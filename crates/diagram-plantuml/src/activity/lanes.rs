//! Columns side by side, with a line between them and a title above.
//! Translated from PlantUML MIT activitydiagram3/ftile/Swimlanes, LaneDivider. Copyright 2009-2024 Arnaud Roques.
use super::{
    canvas::{Canvas, Grip, Made, Mark, Owner, Pass, Picture},
    maker::{find_style, set_padded},
    model::Lane,
    tile::Tile,
};
use crate::{
    kit::draw::{is_visible, stroke_of},
    klimt::{Limits, Paint, as_java_does},
    scene::{Point, Rect},
    style::Style,
    text::{Context, Label, Look},
};

/// Between a lane and the line beside it.
const SIDE: f64 = 5.;

/// How wide lanes are.
#[derive(Clone, Copy, Debug)]
enum LaneWidth {
    AtLeast(f64),
    /// All as wide as the widest.
    Same,
}

fn find_width(context: &Context<'_>) -> LaneWidth {
    const WIDEST: f64 = 10_000.;
    let width = context.parameter("swimlanewidth").unwrap_or_default();
    if width.eq_ignore_ascii_case("same") {
        return LaneWidth::Same;
    }
    LaneWidth::AtLeast(width.parse::<u32>().map_or(0., f64::from).min(WIDEST))
}

struct Column {
    title: Label,
    limits: Limits,
    width: f64,
    /// How far the tiles move to the right.
    shift: f64,
    /// The room on both sides of the line before the lane.
    sides: (f64, f64),
}

impl Column {
    fn left(&self) -> f64 {
        self.shift + self.limits.min_x
    }

    fn divider(&self) -> f64 {
        self.sides.0 + self.sides.1
    }
}

/// The tile once for each lane, then the arrows between lanes.
pub(super) struct Columns<'l> {
    lanes: &'l [Lane],
    style: Style,
    /// One more than lanes: the line after the last of them.
    columns: Vec<Column>,
    /// Of the lanes with their titles.
    height: f64,
    top: f64,
}

impl<'l> Columns<'l> {
    pub fn measure(
        lanes: &'l [Lane],
        tile: &Tile,
        (canvas, context): (&mut Canvas<'_>, &mut Context<'_>),
    ) -> Made<Self> {
        let mut limits = Vec::new();
        for lane in 0..lanes.len() {
            canvas.draw_tile(
                (tile, Point::default()),
                Pass::Measure(lane),
                context.budget,
            )?;
            canvas.flush(context.budget)?;
            limits.push(canvas.find_limits().or_zero());
            canvas.drawn.clear();
        }
        limits.push(Limits::ZERO);
        let least = match find_width(context) {
            LaneWidth::AtLeast(width) => width,
            LaneWidth::Same => limits
                .iter()
                .map(|limits| limits.width())
                .fold(0., f64::max),
        };
        let style = find_style(context, &["swimlane"], &[]);
        let mut columns: Vec<Column> = Vec::new();
        for (index, limits) in limits.into_iter().enumerate() {
            let width = limits.width().max(least);
            let title = set_title(context, lanes.get(index), (&style, width))?;
            columns.push(Column {
                title,
                limits,
                width,
                shift: 0.,
                sides: (SIDE, SIDE),
            });
        }
        let titles = columns
            .iter()
            .map(|column| column.title.height)
            .fold(0., f64::max);
        let top = if titles > 0. { titles + SIDE } else { 0. };
        spread(&mut columns);
        Ok(Self {
            lanes,
            style,
            columns,
            height: tile.size.height + top,
            top,
        })
    }

    pub fn draw(
        &self,
        tile: &Tile,
        (canvas, context): (&mut Canvas<'_>, &mut Context<'_>),
    ) -> Made<()> {
        let budget = &mut *context.budget;
        canvas.draw(&self.draw_title_background(), Point::new(SIDE, 0.));
        for (index, column) in self.columns.iter().enumerate() {
            if let Some(background) = self.draw_background(index) {
                canvas.draw(&background, Point::new(column.left() - column.sides.1, 0.));
            }
            canvas.draw_tile(
                (tile, Point::new(column.shift, self.top)),
                Pass::Lane(index),
                budget,
            )?;
            canvas.draw(
                &self.draw_divider(column),
                Point::new(column.left() - column.divider(), 0.),
            );
        }
        let shifts: Vec<f64> = self.columns.iter().map(|column| column.shift).collect();
        canvas.draw_tile(
            (tile, Point::new(0., self.top)),
            Pass::Crossings(&shifts),
            budget,
        )?;
        canvas.flush(budget)?;
        for (lane, column) in self.lanes.iter().zip(&self.columns) {
            let mut picture = Picture::new(Owner {
                name: lane.name.clone(),
                ..Owner::of_kind("activity-lane")
            });
            picture.push(Mark::title(
                Point::default(),
                column.title.clone(),
                column.limits.width(),
            ));
            canvas.draw(&picture, Point::new(column.left(), 0.));
        }
        Ok(())
    }

    fn draw_title_background(&self) -> Picture {
        let mut picture = Picture::new(Owner::of_kind("activity-lane"));
        let width = self.columns.last().map_or(0., |last| last.shift) - 2. * SIDE - 1.;
        let paint = fill_all(&self.style.background);
        let bounds = Rect {
            x: 0.,
            y: 0.,
            width,
            height: (self.top - SIDE).max(0.),
        };
        picture.push(Mark::rect(bounds, 0., paint).gripped(Grip::Backdrop));
        picture
    }

    fn draw_background(&self, index: usize) -> Option<Picture> {
        let color = self
            .lanes
            .get(index)?
            .color
            .as_ref()
            .filter(|color| is_visible(color))?;
        let (column, next) = (&self.columns[index], self.columns.get(index + 1)?);
        let width = column.width + column.sides.1 + next.sides.0;
        let mut picture = Picture::new(Owner::of_kind("activity-lane"));
        let bounds = Rect {
            x: 0.,
            y: 0.,
            width,
            height: self.height,
        };
        picture.push(Mark::rect(bounds, 0., fill_all(color)).gripped(Grip::Backdrop));
        Some(picture)
    }

    fn draw_divider(&self, column: &Column) -> Picture {
        let mut picture = Picture::new(Owner::of_kind("activity-lane"));
        picture.push(Mark::space(Rect {
            x: 0.,
            y: 0.,
            width: column.divider(),
            height: 1.,
        }));
        let ends = [0., self.height].map(|y| Point::new(column.sides.0, y));
        picture.push(Mark::line(ends[0], ends[1], stroke_of(&self.style)));
        picture
    }
}

/// Lines in the colour of the surface.
fn fill_all(brush: &crate::scene::Brush) -> Paint {
    let color = match brush {
        crate::scene::Brush::Solid(color) => *color,
        crate::scene::Brush::Linear(gradient) => gradient.stops[0].color,
    };
    let visible = is_visible(brush);
    Paint {
        fill: visible.then(|| brush.clone()),
        stroke: visible.then(|| crate::scene::Stroke::solid(color, 1.)),
    }
}

/// A title wider than its lane gets room on both sides of it.
fn spread(columns: &mut [Column]) {
    let spare = |column: &Column| SIDE + (column.title.width - column.width).max(0.) / 2.;
    let spares: Vec<f64> = std::iter::once(SIDE)
        .chain(columns.iter().map(spare))
        .collect();
    let mut x = 0.;
    for (index, column) in columns.iter_mut().enumerate() {
        column.sides = (spares[index], spares[index + 1]);
        let own = column.limits.width();
        column.shift = x + column.divider() - column.limits.min_x + (column.width - own) / 2.;
        x += column.width + column.divider();
    }
}

fn set_title(
    context: &mut Context<'_>,
    lane: Option<&Lane>,
    (style, width): (&Style, f64),
) -> Made<Label> {
    let wrap = context
        .parameter("swimlanewraptitlewidth")
        .unwrap_or_default();
    let wrap = match wrap.eq_ignore_ascii_case("auto") {
        true => Some(width.trunc()),
        false => wrap.parse::<f64>().ok(),
    };
    let look = Look::tight(as_java_does(&style.font)).wrapped(wrap);
    // The line after the last lane has no title, which is as wide as a blank.
    let text = lane.map_or(" ", |lane| lane.label.as_str());
    let label = set_padded(context, text, &look)?;
    let height = if lane.is_some() { label.height } else { 0. };
    Ok(Label { height, ..label })
}
