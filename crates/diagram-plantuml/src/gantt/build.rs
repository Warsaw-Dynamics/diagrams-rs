//! Follows the commands of a Gantt diagram one by one.
//! Rules follow PlantUML MIT gantt.GanttDiagram and gantt.lang. Copyright 2009-2024 Arnaud Roques.
use super::{
    model::{Chart, Dependency, Item, MOST_DAYS, Note, Paint, Task, TaskKind, Worker},
    solve::{Fixed, remember},
    syntax::*,
    time::{DAY_SECONDS, Day, Language, Moment, Weekday},
};
use crate::{
    scene::Color,
    style::color::{self, ColorScheme},
};

const MOST_NESTED_GROUPS: usize = 32;

pub(super) struct Builder {
    pub chart: Chart,
    scheme: ColorScheme,
    today: Option<Day>,
    completion: f64,
    it: Option<usize>,
    they: Option<usize>,
    /// The groups around the next task, outermost first.
    groups: Vec<usize>,
}

type Outcome = Result<(), String>;

/// Where an arrow comes from.
struct Source {
    end: (usize, Edge),
    offset: Offset,
}

impl Builder {
    /// `today` is the host's date.
    pub fn new(scheme: ColorScheme, today: Option<Day>) -> Self {
        Self {
            chart: Chart::default(),
            scheme,
            today,
            completion: 100.,
            it: None,
            they: None,
            groups: Vec::new(),
        }
    }

    /// The reason names what is wrong with the command.
    pub fn apply(&mut self, command: Command<'_>) -> Outcome {
        match command {
            Command::ProjectStarts(when) => self.start_project(when),
            Command::TodayIs(when) => {
                self.today = Some(self.resolve(when)?.day());
                Ok(())
            }
            Command::TodayColored(when, color) => {
                if let Some(when) = when {
                    self.today = Some(self.resolve(when)?.day());
                }
                self.chart.today = Some((self.today()?, self.color(color)?));
                Ok(())
            }
            Command::LabelColumn(column) => {
                self.chart.warnings.push(format!(
                    "'labels on {column} column' is no longer supported: this line is ignored"
                ));
                Ok(())
            }
            Command::Task(subject, phrases) => self.describe_task(subject, phrases),
            Command::Resource(name, phrases) => self.describe_worker(name, phrases),
            Command::Days(days, phrases) => self.describe_days(days, phrases),
            Command::Weekday(day, phrases) => self.describe_weekday(day, phrases),
            Command::Separator(text) => {
                self.chart
                    .items
                    .push(Item::Separator(text.map(str::to_owned)));
                Ok(())
            }
            Command::VerticalSeparator(side, place) => self.add_vertical_separator(side, place),
            Command::WorkingHours(from, to) => self.add_hours(from, to),
            Command::Print(from, to) => self.print(from, to),
            Command::Scale(scale, label, zoom) => self.set_scale(scale, label, zoom),
            Command::WeekStarts(day, minimal) => {
                self.chart.week = (day, minimal.clamp(1, 7));
                Ok(())
            }
            Command::Language(code) => {
                self.chart.language = Language::find(code);
                Ok(())
            }
            Command::DefaultCompletion(percent) => {
                self.completion = percent.clamp(0., 100.);
                Ok(())
            }
            Command::Arrow(from, link, to) => self.connect(from, link, to),
            Command::Color(name, colors) => {
                let paint = self.paint(colors)?;
                self.known_task(name)?.paint = Some((paint, paint));
                Ok(())
            }
            Command::GroupStart(name) => self.open_group(name),
            Command::GroupEnd => match self.groups.pop() {
                Some(_) => Ok(()),
                None => Err("no group is open".into()),
            },
        }
    }

    /// Puts a note under the task written last.
    pub fn add_note(&mut self, note: Note) -> Outcome {
        match self.chart.items.last_mut() {
            Some(Item::Task(task)) => {
                task.note = Some(note);
                Ok(())
            }
            Some(_) => Err("a note can only stand under a task".into()),
            None => Err("no task stands above the note".into()),
        }
    }

