//! Days, moments and their names in the languages PlantUML knows.
//! Names follow PlantUML MIT I18nTimeData and GanttI18n. Copyright 2009-2024 Arnaud Roques.
pub(super) const DAY_SECONDS: i64 = 86_400;

/// Days since 1970-01-01.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct Day(pub i32);

/// Seconds since 1970-01-01.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Moment(pub i64);

/// 0 is Monday.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct Weekday(pub u8);

/// A year, a month from 1 to 12 and a day from 1 to 31.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Civil {
    pub year: i32,
    pub month: i32,
    pub day: i32,
}

impl Day {
    /// The day of a date, if the calendar has it.
    pub fn of(year: i32, month: i32, day: i32) -> Option<Self> {
        let valid = (1..=9999).contains(&year) && (1..=12).contains(&month) && day >= 1;
        let found = valid.then(|| Self(count_days(year, month, day)))?;
        (found.civil().month == month).then_some(found)
    }

    /// The reverse of [`count_days`], after the same source.
    pub fn civil(self) -> Civil {
        let shifted = i64::from(self.0) + 719_468;
        let era = shifted.div_euclid(146_097);
        let day_of_era = shifted.rem_euclid(146_097);
        let year_of_era =
            (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
        let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
        let shifted_month = (5 * day_of_year + 2) / 153;
        let month = if shifted_month < 10 {
            shifted_month + 3
        } else {
            shifted_month - 9
        };
        Civil {
            year: (year_of_era + era * 400 + i64::from(month <= 2)) as i32,
            month: month as i32,
            day: (day_of_year - (153 * shifted_month + 2) / 5 + 1) as i32,
        }
    }

    pub fn plus(self, days: i32) -> Self {
        Self(self.0.saturating_add(days))
    }

    pub fn start(self) -> Moment {
        self.at(0)
    }

    pub fn at(self, seconds: i32) -> Moment {
        Moment(i64::from(self.0) * DAY_SECONDS + i64::from(seconds))
    }

    pub fn weekday(self) -> Weekday {
        // 1970-01-01 was a Thursday.
        Weekday((self.0 + 3).rem_euclid(7) as u8)
    }

    /// The number of its week in its year, for weeks that start on `first`, where the first week
    /// of a year has at least `minimal` days in it.
    pub fn week_of_year(self, first: Weekday, minimal: i32) -> i32 {
        let civil = self.civil();
        let new_year = Self(count_days(civil.year, 1, 1));
        let offset = i32::from((new_year.weekday().0 + 7 - first.0) % 7);
        let start = if 7 - offset >= minimal {
            new_year.0 - offset
        } else {
            new_year.0 + 7 - offset
        };
        (self.0 - start).div_euclid(7) + 1
    }
}

/// Days from 1970-01-01, after Howard Hinnant's public "chrono-Compatible Low-Level Date Algorithms".
fn count_days(year: i32, month: i32, day: i32) -> i32 {
    let shifted_year = year - i32::from(month <= 2);
    let era = shifted_year.div_euclid(400);
    let year_of_era = shifted_year.rem_euclid(400);
    let shifted_month = if month > 2 { month - 3 } else { month + 9 };
    let day_of_year = (153 * shifted_month + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

impl Moment {
    pub fn day(self) -> Day {
        Day(self.0.div_euclid(DAY_SECONDS) as i32)
    }

    pub fn seconds_of_day(self) -> i32 {
        self.0.rem_euclid(DAY_SECONDS) as i32
    }

    pub fn plus_days(self, days: i32) -> Self {
        self.plus(i64::from(days) * DAY_SECONDS)
    }

    pub fn plus(self, seconds: i64) -> Self {
        Self(self.0.saturating_add(seconds))
    }
}

impl Weekday {
    /// By at least the first three letters of its English name.
    pub fn find(word: &str) -> Option<Self> {
        let prefixes = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"];
        let lower = word.to_ascii_lowercase();
        let found = prefixes.iter().position(|name| lower.starts_with(name))?;
        lower
            .chars()
            .all(char::is_alphabetic)
            .then_some(Self(found as u8))
    }
}

/// The month from 1 to 12 whose English name starts like `word`.
pub(super) fn find_month(word: &str) -> Option<i32> {
    let lower = word.to_ascii_lowercase();
    if !lower.chars().all(char::is_alphabetic) {
        return None;
    }
    let mut names = ENGLISH.months_short.split(' ');
    let found = names.position(|name| lower.starts_with(&name.to_ascii_lowercase()))?;
    Some(found as i32 + 1)
}

/// Lists are separated by spaces.
#[derive(Debug)]
pub(crate) struct Language {
    code: &'static str,
    weekdays: &'static str,
    weekdays_long: &'static str,
    months_short: &'static str,
    months: &'static str,
    /// Task, start, end, duration.
    pub columns: [&'static str; 4],
    /// Singular and plural of day, hour, minute, second; Russian has a third form for 2 to 4.
    units: [&'static str; 4],
    /// Between a count and its unit, and between two of those.
    joints: (&'static str, &'static str),
    none: &'static str,
    /// Around the number of a day.
    day_number: (&'static str, &'static str),
}

pub(crate) static ENGLISH: Language = Language {
    code: "en",
    weekdays: "Mo Tu We Th Fr Sa Su",
    weekdays_long: "Monday Tuesday Wednesday Thursday Friday Saturday Sunday",
    months_short: "Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec",
    months: "January February March April May June July August September October November December",
    columns: ["Task", "Start", "End", "Duration"],
    units: ["day days", "hour hours", "minute minutes", "second seconds"],
    joints: (" ", ", "),
    none: "none",
    day_number: ("Day ", ""),
};

static LANGUAGES: [Language; 7] = [
    Language {
        code: "de",
        weekdays: "Mo Di Mi Do Fr Sa So",
        weekdays_long: "Montag Dienstag Mittwoch Donnerstag Freitag Samstag Sonntag",
        months_short: "Jan Feb Mär Apr Mai Jun Jul Aug Sep Okt Nov Dez",
        months: "Januar Februar März April Mai Juni Juli August September Oktober November Dezember",
        columns: ["Aufgabe", "Start", "Ende", "Dauer"],
        units: [
            "Tag Tage",
            "Stunde Stunden",
            "Minute Minuten",
            "Sekunde Sekunden",
        ],
        joints: (" ", ", "),
        none: "keine",
        day_number: ("Tag ", ""),
    },
    Language {
        code: "es",
        weekdays: "lu ma mi ju vi sá do",
        weekdays_long: "lunes martes miércoles jueves viernes sábado domingo",
        months_short: "ene feb mar abr may jun jul ago sept oct nov dic",
        months: "enero febrero marzo abril mayo junio julio agosto septiembre octubre noviembre diciembre",
        columns: ["Tarea", "Inicio", "Fin", "Duración"],
        units: [
            "día días",
            "hora horas",
            "minuto minutos",
            "segundo segundos",
        ],
        joints: (" ", ", "),
        none: "ninguna",
        day_number: ("Día ", ""),
    },
    Language {
        code: "fr",
        weekdays: "lu ma me je ve sa di",
        weekdays_long: "lundi mardi mercredi jeudi vendredi samedi dimanche",
        months_short: "janv. févr. mars avr. mai juin juil. août sept. oct. nov. déc.",
        months: "janvier février mars avril mai juin juillet août septembre octobre novembre décembre",
        columns: ["Tâche", "Début", "Fin", "Durée"],
        units: [
            "jour jours",
            "heure heures",
            "minute minutes",
            "seconde secondes",
        ],
        joints: (" ", ", "),
        none: "aucune",
        day_number: ("Jour ", ""),
    },
    Language {
        code: "ja",
        weekdays: "月 火 水 木 金 土 日",
        weekdays_long: "月曜日 火曜日 水曜日 木曜日 金曜日 土曜日 日曜日",
        months_short: "1月 2月 3月 4月 5月 6月 7月 8月 9月 10月 11月 12月",
        months: "1月 2月 3月 4月 5月 6月 7月 8月 9月 10月 11月 12月",
        columns: ["タスク", "開始", "終了", "期間"],
        units: ["日", "時間", "分", "秒"],
        joints: ("", ""),
        none: "なし",
        day_number: ("", "日目"),
    },
    Language {
        code: "ko",
        weekdays: "월 화 수 목 금 토 일",
        weekdays_long: "월요일 화요일 수요일 목요일 금요일 토요일 일요일",
        months_short: "1월 2월 3월 4월 5월 6월 7월 8월 9월 10월 11월 12월",
        months: "1월 2월 3월 4월 5월 6월 7월 8월 9월 10월 11월 12월",
        columns: ["작업", "시작", "끝", "기간"],
        units: ["일", "시간", "분", "초"],
        joints: ("", ", "),
        none: "없음",
        day_number: ("", "일째"),
    },
    Language {
        code: "ru",
        weekdays: "пн вт ср чт пт сб вс",
        weekdays_long: "понедельник вторник среда четверг пятница суббота воскресенье",
        months_short: "янв. февр. март апр. май июнь июль авг. сент. окт. нояб. дек.",
        months: "январь февраль март апрель май июнь июль август сентябрь октябрь ноябрь декабрь",
        columns: ["Задача", "Начало", "Окончание", "Длительность"],
        units: [
            "день дней дня",
            "час часов часа",
            "минута минут минуты",
            "секунда секунд секунды",
        ],
        joints: (" ", ", "),
        none: "нет",
        day_number: ("День ", ""),
    },
    Language {
        code: "zh",
        weekdays: "周一 周二 周三 周四 周五 周六 周日",
        weekdays_long: "星期一 星期二 星期三 星期四 星期五 星期六 星期日",
        months_short: "1月 2月 3月 4月 5月 6月 7月 8月 9月 10月 11月 12月",
        months: "一月 二月 三月 四月 五月 六月 七月 八月 九月 十月 十一月 十二月",
        columns: ["任务", "开始", "结束", "持续时间"],
        units: ["天", "小时", "分钟", "秒"],
        joints: ("", ""),
        none: "无",
        day_number: ("第", "天"),
    },
];

impl Language {
    /// English when the language is unknown.
    pub fn find(code: &str) -> &'static Self {
        let wanted = LANGUAGES
            .iter()
            .find(|language| code.to_ascii_lowercase().starts_with(language.code));
        wanted.unwrap_or(&ENGLISH)
    }

    pub fn weekday(&self, day: Weekday) -> &'static str {
        pick(self.weekdays, day.0.into())
    }

    pub fn weekday_long(&self, day: Weekday) -> &'static str {
        pick(self.weekdays_long, day.0.into())
    }

    pub fn month_short(&self, month: i32) -> &'static str {
        pick(self.months_short, month as usize - 1)
    }

    pub fn month(&self, month: i32) -> &'static str {
        pick(self.months, month as usize - 1)
    }

