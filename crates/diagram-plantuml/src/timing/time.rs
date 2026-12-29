//! Points of time and how they are written. Translated from PlantUML MIT timingdiagram.TimingFormat.
//! Copyright 2009-2024 Arnaud Roques.
use crate::gantt::time::{Day, ENGLISH, Moment};

const UNIT: i64 = 1_000_000;
const LARGEST: i64 = 1_000_000_000_000;

/// A time in millionths of the diagram's unit; dates and clock times count seconds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct Instant(i64);

impl Instant {
    /// Reads a number such as `-12.5`; `None` when it is none or unreasonably large.
    pub fn read(text: &str) -> Option<Self> {
        let digits = text.strip_prefix(['-', '+']).unwrap_or(text);
        let (whole, fraction) = digits.split_once('.').unwrap_or((digits, ""));
        let is_number = |text: &str| text.bytes().all(|byte| byte.is_ascii_digit());
        if whole.len() + fraction.len() == 0 || !is_number(whole) || !is_number(fraction) {
            return None;
        }
        let whole = if whole.is_empty() { "0" } else { whole };
        let whole: i64 = whole.parse().ok().filter(|whole| *whole <= LARGEST)?;
        let fraction: String = fraction.chars().chain("000000".chars()).take(6).collect();
        let size = whole * UNIT + fraction.parse::<i64>().ok()?;
        Some(Self(if text.starts_with('-') { -size } else { size }))
    }

    pub const fn of_seconds(seconds: i64) -> Self {
        Self(seconds.saturating_mul(UNIT))
    }

    pub fn plus(self, other: Self) -> Self {
        let limit = LARGEST * UNIT;
        Self(self.0.saturating_add(other.0).clamp(-limit, limit))
    }

    /// `None` when the product is unreasonably large.
    pub fn times(self, count: i64) -> Option<Self> {
        let product = self.0.checked_mul(count)?;
        (product.abs() <= LARGEST * UNIT).then_some(Self(product))
    }

    pub fn value(self) -> f64 {
        self.0 as f64 / UNIT as f64
    }

    /// Without what is behind the point.
    pub fn whole(self) -> i64 {
        self.0 / UNIT
    }
}

impl std::fmt::Display for Instant {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}", self.value())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) enum Format {
    #[default]
    Decimal,
    /// Hours, minutes and seconds.
    Clock,
    /// Month and day.
    Date,
    /// A pattern of Java's `SimpleDateFormat`.
    Pattern(String),
}

impl Format {
    pub fn write(&self, time: Instant) -> String {
        let seconds = time.whole();
        match self {
            Self::Decimal => time.to_string(),
            Self::Clock => format!(
                "{}:{:02}:{:02}",
                seconds / 3600,
                (seconds / 60 % 60).abs(),
                (seconds % 60).abs()
            ),
            Self::Date => fill_pattern("MM/dd", Moment(seconds)),
            Self::Pattern(pattern) => fill_pattern(pattern, Moment(seconds)),
        }
    }
}

/// Replaces the letters of `pattern` by the parts of `moment`; text in quotes stays.
fn fill_pattern(pattern: &str, moment: Moment) -> String {
    let mut filled = String::new();
    let mut rest = pattern;
    while let Some(first) = rest.chars().next() {
        if let Some(quoted) = rest.strip_prefix('\'') {
            let end = quoted.find('\'').unwrap_or(quoted.len());
            filled.push_str(if end == 0 { "'" } else { &quoted[..end] });
            rest = quoted.get(end + 1..).unwrap_or_default();
            continue;
        }
        let after = rest.trim_start_matches(first);
        let count = (rest.len() - after.len()) / first.len_utf8();
        match write_part(first, count, moment) {
            Some(part) => filled.push_str(&part),
            None => filled.push_str(&rest[..rest.len() - after.len()]),
        }
        rest = after;
    }
    filled
}

fn write_part(letter: char, count: usize, moment: Moment) -> Option<String> {
    const WEEKDAYS: [&str; 7] = [
        "Monday",
        "Tuesday",
        "Wednesday",
        "Thursday",
        "Friday",
        "Saturday",
        "Sunday",
    ];
    let count = count.min(20);
    let civil = moment.day().civil();
    let seconds = moment.seconds_of_day();
    let hours = seconds / 3600;
    let number = |value: i32| Some(format!("{value:0count$}"));
    match letter {
        'y' | 'Y' if count == 2 => number(civil.year % 100),
        'y' | 'Y' => number(civil.year),
        'M' | 'L' if count > 3 => Some(ENGLISH.month(civil.month).to_owned()),
        'M' | 'L' if count == 3 => Some(ENGLISH.month_short(civil.month).to_owned()),
        'M' | 'L' => number(civil.month),
        'd' => number(civil.day),
        'E' => {
            let name = WEEKDAYS[usize::from(moment.day().weekday().0)];
            Some(if count > 3 { name } else { &name[..3] }.to_owned())
        }
        'H' => number(hours),
        'k' => number(if hours == 0 { 24 } else { hours }),
        'K' => number(hours % 12),
        'h' => number(if hours % 12 == 0 { 12 } else { hours % 12 }),
        'm' => number(seconds / 60 % 60),
        's' => number(seconds % 60),
        'S' => number(0),
        'a' => Some(if hours < 12 { "AM" } else { "PM" }.to_owned()),
        _ => None,
    }
}

pub(super) fn of_day(day: Day) -> Instant {
    Instant::of_seconds(day.start().0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_read_and_write_numbers_exactly() {
        for (text, written) in [
            ("5", Some("5")),
            ("-0.1", Some("-0.1")),
            (".25", Some("0.25")),
            ("5.", Some("5")),
            ("1.2.3", None),
            ("-", None),
            ("99999999999999", None),
        ] {
            // when
            let read = Instant::read(text).map(|time| time.to_string());
            // then
            assert_eq!(read.as_deref(), written, "{text}");
        }
    }

    #[test]
    fn should_write_times_in_every_format() {
        // given
        let time = of_day(Day::of(2023, 7, 4).unwrap()).plus(Instant::of_seconds(3723));
        let pattern = |text: &str| Format::Pattern(text.to_owned());
        for (format, expected) in [
            (Format::Date, "07/04"),
            (pattern("YY-MM-dd"), "23-07-04"),
            (
                pattern("EEE d MMM yy, HH:mm 'o''clock"),
                "Tue 4 Jul 23, 01:02 oclock",
            ),
        ] {
            // when
            let written = format.write(time);
            // then
            assert_eq!(written, expected);
        }
        assert_eq!(Format::Clock.write(Instant::of_seconds(3723)), "1:02:03");
    }
}
