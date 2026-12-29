//! How deep participants are active, and the steps their activation boxes take down the page.
//! Translated from PlantUML MIT sequencediagram/teoz/{LiveBoxes,Stairs,Step}.
//! Copyright 2009-2024 Arnaud Roques.
use super::model::*;
use std::{cell::Cell, collections::HashMap};

/// Which life events tied to a message count for its level.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Future {
    WithoutActivations,
    WithoutEnds,
    Everything,
}

/// The events with the rows of their messages.
pub(super) struct History<'m> {
    pub events: &'m [Event],
    /// For each message, the first message of its row.
    rows: Vec<usize>,
    /// Steps taken since the last [`History::take_work`].
    work: Cell<usize>,
}

impl<'m> History<'m> {
    pub fn new(events: &'m [Event]) -> Self {
        let mut row = 0;
        let rows = events.iter().enumerate().map(|(index, event)| {
            if matches!(event.kind, EventKind::Message(_)) && !event.parallel {
                row = index;
            }
            row
        });
        Self {
            events,
            rows: rows.collect(),
            work: Cell::new(0),
        }
    }

    pub fn take_work(&self) -> usize {
        self.work.take()
    }

    fn life(&self, index: usize) -> Option<&'m LifeEvent> {
        self.work.set(self.work.get() + 1);
        match &self.events.get(index)?.kind {
            EventKind::Life(life) => Some(life),
            _ => None,
        }
    }

    pub fn message(&self, index: usize) -> Option<&'m Message> {
        match &self.events.get(index)?.kind {
            EventKind::Message(message) => Some(message),
            _ => None,
        }
    }

    fn is_note(&self, index: usize) -> bool {
        matches!(self.events[index].kind, EventKind::Note(_))
    }

    /// Whether `message` is `other` or stands beside it, later in the row.
    fn joins(&self, message: Option<usize>, other: Option<usize>) -> bool {
        let (Some(message), Some(other)) = (message, other) else {
            return false;
        };
        message == other || message > other && self.rows[message] == self.rows[other]
    }

    /// The life events that follow `message` and are tied to its row.
    fn tied(&self, message: usize) -> impl Iterator<Item = &'m LifeEvent> {
        let next = (message + 1..self.events.len()).take_while(move |index| {
            match &self.events[*index].kind {
                EventKind::Life(_) | EventKind::Note(_) => true,
                EventKind::Message(_) => self.rows[*index] == self.rows[message],
                _ => false,
            }
        });
        next.filter_map(|index| self.life(index))
            .filter(move |life| self.joins(life.message, Some(message)))
    }

    /// Whether `participant` is destroyed right after a message.
    fn ends(&self, index: usize, participant: usize) -> bool {
        let is_inner = self.message(index).is_some_and(|message| {
            message
                .from
                .participant()
                .and(message.to.participant())
                .is_some()
        });
        let next = (index + 1..self.events.len()).filter(|index| !self.is_note(*index));
        let mut lives = next.map_while(|index| self.life(index));
        is_inner && lives.any(|life| life.participant == participant && life.life == Life::Destroy)
    }

    fn find_shades(&self, index: usize, participant: usize) -> Option<Shades> {
        if let Some(LifeEvent {
            life: Life::Activate(shades),
            ..
        }) = self.life(index)
        {
            return Some(*shades);
        }
        self.message(index)?;
        let next = (index + 1..self.events.len()).filter(|index| !self.is_note(*index));
        let lives =
            next.map_while(|next| self.life(next).filter(|life| life.message == Some(index)));
        lives
            .filter(|life| life.participant == participant)
            .find_map(|life| match life.life {
                Life::Activate(shades) => Some(shades),
                _ => None,
            })
    }
}

/// Where the depth of a participant changes or may change.
#[derive(Clone, Copy, Debug)]
pub(super) struct Step {
    pub y: f64,
    pub level: usize,
    pub is_end: bool,
    pub shades: Shades,
}

/// The life of one participant.
#[derive(Debug, Default)]
pub(super) struct Lives {
    participant: usize,
    /// The level after each of its life events.
    levels: Vec<(usize, usize)>,
    pub deepest: usize,
    heights: HashMap<usize, f64>,
    /// How many events are at each height.
    taken: HashMap<u64, usize>,
}

impl Lives {
    pub fn new(history: &History<'_>, participant: usize) -> Self {
        let (mut level, mut running, mut deepest) = (0_usize, 0_i64, 0);
        let mut levels = Vec::new();
        for index in 0..history.events.len() {
            let Some(life) = history
                .life(index)
                .filter(|life| life.participant == participant)
            else {
                continue;
            };
            match life.life {
                Life::Create => continue,
                Life::Activate(_) => (level, running) = (level + 1, running + 1),
                Life::Deactivate | Life::Destroy => {
                    (level, running) = (level.saturating_sub(1), running - 1)
                }
            }
            deepest = deepest.max(running);
            levels.push((index, level));
        }
        Self {
            participant,
            levels,
            deepest: deepest.max(0) as usize,
            ..Self::default()
        }
    }

