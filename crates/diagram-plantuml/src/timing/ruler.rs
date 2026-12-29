//! Where times are on the axis. Translated from PlantUML MIT timingdiagram.TimingRuler.
//! Copyright 2009-2024 Arnaud Roques.
use super::time::{Format, Instant};
use std::collections::BTreeSet;

const STEP: f64 = 50.;
/// Wider than this, the steps of an axis without a scale stand for more time.
const COMFORTABLE_WIDTH: f64 = 4000.;
const LARGEST_WIDTH: f64 = 100_000.;
const MOST_TICKS: usize = 1000;

#[derive(Default)]
pub(super) struct Ruler {
    times: BTreeSet<Instant>,
    /// How many pixels so much time takes.
    pub scale: Option<(Instant, f64)>,
    pub format: Format,
}

/// The axis of a whole diagram.
pub(super) struct Rule {
    pub times: Vec<Instant>,
    first: f64,
    last: f64,
    /// The time between two ticks, and their distance in pixels.
    unit: f64,
    pub step: f64,
    is_scaled: bool,
    pub format: Format,
}

impl Ruler {
    /// Whether the time was not on the axis before.
    pub fn add(&mut self, time: Instant, format: Format) -> bool {
        if format != Format::Decimal {
            self.format = format;
        }
        self.times.insert(time)
    }

    pub fn is_empty(&self) -> bool {
        self.times.is_empty()
    }

    pub fn finish(&self) -> Rule {
        let zero = Instant::default();
        let mut times = self.times.clone();
        let has_both_signs = times.first() < Some(&zero) && times.last() > Some(&zero);
        if times.is_empty() || has_both_signs {
            times.insert(zero);
        }
        let times: Vec<Instant> = times.into_iter().collect();
        let first = times.first().map_or(0., |time| time.value());
        let last = times.last().map_or(0., |time| time.value());
        let step = self.scale.map_or(STEP, |(_, pixels)| pixels);
        let unit = match self.scale {
            Some((unit, _)) => unit.value(),
            None => find_unit(&times),
        };
        let width = |unit: f64| ((last - first) / unit + 1.) * step;
        let limit = match self.scale {
            None if unit == 1. => COMFORTABLE_WIDTH,
            _ => LARGEST_WIDTH,
        };
        let unit = if width(unit) > limit {
            (1. + step * (last - first) / limit).round().max(unit)
        } else {
            unit
        };
        Rule {
            times,
            first,
            last,
            unit,
            step,
            is_scaled: self.scale.is_some(),
            format: self.format.clone(),
        }
    }
}

/// The largest whole number of which all times are multiples.
fn find_unit(times: &[Instant]) -> f64 {
    let sizes = times.iter().map(|time| time.whole().abs());
    let common = sizes.fold(0, |mut a, mut b| {
        while b != 0 {
            (a, b) = (b, a % b);
        }
        a
    });
    common.max(1) as f64
}

impl Rule {
    pub fn width(&self) -> f64 {
        ((self.last - self.first) / self.unit + 1.) * self.step
    }

    pub fn place(&self, time: Instant) -> f64 {
        self.place_value(time.value())
    }

    pub fn place_value(&self, time: f64) -> f64 {
        (time - self.first) / self.unit * self.step
    }

    fn count_steps(&self) -> usize {
        let whole = self.last.trunc() - self.first.trunc();
        (1 + (whole / self.unit) as usize).min(MOST_TICKS)
    }

    /// The vertical lines behind the players.
    pub fn grid(&self) -> impl Iterator<Item = f64> {
        (0..=self.count_steps()).map(|index| index as f64 * self.step)
    }

    /// The ticks of the axis, from the first time that is not negative on.
    pub fn ticks(&self) -> Vec<f64> {
        let first = self.times.iter().find(|time| time.value() >= 0.);
        let first = first.map_or(0., |time| self.place(*time));
        (0..=MOST_TICKS)
            .map(|index| first + index as f64 * self.step)
            .take_while(|x| *x <= self.width())
            .collect()
    }

    /// The times written below an axis without named times.
    pub fn labels(&self) -> Vec<Instant> {
        let whole = |time: &Instant| Instant::of_seconds(time.whole());
        let all: BTreeSet<Instant> = if self.is_scaled {
            let first = self.first as i64;
            let times = (0..=self.count_steps())
                .map(|index| first.saturating_add((self.unit * index as f64) as i64));
            times.map(Instant::of_seconds).collect()
        } else {
            self.times.iter().map(whole).collect()
        };
        let zero = Instant::default();
        let has_both_signs = all.first() < Some(&zero) && all.last() > Some(&zero);
        let zero = has_both_signs.then_some(zero);
        all.into_iter()
            .chain(zero)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(times: &[&str], scale: Option<(&str, f64)>) -> Rule {
        let mut ruler = Ruler {
            scale: scale.map(|(time, pixels)| (Instant::read(time).unwrap(), pixels)),
            ..Ruler::default()
        };
        for time in times {
            ruler.add(Instant::read(time).unwrap(), Format::Decimal);
        }
        ruler.finish()
    }

    #[test]
    fn should_find_a_step_that_fits_all_times() {
        // given
        let rule = rule(&["0", "100", "250", "400"], None);
        // when
        let places = rule.times.iter().map(|time| rule.place(*time));
        // then
        assert_eq!(places.collect::<Vec<_>>(), [0., 100., 250., 400.]);
        assert_eq!(rule.width(), 450.);
        assert_eq!(rule.ticks().len(), 10);
    }

    #[test]
    fn should_include_zero_between_negative_and_positive_times() {
        // given
        let rule = rule(&["-50", "100"], None);
        // when
        let labels: Vec<_> = rule.labels().iter().map(Instant::to_string).collect();
        // then
        assert!(labels.contains(&"0".to_owned()));
        assert_eq!(rule.ticks()[0], 50.);
    }

    #[test]
    fn should_stay_within_a_width_whatever_the_times() {
        for rule in [
            rule(&["1", "1000000"], None),
            rule(&["7", "7000000000"], None),
            rule(&["0", "1000000000000"], Some(("1", 100.))),
        ] {
            // when
            let width = rule.width();
            // then
            assert!(width <= LARGEST_WIDTH + 200., "{width}");
            assert!(rule.grid().count() <= MOST_TICKS + 1);
        }
    }
}