    fn start_project(&mut self, when: When) -> Outcome {
        if !self.chart.items.is_empty() {
            return Err("the project's start has to stand before its tasks".into());
        }
        self.chart.start = Some(self.resolve(when)?.day());
        Ok(())
    }

    fn today(&self) -> Result<Day, String> {
        self.today
            .ok_or_else(|| "the current date is not known here".to_owned())
    }

    fn color(&self, name: &str) -> Result<Color, String> {
        color::parse(name, self.scheme).ok_or_else(|| format!("unknown color {name:?}"))
    }

    fn paint(&self, (fill, line): Colors<'_>) -> Result<Paint, String> {
        let fill = self.color(fill)?;
        let line = line.map_or(Ok(fill), |line| self.color(line))?;
        Ok(Paint { fill, line })
    }

    fn resolve(&self, when: When) -> Result<Moment, String> {
        let from = |day: Day, count: i32| Ok(day.start().plus_days(count));
        match when {
            When::Day(day) => Ok(day.start()),
            When::Moment(moment) => Ok(moment),
            When::FromStart(count) => from(self.chart.origin(), count),
            When::FromToday(count) => from(self.today()?, count),
            When::FromEnd(count) => from(self.chart.last_day(), count),
        }
    }

    /// Like [`Self::resolve`], for a task, which can stand on a date only in a dated project.
    fn resolve_for_task(&self, when: When) -> Result<Moment, String> {
        let is_dated = matches!(when, When::Day(_) | When::Moment(_));
        if is_dated && self.chart.start.is_none() {
            return Err("the project has no start date (\"Project starts 2026-01-31\")".into());
        }
        self.resolve(when)
    }

    fn find(&self, code: &str) -> Option<usize> {
        self.chart.items.iter().position(|item| match item {
            Item::Task(task) => task.code == code,
            Item::Group { name, .. } => name == code,
            Item::Separator(_) => false,
        })
    }

    fn known(&self, code: &str) -> Result<usize, String> {
        self.find(code)
            .ok_or_else(|| format!("no task is named {code:?}"))
    }

    fn known_task(&mut self, code: &str) -> Result<&mut Task, String> {
        let index = self.known(code)?;
        self.task(index)
    }

    fn task(&mut self, index: usize) -> Result<&mut Task, String> {
        match &mut self.chart.items[index] {
            Item::Task(task) => Ok(task),
            _ => Err("this is said of a group, not of a task".into()),
        }
    }

    fn describe_task(&mut self, subject: Subject<'_>, phrases: Vec<Phrase<'_>>) -> Outcome {
        let index = match subject {
            Subject::It => self.it.ok_or("\"it\" stands before any task")?,
            Subject::Task(head) => self.introduce(head)?,
        };
        self.it = Some(index);
        phrases
            .into_iter()
            .try_for_each(|phrase| self.follow(index, phrase))
    }

    fn introduce(&mut self, head: TaskHead<'_>) -> Result<usize, String> {
        let code = head.alias.unwrap_or(head.name);
        let index = match self.find(code) {
            Some(index) => index,
            None => self.create_task(code, head.name, head.order),
        };
        if let Some(stereotype) = head.stereotype {
            self.task(index)?.stereotype = Some(stereotype.trim().to_owned());
        }
        for resource in head.resources {
            self.assign(index, resource)?;
        }
        Ok(index)
    }

    fn create_task(&mut self, code: &str, name: &str, order: Order) -> usize {
        let is_task = |item: &Item| matches!(item, Item::Task(_));
        let previous = self.chart.items.iter().rposition(is_task);
        let start = Fixed::Start(self.chart.origin().start());
        let index = self.chart.items.len();
        self.chart.items.push(Item::Task(Box::new(Task {
            code: code.to_owned(),
            name: name.to_owned(),
            stereotype: None,
            kind: TaskKind::Bar,
            fixed: vec![start, Fixed::Load(self.chart.day_load())],
            workers: Vec::new(),
            completion: self.completion,
            paint: None,
            pauses: Default::default(),
            weekly_pauses: Default::default(),
            row: None,
            link: None,
            symbol: None,
            note: None,
        })));
        self.join_group(index);
        if let (Order::Then, Some(previous)) = (order, previous) {
            self.put_after(previous, index, Link::default(), None);
        }
        index
    }

