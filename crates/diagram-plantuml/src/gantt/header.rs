//! The calendar above and below a chart, and the days behind it.
//! Translated from PlantUML MIT gantt.draw.header. Copyright 2009-2024 Arnaud Roques.
use super::{
    model::Chart,
    syntax::{PrintScale, WeekLabel},
    time::{Civil, Day},
    timeline::{Heading, Timeline},
};
use crate::{
    RenderError,
    kit::draw::{Sketch, Words, area, draw_line, fill_box, stroke_of},
    scene::{Brush, Color, Stroke},
    sketch::{Point, Shape},
    style::{Style, is_transparent},
};

/// The end of the last second of a day is not reached.
const LAST_SECOND: i32 = 24 * 3600 - 1;

type Shapes = Result<Vec<Shape>, RenderError>;

/// The looks of the parts of a calendar.
pub(super) struct Looks {
    pub line: Color,
    pub day: Style,
    pub closed_day: Style,
    pub month: Style,
    pub year: Style,
    pub name: Style,
    pub closed: Brush,
    pub separator: Option<Stroke>,
}

impl Looks {
    pub fn find(sketch: &Sketch<'_, '_>) -> Self {
        let find = |names: &[&str]| sketch.skin.find(&[&["ganttDiagram"], names].concat());
        let timeline = find(&["timeline"]);
        let open = |mut style: Style| {
            style.font.color = timeline.font.color;
            style
        };
        let bold = |mut style: Style| {
            style.font.weight = 700;
            style
        };
        let day = open(find(&["timeline", "day"]));
        let closed = find(&["closed"]);
        let mut closed_day = day.clone();
        closed_day.font.color = closed.font.color;
        Self {
            line: timeline.line_color,
            closed_day,
            day,
            month: bold(open(find(&["timeline", "month"]))),
            name: open(find(&["timeline", "month"])),
            year: bold(open(find(&["timeline", "year"]))),
            closed: closed.background,
            separator: stroke_of(&find(&["verticalSeparator"])),
        }
    }
}

pub(super) struct Header<'h> {
    pub chart: &'h Chart,
    pub line: &'h Timeline<'h>,
    pub looks: Looks,
}

/// Days that share a label.
struct Period {
    first: Day,
    from: f64,
    to: f64,
}

/// Forms of one label from the shortest to the longest, and what to do when none fits.
struct Forms<'f> {
    texts: Vec<String>,
    style: &'f Style,
    crowded: Crowded,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Crowded {
    Hide,
    Overlap,
}

