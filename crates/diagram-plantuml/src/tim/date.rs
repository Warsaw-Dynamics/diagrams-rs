//! Dates in UTC, by the pattern letters of Java's SimpleDateFormat that PlantUML documents.

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const DAYS: [&str; 7] = [
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
];

/// Formatting panics on widths far beyond this.
const WIDEST_FIELD: usize = 100;

struct Moment {
    year: i64,
    month: usize,
    day: i64,
    weekday: usize,
    second_of_day: i64,
    /// The last day of its week, in seconds since the epoch.
    saturday: i64,
}

/// Formats seconds since the Unix epoch. Text between single quotes is copied.
pub(super) fn format(pattern: &str, seconds: i64) -> String {
    let moment = Moment::new(seconds);
    let mut text = String::new();
    let mut rest = pattern;
    while let Some(ch) = rest.chars().next() {
        if ch == '\'' {
            let quoted = &rest[1..];
            let end = quoted.find('\'').unwrap_or(quoted.len());
            text.push_str(if end == 0 { "'" } else { &quoted[..end] });
            rest = quoted.get(end + 1..).unwrap_or("");
            // A doubled quote inside quoted text is a quote.
            if end > 0 && rest.starts_with('\'') {
                text.push('\'');
            }
            continue;
        }
        let length = rest.len() - rest.trim_start_matches(ch).len();
        let count = length / ch.len_utf8();
        match moment.field(ch, count) {
            Some(field) => text.push_str(&field),
            None => text.push_str(&rest[..length]),
        }
        rest = &rest[length..];
    }
    text
}

impl Moment {
    /// Days to a civil date, by Howard Hinnant's published algorithm.
    fn new(seconds: i64) -> Self {
        let seconds = seconds.clamp(-60_000_000_000, 250_000_000_000);
        let days = seconds.div_euclid(86_400);
        let shifted = days + 719_468;
        let era = shifted.div_euclid(146_097);
        let day_of_era = shifted.rem_euclid(146_097);
        let year_of_era =
            (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
        let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
        let from_march = (5 * day_of_year + 2) / 153;
        let month = (from_march + 2) % 12;
        Self {
            year: year_of_era + era * 400 + i64::from(month < 2),
            month: month as usize,
            day: day_of_year - (153 * from_march + 2) / 5 + 1,
            weekday: days.rem_euclid(7) as usize,
            second_of_day: seconds.rem_euclid(86_400),
            saturday: (days + (2 - days).rem_euclid(7)) * 86_400,
        }
    }

    /// Java's `YYYY`: a week belongs to the year of its Saturday, as in the United States.
    fn week_year(&self) -> i64 {
        Self::new(self.saturday).year
    }

    fn field(&self, letter: char, count: usize) -> Option<String> {
        let hour = self.second_of_day / 3600;
        let width = count.min(WIDEST_FIELD);
        let digits = |value: i64| Some(format!("{value:0width$}"));
        match letter {
            'y' if count == 2 => Some(format!("{:02}", self.year.rem_euclid(100))),
            'Y' if count == 2 => Some(format!("{:02}", self.week_year().rem_euclid(100))),
            'Y' => digits(self.week_year()),
            'y' | 'u' => digits(self.year),
            'M' if count >= 4 => Some(MONTHS[self.month].to_owned()),
            'M' if count == 3 => Some(MONTHS[self.month][..3].to_owned()),
            'M' => digits(self.month as i64 + 1),
            'd' => digits(self.day),
            'E' if count >= 4 => Some(DAYS[self.weekday].to_owned()),
            'E' => Some(DAYS[self.weekday][..3].to_owned()),
            'H' => digits(hour),
            'h' => digits((hour + 11) % 12 + 1),
            'm' => digits(self.second_of_day / 60 % 60),
            's' => digits(self.second_of_day % 60),
            'S' => digits(0),
            'a' => Some(if hour < 12 { "AM" } else { "PM" }.to_owned()),
            'z' => Some("UTC".to_owned()),
            'Z' => Some("+0000".to_owned()),
            'X' => Some("Z".to_owned()),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_format_moments_before_and_after_the_epoch() {
        for (pattern, seconds, expected) in [
            ("yyyy-MM-dd HH:mm:ss", 1_798_336_800, "2026-12-27 02:00:00"),
            (
                "EEE d MMM yy, h 'o''clock' a",
                951_782_400,
                "Tue 29 Feb 00, 12 o'clock AM",
            ),
            ("YYYY YY yyyy", 1_798_336_800 - 86_400, "2026 26 2026"),
            ("YYYY YY yyyy", 1_798_336_800, "2027 27 2026"),
            ("EEEE MMMM", -1, "Wednesday December"),
        ] {
            // given
            let moment = seconds;
            // when
            let text = format(pattern, moment);
            // then
            assert_eq!(text, expected);
        }
    }
}