    fn join_group(&mut self, index: usize) {
        let Some(group) = self.groups.last() else {
            return;
        };
        if let Item::Group { children, .. } = &mut self.chart.items[*group] {
            children.push(index);
        }
    }

    fn open_group(&mut self, name: &str) -> Outcome {
        if self.groups.len() >= MOST_NESTED_GROUPS {
            return Err(format!(
                "more than {MOST_NESTED_GROUPS} groups inside each other"
            ));
        }
        let index = self.chart.items.len();
        self.chart.items.push(Item::Group {
            name: name.to_owned(),
            children: Vec::new(),
        });
        self.join_group(index);
        self.groups.push(index);
        Ok(())
    }

    /// Starts `next` when `first` ends.
    fn put_after(&mut self, first: usize, next: usize, link: Link<'_>, color: Option<Color>) {
        if let Some((_, end)) = self.chart.span(first) {
            self.fix(next, Fixed::Start(end));
        }
        self.chart.dependencies.push(Dependency {
            from: (first, Edge::End),
            to: (next, Edge::Start),
            offset: Offset::NONE,
            color,
            line: link.line,
        });
    }

    fn connect(&mut self, from: &str, link: Link<'_>, to: &str) -> Outcome {
        let color = link.color.map(|color| self.color(color)).transpose()?;
        let find = |builder: &mut Self, name: &str| {
            let known = builder.find(name);
            known.unwrap_or_else(|| builder.create_task(name, name, Order::Free))
        };
        let (from, to) = (find(self, from), find(self, to));
        if from == to {
            return Err("a task cannot follow itself".into());
        }
        self.put_after(from, to, link, color);
        Ok(())
    }

    fn fix(&mut self, index: usize, fact: Fixed) {
        if let Item::Task(task) = &mut self.chart.items[index] {
            task.fixed = remember(&task.fixed, fact);
        }
    }

    fn follow(&mut self, index: usize, phrase: Phrase<'_>) -> Outcome {
        match phrase {
            Phrase::Lasts(span) => self.fix(index, Fixed::Load(self.load(span)?)),
            Phrase::Starts(Place::At(when), _) => {
                let start = self.resolve_for_task(when)?;
                self.fix(index, Fixed::Start(start));
            }
            Phrase::Starts(Place::By(reference), link) => {
                let (moment, source) = self.locate(reference)?;
                let color = link.color.map(|color| self.color(color)).transpose()?;
                self.fix(index, Fixed::Start(moment));
                self.depend(source, (index, Edge::Start), (color, link.line));
            }
            Phrase::Ends(Place::At(when)) => {
                let end = self.resolve_for_task(when)?;
                let is_exact = matches!(when, When::Moment(_));
                let end = if is_exact { end } else { end.plus_days(1) };
                self.fix(index, Fixed::End(end));
            }
            Phrase::Ends(Place::By(reference)) => {
                let (moment, source) = self.locate(reference)?;
                self.fix(index, Fixed::End(moment));
                self.depend(source, (index, Edge::End), (None, None));
            }
            Phrase::Happens(place) => self.happen(index, place)?,
            Phrase::Occurs(from, to) => self.occur(index, from, to)?,
            Phrase::Pauses(days) => {
                let days = self.list_days(days)?;
                self.task(index)?.pauses.extend(days);
            }
            Phrase::PausesUntil(from, reference) => {
                let from = self.resolve(from)?.day();
                let (moment, _) = self.locate(reference)?;
                let back = i32::from(reference.edge == Edge::End);
                let days = range(from, moment.plus_days(-back).day())?;
                self.task(index)?.pauses.extend(days);
            }
            Phrase::PausesOn(day) => {
                self.task(index)?.weekly_pauses.insert(day);
            }
            Phrase::SameRowAs(other) => self.share_row(index, other)?,
            other => self.decorate(index, other)?,
        }
        Ok(())
    }