    /// `Sep 20`, in the order of the language.
    pub fn month_and_day(&self, day: Day) -> String {
        let Civil { month, day, .. } = day.civil();
        let short = self.month_short(month);
        match self.code {
            "fr" => format!("{day} {short}"),
            "es" => format!("{day} de {short}"),
            "de" => format!("{day}. {short}"),
            "ja" => format!("{short}/{day}日"),
            "ko" => format!("{short} {day}일"),
            "ru" => format!("{day} {}", self.month(month)),
            "zh" => format!("{short}{day}日"),
            _ => format!("{short} {day}"),
        }
    }

    pub fn day_number(&self, number: i32) -> String {
        let (before, after) = self.day_number;
        format!("{before}{number}{after}")
    }

    /// `2 days, 3 hours`.
    pub fn duration(&self, seconds: i64) -> String {
        let counts = [
            seconds / DAY_SECONDS,
            seconds % DAY_SECONDS / 3600,
            seconds % 3600 / 60,
            seconds % 60,
        ];
        let parts: Vec<_> = counts
            .iter()
            .zip(self.units)
            .filter(|(count, _)| **count > 0)
            .map(|(count, unit)| format!("{count}{}{}", self.joints.0, inflect(unit, *count)))
            .collect();
        if parts.is_empty() {
            return self.none.to_owned();
        }
        parts.join(self.joints.1)
    }
}