impl Header<'_> {
    fn sizes(&self) -> [f64; 3] {
        [&self.looks.day, &self.looks.month, &self.looks.year].map(|look| look.font.size.into())
    }

    /// The height without the row of day names.
    pub fn calendar_height(&self) -> f64 {
        let [day, month, year] = self.sizes();
        match self.line.heading {
            Heading::Numbers => day + 6.,
            Heading::Hours | Heading::Dates(PrintScale::Daily) => month + 2. * day + 7.,
            Heading::Dates(PrintScale::Weekly) => month + day + 5.,
            Heading::Dates(PrintScale::Monthly) => year + month + 4.,
            Heading::Dates(PrintScale::Quarterly) => year + month + 5.,
            Heading::Dates(PrintScale::Yearly) => year + 3.,
        }
    }

    pub fn height(&self) -> f64 {
        let names = if self.names_days() && !self.chart.day_names.is_empty() {
            self.sizes()[0] + 6.
        } else {
            0.
        };
        self.calendar_height() + names
    }

    fn names_days(&self) -> bool {
        matches!(
            self.line.heading,
            Heading::Dates(PrintScale::Daily | PrintScale::Weekly | PrintScale::Monthly)
        )
    }

    pub fn footer_height(&self) -> f64 {
        let [day, month, year] = self.sizes();
        match self.line.heading {
            Heading::Numbers => day + 6.,
            Heading::Hours => 0.,
            Heading::Dates(PrintScale::Daily) => 2. * day + month + 8.,
            Heading::Dates(PrintScale::Weekly) => month + 4.,
            Heading::Dates(PrintScale::Monthly | PrintScale::Quarterly) => year + month + 5.,
            Heading::Dates(PrintScale::Yearly) => year + 3.,
        }
    }

    /// Coloured days, from the header down to `bottom`.
    pub fn draw_days(&self, bottom: f64) -> Vec<Shape> {
        let top = self.height();
        let mut runs: Vec<(Option<Brush>, f64, f64)> = Vec::new();
        for day in self.line.days() {
            let (from, to) = (self.line.day_x(day), self.line.day_end(day));
            let brush = self.day_brush(day);
            match runs.last_mut() {
                Some((last, _, end)) if *last == brush => *end = to,
                _ => runs.push((brush, from, to)),
            }
        }
        let height = bottom - top;
        let visible = runs
            .into_iter()
            .filter(|(_, from, to)| to > from && height > 0.);
        let days = visible.filter_map(|(brush, from, to)| {
            Some(fill_box(area(from, top, to - from, height), brush?))
        });
        days.chain(self.rest_hours(top, bottom)).collect()
    }

    fn day_brush(&self, day: Day) -> Option<Brush> {
        let weekday = self.chart.weekday_colors.get(&day.weekday()).copied();
        let today = self.chart.today.filter(|(today, _)| *today == day);
        let own = today
            .map(|(_, color)| color)
            .or(self.chart.day_colors.get(&day).copied());
        let is_closed = self.line.heading != Heading::Numbers && !self.chart.calendar.is_open(day);
        let closed = is_closed.then(|| self.looks.closed.clone());
        weekday.or(own).map(Brush::from).or(closed)
    }

    /// The hours in which nobody works, on closed days too.
    /// As in the original, they reach the height of the header too far down.
    fn rest_hours(&self, top: f64, height: f64) -> Vec<Shape> {
        if self.line.heading != Heading::Hours {
            return Vec::new();
        }
        let ends = self.chart.hours.iter().map(|(_, to)| *to);
        let starts = self.chart.hours.iter().map(|(from, _)| *from);
        let rests: Vec<_> = std::iter::once(0)
            .chain(ends)
            .zip(starts.chain([LAST_SECOND]))
            .map(|(from, to)| (self.line.width_until(from), self.line.width_until(to)))
            .filter(|(from, to)| to > from)
            .collect();
        self.line
            .days()
            .flat_map(|day| {
                let x = self.line.day_x(day);
                let rests = rests.iter();
                rests
                    .map(|(from, to)| {
                        let area = area(x + from, top, to - from, height);
                        fill_box(area, self.looks.closed.clone())
                    })
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    fn rule(&self, from: Point, to: Point) -> Shape {
        draw_line(&[from, to], Stroke::solid(self.looks.line, 1.))
    }

    fn horizontal(&self, y: f64) -> Shape {
        self.rule(
            Point::new(self.line.day_x(self.line.first), y),
            Point::new(self.line.end(), y),
        )
    }

    fn vertical(&self, x: f64, (top, bottom): (f64, f64)) -> Shape {
        self.rule(Point::new(x, top), Point::new(x, bottom))
    }

    fn separator(&self, x: f64, (top, bottom): (f64, f64)) -> Option<Shape> {
        let ends = [Point::new(x, top), Point::new(x, bottom)];
        self.looks
            .separator
            .clone()
            .map(|stroke| draw_line(&ends, stroke))
    }

    /// The calendar and the lines from it down to `bottom`.
    pub fn draw(&self, sketch: &mut Sketch<'_, '_>, bottom: f64) -> Shapes {
        let height = self.height();
        let [day, month, year] = self.sizes();
        let mut shapes = Vec::new();
        match self.line.heading {
            Heading::Numbers => {
                shapes.extend(self.numbered_lines(bottom));
                shapes.extend(self.numbers(sketch, 0.)?);
            }
            Heading::Hours => {
                shapes.extend(self.months(sketch, 0.)?);
                shapes.extend(self.day_rows(sketch, month + 2., day + 2.)?);
                let days = self.line.days().chain([self.line.last.plus(1)]);
                let rows = (month + 2., month + 2. + bottom);
                shapes.extend(days.map(|day| self.vertical(self.line.day_x(day), rows)));
            }
            Heading::Dates(PrintScale::Daily) => {
                shapes.extend(self.months(sketch, 0.)?);
                shapes.extend(self.day_rows(sketch, month + 2., day + 2.)?);
                shapes.extend(self.daily_lines((height, bottom)));
                shapes.extend([height, bottom].map(|y| self.horizontal(y)));
            }
            Heading::Dates(PrintScale::Weekly) => {
                shapes.extend(self.weeks(sketch, month + 4., bottom)?);
                shapes.extend(self.framed_months(sketch, 0.)?);
                shapes.extend([0., month + 4., height].map(|y| self.horizontal(y)));
            }
            Heading::Dates(PrintScale::Yearly) => {
                shapes.extend(self.years(sketch, 0.)?);
                shapes.extend([0., height].map(|y| self.horizontal(y)));
            }
            Heading::Dates(scale) => {
                shapes.extend(self.years(sketch, 0.)?);
                shapes.extend(self.parts_of_year(sketch, scale, year + 2.)?);
                let rows = [0., year + 2., year + month + 4.];
                shapes.extend(rows.map(|y| self.horizontal(y)));
            }
        }
        let has_own_lines = matches!(
            self.line.heading,
            Heading::Hours | Heading::Dates(PrintScale::Daily)
        );
        if !has_own_lines {
            shapes.extend(self.chosen_separators((height, bottom)));
        }
        shapes.extend(self.day_names(sketch)?);
        Ok(shapes)
    }

    /// The calendar again, with its top at `y`.
    pub fn draw_footer(&self, sketch: &mut Sketch<'_, '_>, y: f64) -> Shapes {
        let [day, month, year] = self.sizes();
        let mut shapes = Vec::new();
        match self.line.heading {
            Heading::Numbers => shapes.extend(self.numbers(sketch, y + 3.)?),
            Heading::Hours => {}
            Heading::Dates(PrintScale::Daily) => {
                shapes.extend(self.day_rows(sketch, y, day + 4.)?);
                shapes.extend(self.months(sketch, y + 2. * day + 7.)?);
            }
            Heading::Dates(PrintScale::Weekly) => {
                shapes.extend(self.framed_months(sketch, y)?);
                shapes.extend([y, y + month + 4.].map(|y| self.horizontal(y)));
            }
            Heading::Dates(PrintScale::Yearly) => {
                shapes.extend(self.years(sketch, y)?);
                shapes.extend([y, y + year + 3.].map(|y| self.horizontal(y)));
            }
            Heading::Dates(scale) => {
                shapes.extend(self.parts_of_year(sketch, scale, y)?);
                shapes.extend(self.years(sketch, y + month + 2.)?);
                let rows = [y, y + month + 2., y + month + year + 4.];
                shapes.extend(rows.map(|y| self.horizontal(y)));
            }
        }
        Ok(shapes)
    }

    fn visible_days(&self) -> impl Iterator<Item = Day> {
        let hides = matches!(
            self.line.heading,
            Heading::Hours | Heading::Dates(PrintScale::Daily)
        );
        self.line
            .days()
            .filter(move |day| !(hides && self.line.is_hidden(*day)))
    }

    /// Runs of days for which `key` stays the same.
    fn periods(&self, key: impl Fn(Day) -> i32) -> Vec<Period> {
        let mut starts: Vec<Day> = Vec::new();
        for day in self.visible_days() {
            let is_same = starts.last().is_some_and(|last| key(*last) == key(day));
            // These calendars do not look at the last day.
            let is_ignored = self.has_blind_end() && day == self.line.last && !starts.is_empty();
            starts.extend((!is_same && !is_ignored).then_some(day));
        }
        let xs: Vec<f64> = starts.iter().map(|day| self.line.day_x(*day)).collect();
        let ends = xs.iter().copied().skip(1).chain([self.line.end()]);
        let periods = starts.into_iter().zip(&xs).zip(ends);
        periods
            .map(|((first, from), to)| Period {
                first,
                from: *from,
                to,
            })
            .collect()
    }

    fn has_blind_end(&self) -> bool {
        matches!(
            self.line.heading,
            Heading::Dates(PrintScale::Monthly | PrintScale::Quarterly)
        )
    }

    fn center(
        &self,
        sketch: &mut Sketch<'_, '_>,
        (from, to, y): (f64, f64, f64),
        forms: Forms<'_>,
    ) -> Result<Option<Shape>, RenderError> {
        let room = to - from;
        for (index, text) in forms.texts.iter().enumerate().rev() {
            let words = sketch.words(text, forms.style)?;
            let is_forced = index == 0 && forms.crowded == Crowded::Overlap;
            if words.width <= room || is_forced {
                let x = from + (room - words.width).max(0.) / 2.;
                return Ok(write_at(&words, forms.style, Point::new(x, y)));
            }
        }
        Ok(None)
    }

    /// One label for each period, in the middle.
    fn label<'f>(
        &self,
        sketch: &mut Sketch<'_, '_>,
        (periods, y): (&[Period], f64),
        write: impl Fn(Day) -> Forms<'f>,
    ) -> Result<Vec<Option<Shape>>, RenderError> {
        let labels = periods
            .iter()
            .map(|Period { first, from, to }| self.center(sketch, (*from, *to, y), write(*first)));
        labels.collect()
    }

    /// Labels between lines, in the order of the original.
    fn frame(
        &self,
        periods: &[Period],
        rows: (f64, f64),
        labels: Vec<Option<Shape>>,
    ) -> Vec<Shape> {
        let mut labels = labels.into_iter();
        let mut shapes = Vec::new();
        for (index, period) in periods.iter().enumerate() {
            shapes.push(self.vertical(period.from, rows));
            shapes.extend((index > 0).then(|| labels.next().flatten()).flatten());
        }
        let last = labels.next().flatten();
        let end = Some(self.vertical(self.line.end(), rows));
        let rest = match self.line.heading {
            Heading::Dates(PrintScale::Weekly) => [end, last],
            _ => [last, end],
        };
        shapes.extend(rest.into_iter().flatten());
        shapes
    }

    fn months(&self, sketch: &mut Sketch<'_, '_>, y: f64) -> Shapes {
        let language = self.chart.language;
        let periods = self.periods(month_key);
        let labels = self.label(sketch, (&periods, y), |first| {
            let Civil { month, year, .. } = first.civil();
            let (short, long) = (language.month_short(month), language.month(month));
            self.month_forms(vec![
                short.to_owned(),
                long.to_owned(),
                format!("{long} {year}"),
            ])
        })?;
        Ok(labels.into_iter().flatten().collect())
    }

    fn framed_months(&self, sketch: &mut Sketch<'_, '_>, y: f64) -> Shapes {
        let periods = self.periods(month_key);
        let labels = self.label(sketch, (&periods, y), |first| {
            let Civil { month, year, .. } = first.civil();
            let short = self.chart.language.month_short(month);
            self.month_forms(vec![short.to_owned(), format!("{short} {year}")])
        })?;
        Ok(self.frame(&periods, (y, y + self.sizes()[1] + 4.), labels))
    }

    fn month_forms(&self, texts: Vec<String>) -> Forms<'_> {
        Forms {
            texts,
            style: &self.looks.month,
            crowded: Crowded::Overlap,
        }
    }

    fn years(&self, sketch: &mut Sketch<'_, '_>, y: f64) -> Shapes {
        let periods = self.periods(|day| day.civil().year);
        let (style, crowded) = match self.line.heading {
            Heading::Dates(PrintScale::Yearly) => (&self.looks.year, Crowded::Hide),
            _ => (&self.looks.month, Crowded::Overlap),
        };
        let labels = self.label(sketch, (&periods, y), |first| Forms {
            texts: vec![first.civil().year.to_string()],
            style,
            crowded,
        })?;
        Ok(self.frame(&periods, (y, y + self.sizes()[2] + 2.), labels))
    }

    /// Months or quarters.
    fn parts_of_year(&self, sketch: &mut Sketch<'_, '_>, scale: PrintScale, y: f64) -> Shapes {
        let language = self.chart.language;
        let quarter = |day: Day| (day.civil().month - 1) / 3;
        let periods = match scale {
            PrintScale::Quarterly => self.periods(|day| day.civil().year * 4 + quarter(day)),
            _ => self.periods(month_key),
        };
        let write = |first: Day| match (scale, first.civil().month) {
            (PrintScale::Quarterly, _) => vec![format!("Q{}", quarter(first) + 1)],
            (_, month) => vec![
                language.month_short(month).to_owned(),
                language.month(month).to_owned(),
            ],
        };
        let labels = self.label(sketch, (&periods, y), |first| Forms {
            texts: write(first),
            style: &self.looks.day,
            crowded: Crowded::Overlap,
        })?;
        Ok(self.frame(&periods, (y, y + self.sizes()[1] + 2.), labels))
    }

    /// Names and numbers of days in two rows that are `step` apart.
    fn day_rows(&self, sketch: &mut Sketch<'_, '_>, y: f64, step: f64) -> Shapes {
        let language = self.chart.language;
        let names = self.day_row(sketch, y, |day| match self.line.heading {
            Heading::Hours => [
                language.weekday(day.weekday()),
                language.weekday_long(day.weekday()),
            ]
            .map(str::to_owned)
            .to_vec(),
            _ => vec![language.weekday(day.weekday()).to_owned()],
        })?;
        let numbers = self.day_row(sketch, y + step, |day| vec![day.civil().day.to_string()])?;
        Ok(names.into_iter().chain(numbers).collect())
    }

    fn day_row(
        &self,
        sketch: &mut Sketch<'_, '_>,
        y: f64,
        write: impl Fn(Day) -> Vec<String>,
    ) -> Shapes {
        let mut shapes = Vec::new();
        for day in self.visible_days() {
            let style = if self.chart.calendar.is_open(day) {
                &self.looks.day
            } else {
                &self.looks.closed_day
            };
            let forms = Forms {
                texts: write(day),
                style,
                crowded: Crowded::Overlap,
            };
            let (from, to) = (self.line.day_x(day), self.line.day_x(day.plus(1)));
            shapes.extend(self.center(sketch, (from, to, y), forms)?);
        }
        Ok(shapes)
    }

    fn daily_lines(&self, rows: (f64, f64)) -> Vec<Shape> {
        let starts = self.line.days().filter_map(|day| {
            let x = self.line.day_x(day);
            let is_after_gap = self.line.width(day.plus(-1)) == 0.;
            if self.chart.separators.contains(&day) || is_after_gap {
                return self.separator(x, rows);
            }
            Some(self.vertical(x, rows))
        });
        starts
            .chain([self.vertical(self.line.end(), rows)])
            .collect()
    }

    fn chosen_separators(&self, rows: (f64, f64)) -> Vec<Shape> {
        let printed = self
            .chart
            .separators
            .range(self.line.first..=self.line.last);
        printed
            .filter_map(|day| self.separator(self.line.day_x(*day), rows))
            .collect()
    }

    fn weeks(&self, sketch: &mut Sketch<'_, '_>, y: f64, bottom: f64) -> Shapes {
        let (first, minimal) = self.chart.week;
        let starts = self.line.days().filter(|day| day.weekday() == first);
        let mut shapes = Vec::new();
        for (index, day) in starts.enumerate() {
            let x = self.line.day_x(day);
            shapes.push(self.vertical(x, (y, bottom)));
            let number = match self.chart.week_label {
                WeekLabel::OfYear => day.week_of_year(first, minimal),
                WeekLabel::DayOfMonth => day.civil().day,
                WeekLabel::From(start) => start.saturating_add(index as i32),
            };
            let words = sketch.words(&number.to_string(), &self.looks.day)?;
            let has_room = day.plus(1) < self.line.last;
            let number = write_at(&words, &self.looks.day, Point::new(x + 5., y));
            shapes.extend(number.filter(|_| has_room));
        }
        shapes.push(self.vertical(self.line.end(), (y, bottom)));
        Ok(shapes)
    }

    fn day_names(&self, sketch: &mut Sketch<'_, '_>) -> Shapes {
        if !self.names_days() {
            return Ok(Vec::new());
        }
        let mut shapes = Vec::new();
        for (day, name) in &self.chart.day_names {
            let is_first = *day == self.line.first;
            let is_continued = !is_first && self.chart.day_names.get(&day.plus(-1)) == Some(name);
            let is_printed = (self.line.first..=self.line.last).contains(day);
            if is_printed && !is_continued {
                let words = sketch.words(name, &self.looks.name)?;
                let at = Point::new(self.line.day_x(*day), self.calendar_height());
                shapes.extend(write_at(&words, &self.looks.name, at));
            }
        }
        Ok(shapes)
    }

    /// The first days of the numbered steps, one past the end included.
    fn steps(&self) -> (Vec<Day>, i32) {
        let width = self.line.width(self.line.first);
        let step = match self.chart.scale {
            PrintScale::Weekly => 7,
            PrintScale::Daily => (16. / width).ceil().max(1.) as i32,
            _ => 1,
        };
        let days = (self.line.first.0..=self.line.last.0 + 1).step_by(step as usize);
        (days.map(Day).collect(), step)
    }

    fn numbered_lines(&self, bottom: f64) -> Vec<Shape> {
        let (days, _) = self.steps();
        let xs = days.into_iter().map(|day| self.line.day_x(day));
        xs.map(|x| self.vertical(x, (6., bottom + 8.))).collect()
    }

    fn numbers(&self, sketch: &mut Sketch<'_, '_>, y: f64) -> Shapes {
        let (days, step) = self.steps();
        let mut shapes = Vec::new();
        for day in days.into_iter().filter(|day| *day <= self.line.last) {
            let number = match self.chart.scale {
                PrintScale::Weekly => day.0 / 7 + 1,
                _ => day.0 + 1,
            };
            let words = sketch.words(&number.to_string(), &self.looks.day)?;
            let (from, to) = (self.line.day_x(day), self.line.day_x(day.plus(step)));
            let at = Point::new(from + (to - from - words.width) / 2., y);
            shapes.extend(write_at(&words, &self.looks.day, at));
        }
        Ok(shapes)
    }
}

/// The words, unless their colour cannot be seen.
pub(super) fn write_at(words: &Words, style: &Style, at: Point) -> Option<Shape> {
    let color = Color::from(style.font.color);
    (!is_transparent(color)).then(|| words.at(at))
}

fn month_key(day: Day) -> i32 {
    let civil = day.civil();
    civil.year * 12 + civil.month
}