    fn decorate(&mut self, index: usize, phrase: Phrase<'_>) -> Outcome {
        match phrase {
            Phrase::Colored(colors) => {
                let paint = self.paint(colors)?;
                self.task(index)?.paint = Some((paint, paint));
            }
            Phrase::ColoredByCompletion(none, full) => {
                let paint = (self.paint(none)?, self.paint(full)?);
                self.task(index)?.paint = Some(paint);
            }
            Phrase::Deleted => {
                let paint = Paint {
                    fill: Color::WHITE,
                    line: Color::BLACK,
                };
                self.task(index)?.paint = Some((paint, paint));
            }
            Phrase::Completed(percent) => {
                self.task(index)?.completion = percent.clamp(0., 100.);
            }
            Phrase::LinksTo(link) => {
                let address = link.split_whitespace().next().unwrap_or(link);
                self.task(index)?.link = Some(address.to_owned());
            }
            Phrase::DisplayedAs(symbol) => {
                self.task(index)?.symbol = Some(symbol.to_owned());
            }
            _ => {}
        }
        Ok(())
    }

    fn load(&self, span: Span) -> Result<i64, String> {
        let days = self.chart.count_days(span);
        if days > MOST_DAYS {
            return Err(format!(
                "{days} days are more than the {MOST_DAYS} a chart can hold"
            ));
        }
        Ok(i64::from(days) * self.chart.day_load() + i64::from(span.seconds))
    }

    /// The moment a reference names, and the task it belongs to if it is not a named day.
    fn locate(&self, reference: Reference<'_>) -> Result<(Moment, Option<Source>), String> {
        let index = self.find(reference.task);
        let span = match index {
            Some(index) => self.chart.span(index),
            None => self.named_days(reference.task),
        };
        let (start, end) = span.ok_or_else(|| format!("no task is named {:?}", reference.task))?;
        let moment = match reference.edge {
            Edge::Start => start,
            Edge::End => end,
        };
        let source = index.map(|index| Source {
            end: (index, reference.edge),
            offset: reference.offset,
        });
        Ok((self.chart.shift(moment, reference.offset), source))
    }

    fn named_days(&self, name: &str) -> Option<(Moment, Moment)> {
        let names = self.chart.day_names.iter();
        let mut days = names.filter(|(_, known)| known.eq_ignore_ascii_case(name));
        let first = days.next()?.0;
        let last = days.next_back().map_or(first, |(day, _)| day);
        Some((first.start(), last.plus(1).start()))
    }

    fn depend(
        &mut self,
        source: Option<Source>,
        to: (usize, Edge),
        (color, line): (Option<Color>, Option<LineLook>),
    ) {
        if let Some(Source { end, offset }) = source {
            self.chart.dependencies.push(Dependency {
                from: end,
                to,
                offset,
                color,
                line,
            });
        }
    }

    fn happen(&mut self, index: usize, place: Place<'_>) -> Outcome {
        let start = match place {
            Place::At(when) => self.resolve_for_task(when)?,
            Place::By(reference) => {
                let (moment, _) = self.locate(reference)?;
                moment.plus_days(-i32::from(reference.edge == Edge::End))
            }
        };
        self.task(index)?.kind = TaskKind::Milestone;
        self.fix(index, Fixed::Load(DAY_SECONDS));
        self.fix(index, Fixed::Start(start));
        Ok(())
    }

    fn occur(&mut self, index: usize, from: &str, to: &str) -> Outcome {
        let (from, to) = (self.known(from)?, self.known(to)?);
        let spans = (self.chart.span(from), self.chart.span(to));
        if let (Some((start, _)), Some((_, end))) = spans {
            self.fix(index, Fixed::Start(start));
            self.fix(index, Fixed::End(end));
        }
        for end in [(from, Edge::Start), (to, Edge::End)] {
            let source = Source {
                end,
                offset: Offset::NONE,
            };
            self.depend(Some(source), (index, end.1), (None, None));
        }
        Ok(())
    }

