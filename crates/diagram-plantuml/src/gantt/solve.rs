//! When a task starts and ends, given what is known and when work can be done.
//! Rules follow PlantUML MIT gantt.solver, gantt.ngm and gantt.core.TaskImpl. Copyright 2009-2024 Arnaud Roques.
use super::{
    calendar::Calendar,
    model::TaskKind,
    time::{DAY_SECONDS, Day, Moment, Weekday},
};
use std::collections::BTreeSet;

/// Days a search for working time may cross.
const HORIZON: i32 = 20 * 366;

/// A fact about a task; its load is in seconds of work.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Fixed {
    Start(Moment),
    End(Moment),
    Load(i64),
}

/// Adds `fact` to the two that are remembered. An earlier, later start stays.
pub(super) fn remember(facts: &[Fixed], fact: Fixed) -> Vec<Fixed> {
    let is_same = |known: &Fixed| std::mem::discriminant(known) == std::mem::discriminant(&fact);
    let known = facts.iter().find(|known| is_same(known));
    let fact = match (known, fact) {
        (Some(Fixed::Start(before)), Fixed::Start(now)) => Fixed::Start(now.max(*before)),
        _ => fact,
    };
    let others = facts.iter().filter(|known| !is_same(known)).copied();
    let all: Vec<_> = others.chain([fact]).collect();
    all[all.len().saturating_sub(2)..].to_vec()
}

pub(super) struct Plan<'c> {
    pub calendar: Calendar,
    pub hours: &'c [(i32, i32)],
    pub pauses: BTreeSet<Day>,
    pub weekly_pauses: BTreeSet<Weekday>,
    pub workers: Vec<(&'c Calendar, i32)>,
}

impl Plan<'_> {
    pub fn is_paused(&self, day: Day) -> bool {
        self.pauses.contains(&day) || self.weekly_pauses.contains(&day.weekday())
    }

    /// Work done per second of an open hour of `day`: 1 for one full worker.
    pub fn rate(&self, day: Day) -> f64 {
        if self.is_paused(day) || !self.calendar.is_open(day) {
            return 0.;
        }
        if self.workers.is_empty() {
            return 1.;
        }
        let present = self
            .workers
            .iter()
            .filter(|(calendar, _)| calendar.is_open(day));
        present.map(|(_, percent)| f64::from(*percent) / 100.).sum()
    }

    pub fn solve(&self, facts: &[Fixed], kind: TaskKind) -> (Moment, Moment) {
        let start = facts.iter().find_map(|fact| match fact {
            Fixed::Start(start) => Some(*start),
            _ => None,
        });
        let end = facts.iter().find_map(|fact| match fact {
            Fixed::End(end) => Some(*end),
            _ => None,
        });
        let load = facts.iter().find_map(|fact| match fact {
            Fixed::Load(load) => Some(*load),
            _ => None,
        });
        let load = load.unwrap_or(DAY_SECONDS);
        let start = match (start, end) {
            (Some(start), _) => start,
            (None, Some(end)) => self.go_back(end, load),
            (None, None) => Moment(0),
        };
        let end = end.unwrap_or_else(|| self.go_on(start, load));
        match kind {
            TaskKind::Bar => (self.skip_closed(start), end),
            TaskKind::Milestone => (start, end),
        }
    }

    fn skip_closed(&self, start: Moment) -> Moment {
        (0..HORIZON)
            .map(|days| start.plus_days(days))
            .find(|moment| self.rate(moment.day()) > 0.)
            .unwrap_or(start)
    }

    /// The spans of `day` in which work is done.
    fn windows(&self, day: Day) -> Vec<(Moment, Moment)> {
        if self.hours.is_empty() {
            return vec![(day.start(), day.plus(1).start())];
        }
        let hours = self.hours.iter();
        hours
            .map(|(from, to)| (day.at(*from), day.at(*to)))
            .collect()
    }

    /// When `load` is done after `start`.
    fn go_on(&self, start: Moment, load: i64) -> Moment {
        let mut left = load as f64;
        if left <= 0. {
            return start;
        }
        for days in 0..HORIZON {
            let day = start.day().plus(days);
            let rate = self.rate(day);
            let windows = if rate > 0. {
                self.windows(day)
            } else {
                Vec::new()
            };
            for (from, to) in windows {
                let from = from.max(start);
                let done = (to.0 - from.0).max(0) as f64 * rate;
                if done >= left {
                    return from.plus((left / rate).round() as i64);
                }
                left -= done;
            }
        }
        start.plus(load)
    }

    /// When work has to start for `load` to be done at `end`.
    fn go_back(&self, end: Moment, load: i64) -> Moment {
        let mut left = load as f64;
        if left <= 0. {
            return end;
        }
        let last = end.plus(-1).day();
        for days in 0..HORIZON {
            let day = last.plus(-days);
            let rate = self.rate(day);
            let windows = if rate > 0. {
                self.windows(day)
            } else {
                Vec::new()
            };
            for (from, to) in windows.into_iter().rev() {
                let to = to.min(end);
                let done = (to.0 - from.0).max(0) as f64 * rate;
                if done >= left {
                    return to.plus(-((left / rate).round() as i64));
                }
                left -= done;
            }
        }
        end.plus(-load)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gantt::syntax::Opening;

    fn plan(calendar: Calendar) -> Plan<'static> {
        Plan {
            calendar,
            hours: &[],
            pauses: BTreeSet::new(),
            weekly_pauses: BTreeSet::new(),
            workers: Vec::new(),
        }
    }

    #[test]
    fn should_work_around_a_closed_weekend() {
        // given
        let mut calendar = Calendar::default();
        calendar.set_weekday(Weekday(5), Opening::Closed);
        calendar.set_weekday(Weekday(6), Opening::Closed);
        let thursday = Day(0);
        let facts = [Fixed::Start(thursday.start()), Fixed::Load(3 * DAY_SECONDS)];
        // when
        let (start, end) = plan(calendar).solve(&facts, TaskKind::Bar);
        // then
        assert_eq!((start.day(), end.day()), (Day(0), Day(5)));
    }

    #[test]
    fn should_count_back_from_a_fixed_end() {
        // given
        let facts = [Fixed::Load(2 * DAY_SECONDS), Fixed::End(Day(10).start())];
        // when
        let (start, _) = plan(Calendar::default()).solve(&facts, TaskKind::Bar);
        // then
        assert_eq!(start.day(), Day(8));
    }

    #[test]
    fn should_keep_the_two_latest_facts() {
        // given
        let facts = [Fixed::Start(Moment(5)), Fixed::Load(7)];
        // when
        let ended = remember(&facts, Fixed::End(Moment(9)));
        let started = remember(&facts, Fixed::Start(Moment(3)));
        // then
        assert_eq!(ended, [Fixed::Load(7), Fixed::End(Moment(9))]);
        assert_eq!(started, [Fixed::Load(7), Fixed::Start(Moment(5))]);
    }
}