    /// How deep the participant is active at an event.
    pub fn level(&self, history: &History<'_>, (event, future): (usize, Future)) -> usize {
        let past = self.levels.partition_point(|(index, _)| *index <= event);
        let level = past.checked_sub(1).map_or(0, |last| self.levels[last].1);
        match &history.events[event].kind {
            EventKind::Message(message) if message.deals_with(self.participant) => {
                self.level_of_message(history, (event, future), level)
            }
            EventKind::Note(_) => self.level_of_note(history, (event, future), level),
            _ => level,
        }
    }

    fn level_of_message(
        &self,
        history: &History<'_>,
        (event, future): (usize, Future),
        start: usize,
    ) -> usize {
        let mut level = start;
        let (mut starts, mut ends) = (false, false);
        for life in history
            .tied(event)
            .filter(|life| life.participant == self.participant)
        {
            match life.life {
                Life::Activate(_) if future != Future::WithoutActivations => {
                    starts = true;
                    level += usize::from(!ends);
                }
                Life::Deactivate | Life::Destroy if future == Future::Everything => {
                    ends = true;
                    level = level.saturating_sub(usize::from(!starts));
                }
                _ => {}
            }
            if starts && ends {
                break;
            }
        }
        level
    }

    fn level_of_note(
        &self,
        history: &History<'_>,
        (event, future): (usize, Future),
        start: usize,
    ) -> usize {
        let next = (event + 1..history.events.len()).filter(|index| !history.is_note(*index));
        let lives = next.map_while(|index| history.life(index));
        let own =
            lives.filter(|life| life.participant == self.participant && life.message.is_some());
        own.fold(start, |level, life| match life.life {
            Life::Activate(_) if future != Future::WithoutActivations => level + 1,
            Life::Deactivate | Life::Destroy if future == Future::Everything => {
                level.saturating_sub(1)
            }
            _ => level,
        })
    }

    /// Remembers the height of an event. The end of an activation gives way to what is there already.
    pub fn place(&mut self, history: &History<'_>, (event, y): (usize, f64)) {
        let is_own = match &history.events[event].kind {
            EventKind::Message(message) => message.deals_with(self.participant),
            EventKind::Life(life) => life.participant == self.participant,
            _ => false,
        };
        if !is_own {
            return;
        }
        let is_end = history
            .life(event)
            .is_some_and(|life| life.life == Life::Deactivate);
        let is_taken = self.taken.get(&y.to_bits()).is_some_and(|count| *count > 0);
        let y = if is_end && is_taken { y + 5. } else { y };
        if let Some(old) = self.heights.insert(event, y) {
            self.taken
                .entry(old.to_bits())
                .and_modify(|count| *count -= 1);
        }
        *self.taken.entry(y.to_bits()).or_default() += 1;
    }

    /// The steps from where the participant appears down to the end of the page.
    pub fn find_steps(&self, history: &History<'_>, (start, end): (f64, f64)) -> Vec<Step> {
        let mut walk = Walk::default();
        let mut steps = Vec::new();
        for event in 0..history.events.len() {
            let Some(y) = walk.advance(self, history, event) else {
                continue;
            };
            walk.level = self.level(history, (event, Future::Everything));
            let step = Step {
                y: y.max(start),
                level: walk.level,
                is_end: history.ends(event, self.participant),
                shades: history
                    .find_shades(event, self.participant)
                    .unwrap_or_default(),
            };
            add_step(&mut steps, step);
        }
        add_step(
            &mut steps,
            Step {
                y: end,
                level: walk.level,
                is_end: false,
                shades: Shades::default(),
            },
        );
        steps
    }
}

fn add_step(steps: &mut Vec<Step>, step: Step) {
    if steps.last().is_none_or(|last| step.y >= last.y) {
        steps.push(step);
    }
}

/// Goes through all events and tells at which height each of them counts.
#[derive(Default)]
struct Walk {
    level: usize,
    y: Option<f64>,
    message: Option<usize>,
    starts: bool,
    ends: bool,
}

impl Walk {
    /// The height of the step at `event`, if it makes one.
    fn advance(&mut self, lives: &Lives, history: &History<'_>, event: usize) -> Option<f64> {
        if history.is_note(event) {
            self.start_row(None);
        }
        let own = lives.heights.get(&event).copied();
        match history.life(event) {
            Some(life) if self.y.is_some() && self.message.is_some() => {
                if life.participant != lives.participant {
                    return None;
                }
                self.follow(history, life, own);
            }
            _ => self.y = own,
        }
        if history.message(event).is_some() {
            if history.joins(Some(event), self.message) {
                return None;
            }
            self.start_row(Some(event));
        }
        self.y
    }

    fn start_row(&mut self, message: Option<usize>) {
        *self = Self {
            message,
            level: self.level,
            y: self.y,
            ..Self::default()
        };
    }

    /// Life events on the row of the last message share its height, unless one undoes another.
    fn follow(&mut self, history: &History<'_>, life: &LifeEvent, own: Option<f64>) {
        let (starts, ends) = (
            matches!(life.life, Life::Activate(_)),
            life.life == Life::Deactivate,
        );
        let is_on_row = history.joins(life.message, self.message);
        if !is_on_row || starts && self.ends || ends && self.starts {
            self.y = own;
        }
        self.starts |= starts;
        self.ends |= ends;
    }
}