    fn share_row(&mut self, index: usize, other: &str) -> Outcome {
        let other = self.known(other)?;
        if self.leads_to(other, index) {
            return Err("a task cannot share the row of itself".into());
        }
        self.task(index)?.row = Some(other);
        Ok(())
    }

    /// Whether `item` is, or is displayed on the row of, `goal`.
    fn leads_to(&self, item: usize, goal: usize) -> bool {
        let shared = |item: &usize| match &self.chart.items[*item] {
            Item::Task(task) => task.row,
            _ => None,
        };
        let chain = std::iter::successors(Some(item), shared);
        chain.take(self.chart.items.len()).any(|item| item == goal)
    }

    fn worker(&mut self, name: &str) -> usize {
        let known = self
            .chart
            .workers
            .iter()
            .position(|worker| worker.name == name);
        known.unwrap_or_else(|| {
            self.chart.workers.push(Worker {
                name: name.to_owned(),
                calendar: Default::default(),
            });
            self.chart.workers.len() - 1
        })
    }

    /// Reads `Alice:50%`.
    fn assign(&mut self, index: usize, text: &str) -> Outcome {
        let (name, percent) = match text.rsplit_once(':') {
            Some((name, percent)) => {
                let percent = percent.trim().trim_end_matches('%').trim();
                let percent = percent
                    .parse::<i32>()
                    .ok()
                    .filter(|value| (1..=10_000).contains(value));
                let percent = percent.ok_or_else(|| format!("{text:?} is no share of work"))?;
                (name.trim(), percent)
            }
            None => (text.trim(), 100),
        };
        let worker = self.worker(name);
        let task = self.task(index)?;
        task.workers.retain(|(known, _)| *known != worker);
        task.workers.push((worker, percent));
        Ok(())
    }

    fn describe_worker(&mut self, name: Option<&str>, phrases: Vec<ResourcePhrase<'_>>) -> Outcome {
        let index = match name {
            Some(name) => self.worker(name.trim()),
            None => self.they.ok_or("no resource stands before \"they\"")?,
        };
        self.they = Some(index);
        phrases
            .into_iter()
            .try_for_each(|phrase| self.follow_worker(index, phrase))
    }

    fn follow_worker(&mut self, index: usize, phrase: ResourcePhrase<'_>) -> Outcome {
        let (days, opening) = match phrase {
            ResourcePhrase::WorksOn(task) => {
                let task = self.known_task(task)?;
                task.workers.push((index, 100));
                return Ok(());
            }
            ResourcePhrase::OffBefore(when) => {
                let day = self.resolve(when)?.day();
                self.chart.workers[index].calendar.off_before = Some(day);
                return Ok(());
            }
            ResourcePhrase::OffAfter(when) => {
                let day = self.resolve(when)?.day();
                self.chart.workers[index].calendar.off_after = Some(day);
                return Ok(());
            }
            ResourcePhrase::OffOn(day) => {
                let calendar = &mut self.chart.workers[index].calendar;
                calendar.set_weekday(day, Opening::Closed);
                return Ok(());
            }
            ResourcePhrase::Off(days) => (self.list_days(days)?, Opening::Closed),
            ResourcePhrase::On(days) => (self.list_days(days)?, Opening::Open),
        };
        let calendar = &mut self.chart.workers[index].calendar;
        days.into_iter()
            .for_each(|day| calendar.set_day(day, opening));
        Ok(())
    }

