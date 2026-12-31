//! Dates and times in words, written with the same letters as in Obsidian: `YYYY-MM-DD`.
//!
//! Swift: string(from:format:) in MarkdownTemplate.swift

use js_sys::{Date, Object, Reflect};

/// A point in time, as the clock on the wall shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Moment {
    pub year: i32,
    /// From 1 to 12.
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
    /// Of the month and the day of the week, in the language of the user.
    pub names: Names,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Names {
    pub month: String,
    pub short_month: String,
    pub day: String,
    pub short_day: String,
}

/// The longest first, because `MM` also begins with `M`.
const UNITS: [&str; 26] = [
    "YYYY", "GGGG", "gggg", "MMMM", "dddd", "DDDD", "MMM", "ddd", "YY", "MM", "DD", "WW", "ww", "HH", "hh", "mm", "ss",
    "M", "D", "W", "w", "H", "h", "m", "s", "A",
];

impl Moment {
    pub fn now() -> Self {
        let date = Date::new_0();
        let language = leptos::prelude::window().navigator().language().unwrap_or_else(|| "en".to_owned());
        let name = |unit: &str, length: &str| {
            let options = Object::new();
            let _ = Reflect::set(&options, &unit.into(), &length.into());
            String::from(date.to_locale_date_string(&language, &options))
        };
        Self {
            year: date.get_full_year() as i32,
            month: date.get_month() + 1,
            day: date.get_date(),
            hour: date.get_hours(),
            minute: date.get_minutes(),
            second: date.get_seconds(),
            names: Names {
                month: name("month", "long"),
                short_month: name("month", "short"),
                day: name("weekday", "long"),
                short_day: name("weekday", "short"),
            },
        }
    }

    /// `[words]` in brackets stay as they are, and so does everything that is no unit.
    pub fn format(&self, format: &str) -> String {
        let (mut written, mut rest) = (String::new(), format);
        while let Some(first) = rest.chars().next() {
            if let Some((words, after)) = rest.strip_prefix('[').and_then(|rest| rest.split_once(']')) {
                written.push_str(words);
                rest = after;
            } else if let Some(unit) = UNITS.iter().find(|unit| rest.starts_with(**unit)) {
                written.push_str(&self.unit(unit));
                rest = &rest[unit.len()..];
            } else if first == 'a' {
                written.push_str(&self.unit("A"));
                rest = &rest[1..];
            } else {
                written.push(first);
                rest = &rest[first.len_utf8()..];
            }
        }
        written
    }

    fn unit(&self, unit: &str) -> String {
        let hour = if self.hour.is_multiple_of(12) { 12 } else { self.hour % 12 };
        let two = |number: u32| format!("{number:02}");
        match unit {
            "YYYY" => format!("{:04}", self.year),
            "YY" => two(self.year.rem_euclid(100).unsigned_abs()),
            "GGGG" | "gggg" => format!("{:04}", self.week().0),
            "WW" | "ww" => two(self.week().1),
            "W" | "w" => self.week().1.to_string(),
            "MMMM" => self.names.month.clone(),
            "MMM" => self.names.short_month.clone(),
            "MM" => two(self.month),
            "M" => self.month.to_string(),
            "dddd" => self.names.day.clone(),
            "ddd" => self.names.short_day.clone(),
            "DDDD" => format!("{:03}", day_of_year(self.year, self.month, self.day)),
            "DD" => two(self.day),
            "D" => self.day.to_string(),
            "HH" => two(self.hour),
            "H" => self.hour.to_string(),
            "hh" => two(hour),
            "h" => hour.to_string(),
            "mm" => two(self.minute),
            "m" => self.minute.to_string(),
            "ss" => two(self.second),
            "s" => self.second.to_string(),
            _ => if self.hour < 12 { "AM" } else { "PM" }.to_owned(),
        }
    }

    /// The week by the rules of ISO 8601, and the year that it belongs to: the first week has the first Thursday.
    fn week(&self) -> (i32, u32) {
        let day = day_of_year(self.year, self.month, self.day);
        let week = (day + 10 - weekday(self.year, self.month, self.day)) / 7;
        if week == 0 {
            (self.year - 1, weeks_in(self.year - 1))
        } else if week > weeks_in(self.year) {
            (self.year + 1, 1)
        } else {
            (self.year, week)
        }
    }
}

const fn is_leap(year: i32) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

fn day_of_year(year: i32, month: u32, day: u32) -> u32 {
    let days = [31, if is_leap(year) { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    days.iter().take(month.saturating_sub(1) as usize).sum::<u32>() + day
}

/// From 1 for Monday to 7 for Sunday.
fn weekday(year: i32, month: u32, day: u32) -> u32 {
    let before = year - 1;
    let days = before * 365 + before / 4 - before / 100 + before / 400 + day_of_year(year, month, day) as i32;
    (days - 1).rem_euclid(7).unsigned_abs() + 1
}

fn weeks_in(year: i32) -> u32 {
    let is_long = weekday(year, 1, 1) == 4 || weekday(year, 12, 31) == 4;
    if is_long { 53 } else { 52 }
}

#[cfg(test)]
pub(super) fn sample(year: i32, month: u32, day: u32) -> Moment {
    let name = |name: &str| name.to_owned();
    let names = Names { month: name("März"), short_month: name("Mär"), day: name("Montag"), short_day: name("Mo") };
    Moment { year, month, day, hour: 15, minute: 4, second: 5, names }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_dates_as_other_note_apps_do() {
        let moment = sample(2026, 3, 9);
        let written = |format| moment.format(format);
        assert_eq!(written("YYYY-MM-DD"), "2026-03-09");
        assert_eq!(written("dddd, D. MMMM YYYY"), "Montag, 9. März 2026");
        assert_eq!(written("ddd D MMM YY"), "Mo 9 Mär 26");
        assert_eq!(written("H:mm:ss h A"), "15:04:05 3 PM");
        assert_eq!(written("YYYY/[Week] WW"), "2026/Week 11");
        assert_eq!(written("DDDD [open"), "068 [open");
    }

    #[test]
    fn weeks_begin_and_end_the_year_as_the_standard_says() {
        let week = |year, month, day| sample(year, month, day).week();
        assert_eq!(week(2026, 12, 31), (2026, 53));
        assert_eq!(week(2027, 1, 3), (2026, 53));
        assert_eq!(week(2027, 1, 4), (2027, 1));
        assert_eq!(week(2024, 12, 30), (2025, 1));
        assert_eq!(week(2021, 1, 1), (2020, 53));
        assert_eq!((weekday(2026, 12, 31), weekday(2027, 1, 3)), (4, 7));
    }
}
