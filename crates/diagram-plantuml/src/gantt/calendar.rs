//! Open and closed days. Rules follow PlantUML MIT gantt.OpenClose. Copyright 2009-2024 Arnaud Roques.
use super::{
    syntax::Opening,
    time::{Day, Weekday},
};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default)]
pub(super) struct Calendar {
    weekdays: BTreeMap<Weekday, Opening>,
    days: BTreeMap<Day, Opening>,
    pub off_before: Option<Day>,
    pub off_after: Option<Day>,
}

impl Calendar {
    pub fn set_day(&mut self, day: Day, opening: Opening) {
        self.days.insert(day, opening);
    }

    pub fn set_weekday(&mut self, day: Weekday, opening: Opening) {
        self.weekdays.insert(day, opening);
    }

    pub fn with_exceptions(&self, exceptions: &Self) -> Self {
        let mut merged = self.clone();
        merged.weekdays.extend(&exceptions.weekdays);
        merged.days.extend(&exceptions.days);
        merged
    }

    pub fn is_open(&self, day: Day) -> bool {
        let before = self.off_before.is_some_and(|first| day < first);
        let after = self.off_after.is_some_and(|last| day > last);
        if before || after {
            return false;
        }
        let special = self.days.get(&day);
        let opening = special.or_else(|| self.weekdays.get(&day.weekday()));
        opening != Some(&Opening::Closed)
    }

    pub fn days_in_week(&self) -> i32 {
        let closed = self
            .weekdays
            .values()
            .filter(|opening| **opening == Opening::Closed);
        7 - closed.count() as i32
    }
}