    fn list_days(&self, days: Days) -> Result<Vec<Day>, String> {
        let after = |first: Day, count: i32| {
            let open = (0..MOST_DAYS)
                .map(|days| first.plus(days))
                .filter(|day| self.chart.calendar.is_open(*day));
            let last = open.take(count.max(0) as usize).last();
            range(first, last.map_or(first, |last| last.plus(1)))
        };
        match days {
            Days::One(when) => Ok(vec![self.resolve(when)?.day()]),
            Days::Range(from, to) => range(self.resolve(from)?.day(), self.resolve(to)?.day()),
            Days::Following(when, count) => after(self.resolve(when)?.day(), count),
            Days::Then(count) => {
                let marked = self
                    .chart
                    .day_colors
                    .keys()
                    .chain(self.chart.day_names.keys());
                let last = marked.copied().max().unwrap_or(self.chart.origin());
                after(last.max(self.chart.origin()), count)
            }
        }
    }

    fn describe_days(&mut self, days: Days, phrases: Vec<DayPhrase<'_>>) -> Outcome {
        let days = self.list_days(days)?;
        for phrase in phrases {
            match phrase {
                DayPhrase::Opened(opening, task) => {
                    let calendar = self.calendar(task);
                    days.iter().for_each(|day| calendar.set_day(*day, opening));
                }
                DayPhrase::Colored(color) => {
                    let color = self.color(color)?;
                    self.chart
                        .day_colors
                        .extend(days.iter().map(|day| (*day, color)));
                }
                DayPhrase::Named(name) => {
                    let names = days.iter().map(|day| (*day, name.to_owned()));
                    self.chart.day_names.extend(names);
                }
            }
        }
        Ok(())
    }

    fn describe_weekday(&mut self, day: Weekday, phrases: Vec<DayPhrase<'_>>) -> Outcome {
        for phrase in phrases {
            match phrase {
                DayPhrase::Opened(opening, task) => self.calendar(task).set_weekday(day, opening),
                DayPhrase::Colored(color) => {
                    let color = self.color(color)?;
                    self.chart.weekday_colors.insert(day, color);
                }
                DayPhrase::Named(_) => return Err("only dates can have a name".into()),
            }
        }
        Ok(())
    }

    /// The calendar of the project, or the exceptions of one task.
    fn calendar(&mut self, task: Option<&str>) -> &mut super::calendar::Calendar {
        match task {
            Some(task) => self.chart.exceptions.entry(task.to_owned()).or_default(),
            None => &mut self.chart.calendar,
        }
    }

    fn add_vertical_separator(&mut self, side: Side, place: Place<'_>) -> Outcome {
        let day = match place {
            Place::At(when) => self.resolve(when)?.day(),
            Place::By(reference) => self.locate(reference)?.0.day(),
        };
        self.chart
            .separators
            .insert(day.plus(i32::from(side == Side::After)));
        Ok(())
    }

    fn add_hours(&mut self, from: i32, to: i32) -> Outcome {
        let last = self.chart.hours.last().map_or(0, |(_, to)| *to);
        if from < last || to <= from {
            return Err("working hours have to follow each other within a day".into());
        }
        self.chart.hours.push((from, to));
        Ok(())
    }

    fn print(&mut self, from: When, to: When) -> Outcome {
        let (from, to) = (self.resolve(from)?.day(), self.resolve(to)?.day());
        if to < from {
            return Err("the printed period ends before it starts".into());
        }
        self.chart.print = Some((from, to));
        Ok(())
    }

    fn set_scale(
        &mut self,
        scale: PrintScale,
        label: Option<WeekLabel>,
        zoom: Option<f64>,
    ) -> Outcome {
        self.chart.scale = scale;
        self.chart.week_label = label.unwrap_or(self.chart.week_label);
        self.chart.zoom = match zoom {
            Some(zoom) if !(0.01..=100.).contains(&zoom) => {
                return Err(format!("zoom {zoom} is not between 0.01 and 100"));
            }
            Some(zoom) => zoom,
            None => self.chart.zoom,
        };
        Ok(())
    }
}

fn range(from: Day, to: Day) -> Result<Vec<Day>, String> {
    if to.0.saturating_sub(from.0) > MOST_DAYS {
        return Err("a period cannot last more than 20 years".into());
    }
    Ok((from.0..=to.0).map(Day).collect())
}