fn pick(names: &'static str, index: usize) -> &'static str {
    names.split(' ').nth(index).unwrap_or("")
}

fn inflect(unit: &'static str, count: i64) -> &'static str {
    let forms = unit.split(' ').count();
    let few = (2..=4).contains(&(count % 10)) && !(12..=14).contains(&(count % 100));
    match forms {
        3 if count % 10 == 1 && count % 100 != 11 => pick(unit, 0),
        3 if few => pick(unit, 2),
        3 => pick(unit, 1),
        2 if count > 1 => pick(unit, 1),
        _ => pick(unit, 0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_convert_dates_both_ways() {
        for (date, days) in [
            ((1970, 1, 1), 0),
            ((2000, 2, 29), 11_016),
            ((1, 1, 1), -719_162),
            ((9999, 12, 31), 2_932_896),
        ] {
            // given
            let (year, month, day) = date;
            // when
            let found = Day::of(year, month, day).unwrap();
            // then
            assert_eq!(found.0, days);
            assert_eq!(found.civil(), Civil { year, month, day });
        }
        assert_eq!(Day::of(2021, 2, 29), None);
    }

    #[test]
    fn should_number_weeks_like_the_iso_calendar() {
        // given
        let days = [(2020, 12, 31), (2021, 1, 4), (2024, 9, 23)];
        // when
        let weeks = days.map(|(year, month, day)| {
            Day::of(year, month, day)
                .unwrap()
                .week_of_year(Weekday(0), 4)
        });
        // then
        assert_eq!(weeks, [53, 1, 39]);
    }

    #[test]
    fn should_write_durations_in_words() {
        // given
        let languages = ["en", "ru", "ja"].map(Language::find);
        // when
        let words = languages.map(|language| language.duration(3 * DAY_SECONDS + 3600));
        // then
        assert_eq!(words, ["3 days, 1 hour", "3 дня, 1 час", "3日1時間"]);
    }
}
