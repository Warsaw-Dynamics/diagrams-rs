//! Where days stand from left to right.
//! Translated from PlantUML MIT gantt.timescale, gantt.data.WorkingHours and
//! gantt.draw.header.TimeHeaderFactory. Copyright 2009-2024 Arnaud Roques.
use super::{
    model::{Chart, Part},
    syntax::PrintScale,
    time::{DAY_SECONDS, Day, Moment, Weekday},
};
use crate::RenderError;
use crate::budget::bound;

/// The width of a day that shows its working hours, if all of it were work.
const HOURS_WIDTH: f64 = 120.;
/// How much narrower time without work is there.
const REST_FACTOR: f64 = 0.2;
const MOST_DAYS: usize = 20 * 366;
const DAY_MILLISECONDS: f64 = DAY_SECONDS as f64 * 1000.;

/// What the head of the chart shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Heading {
    /// Numbered days, in a project without a date.
    Numbers,
    /// Days whose working hours are wider than the rest.
    Hours,
    Dates(PrintScale),
}

pub(super) struct Timeline<'c> {
    chart: &'c Chart,
    pub heading: Heading,
    pub first: Day,
    pub last: Day,
    cell: f64,
    /// Where the first day would stand if the epoch stood at 0.
    delta: f64,
    /// The left edges of days from `first` on when days differ in width.
    edges: Option<Vec<f64>>,
}

impl<'c> Timeline<'c> {
    /// `day_width` is the width of a day in a daily chart.
    pub fn new(chart: &'c Chart, day_width: f64) -> Result<Self, RenderError> {
        let (first, last) = chart.print.unwrap_or((chart.origin(), chart.last_day()));
        let count = i64::from(last.0) - i64::from(first.0) + 1;
        bound("days of a Gantt chart", count.max(0) as usize, MOST_DAYS)?;
        let heading = match (first, chart.hours.is_empty()) {
            (Day(0), _) => Heading::Numbers,
            (_, false) => Heading::Hours,
            (_, true) => Heading::Dates(chart.scale),
        };
        let cell = day_width * scale_factor(chart.scale) * chart.zoom;
        let line = Self {
            chart,
            heading,
            first,
            last,
            cell,
            delta: place_from_epoch(first.start(), cell),
            edges: None,
        };
        let hides = heading == Heading::Dates(PrintScale::Daily) && line.hides_closed();
        if !hides && heading != Heading::Hours {
            return Ok(line);
        }
        let edges = line.days().scan(0., |x, day| {
            *x += line.width(day);
            Some(*x)
        });
        let edges = std::iter::once(0.).chain(edges).collect();
        Ok(Self {
            edges: Some(edges),
            ..line
        })
    }

    pub fn hides_closed(&self) -> bool {
        !self.chart.is_shown(Part::ClosedDays)
    }

    pub fn days(&self) -> impl Iterator<Item = Day> + use<> {
        (self.first.0..=self.last.0).map(Day)
    }

    pub fn width(&self, day: Day) -> f64 {
        let is_open = self.chart.calendar.is_open(day);
        match self.heading {
            Heading::Hours if is_open => self.width_until(DAY_SECONDS as i32),
            Heading::Hours => REST_FACTOR * hours_width(DAY_SECONDS as i32),
            Heading::Dates(PrintScale::Daily) if self.hides_closed() && !is_open => 0.,
            _ => self.cell,
        }
    }

    /// The width of a day from midnight until `seconds`, by its working hours.
    pub fn width_until(&self, seconds: i32) -> f64 {
        let hours = self.chart.hours.iter();
        let work: i32 = hours
            .map(|(from, to)| (seconds.min(*to) - from).max(0))
            .sum();
        hours_width(work) + REST_FACTOR * hours_width(seconds - work)
    }

    pub fn x(&self, moment: Moment) -> f64 {
        let Some(edges) = &self.edges else {
            return place_from_epoch(moment, self.cell) - self.delta;
        };
        let index = (moment.day().0 - self.first.0).clamp(0, edges.len() as i32 - 1);
        let part = match self.heading {
            Heading::Hours => self.width_until(moment.seconds_of_day()),
            _ => 0.,
        };
        edges[index as usize] + part
    }

    pub fn day_x(&self, day: Day) -> f64 {
        self.x(day.start())
    }

    pub fn day_end(&self, day: Day) -> f64 {
        self.day_x(day) + self.width(day)
    }

    /// Whether the calendar leaves this day out.
    pub fn is_hidden(&self, day: Day) -> bool {
        self.hides_closed() && !self.chart.calendar.is_open(day)
    }

    /// The right edge of the last day.
    pub fn end(&self) -> f64 {
        self.day_x(self.last.plus(1))
    }

    /// Whether the load of resources is summed up to this day.
    pub fn is_last_of_period(&self, day: Day) -> bool {
        match (self.heading, self.chart.scale) {
            (Heading::Hours, _) => false,
            (Heading::Numbers, PrintScale::Weekly) => day.0.rem_euclid(7) == 6,
            (Heading::Numbers, _) | (_, PrintScale::Daily) => true,
            _ => day.weekday() == Weekday(6),
        }
    }
}

fn place_from_epoch(moment: Moment, cell: f64) -> f64 {
    moment.0 as f64 * 1000. * cell / DAY_MILLISECONDS
}

/// The width of this much work.
fn hours_width(seconds: i32) -> f64 {
    f64::from(seconds) * HOURS_WIDTH / DAY_SECONDS as f64
}

fn scale_factor(scale: PrintScale) -> f64 {
    match scale {
        PrintScale::Daily => 1.,
        PrintScale::Weekly => 1. / 4.,
        PrintScale::Monthly => 1. / 15.,
        PrintScale::Quarterly => 1. / 40.,
        PrintScale::Yearly => 1. / 60.,
    }
}
