//! Gregorian and Jalali (Persian solar) calendars behind one interface.
//!
//! Dates are always stored as Gregorian `NaiveDate`. A `Calendar` only decides
//! what "month", "year" and "day of month" mean.

use chrono::{Datelike, Days, NaiveDate};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Calendar {
    #[default]
    Gregorian,
    Jalali,
}

/// First year after each change in the 33-year leap cycle. Valid for Jalali
/// years -61 to 3177, which covers every date the app can store.
const BREAKS: [i32; 20] = [
    -61, 9, 38, 199, 426, 686, 756, 818, 1111, 1181, 1210, 1635, 2060, 2097, 2192, 2262, 2324,
    2394, 2456, 3178,
];

struct YearInfo {
    /// Years since the last leap year; 0 means this one is a leap year.
    since_leap: i32,
    /// Day of March on which 1 Farvardin falls.
    march: i32,
}

fn year_info(jy: i32) -> YearInfo {
    let gy = jy + 621;
    let mut leap_j = -14;
    let mut jp = BREAKS[0];
    let mut jump = 0;
    for &jm in &BREAKS[1..] {
        jump = jm - jp;
        if jy < jm {
            break;
        }
        leap_j += jump / 33 * 8 + jump % 33 / 4;
        jp = jm;
    }
    let mut n = jy - jp;
    leap_j += n / 33 * 8 + (n % 33 + 3) / 4;
    if jump % 33 == 4 && jump - n == 4 {
        leap_j += 1;
    }
    let leap_g = gy / 4 - (gy / 100 + 1) * 3 / 4 - 150;
    let march = 20 + leap_j - leap_g;
    if jump - n < 6 {
        n = n - jump + (jump + 4) / 33 * 33;
    }
    let mut since_leap = ((n + 1) % 33 - 1) % 4;
    if since_leap == -1 {
        since_leap = 4;
    }
    YearInfo { since_leap, march }
}

fn jalali_new_year(jy: i32) -> Option<NaiveDate> {
    if !(BREAKS[0]..BREAKS[BREAKS.len() - 1]).contains(&jy) {
        return None;
    }
    NaiveDate::from_ymd_opt(jy + 621, 3, year_info(jy).march as u32)
}

pub fn is_jalali_leap(jy: i32) -> bool {
    year_info(jy).since_leap == 0
}

impl Calendar {
    /// Year, month (1-12) and day of month.
    pub fn ymd(self, date: NaiveDate) -> (i32, u32, u32) {
        match self {
            Calendar::Gregorian => (date.year(), date.month(), date.day()),
            Calendar::Jalali => {
                let mut jy = date.year() - 621;
                let mut start = jalali_new_year(jy).unwrap_or(date);
                if date < start {
                    jy -= 1;
                    start = jalali_new_year(jy).unwrap_or(date);
                }
                let day = (date - start).num_days() as u32;
                if day < 186 {
                    (jy, day / 31 + 1, day % 31 + 1)
                } else {
                    ((jy), (day - 186) / 30 + 7, (day - 186) % 30 + 1)
                }
            }
        }
    }

    pub fn date(self, year: i32, month: u32, day: u32) -> Option<NaiveDate> {
        match self {
            Calendar::Gregorian => NaiveDate::from_ymd_opt(year, month, day),
            Calendar::Jalali => {
                if !(1..=12).contains(&month) || day < 1 || day > self.days_in_month(year, month) {
                    return None;
                }
                let before = if month <= 7 { (month - 1) * 31 } else { 186 + (month - 7) * 30 };
                jalali_new_year(year)?.checked_add_days(Days::new((before + day - 1) as u64))
            }
        }
    }

    pub fn days_in_month(self, year: i32, month: u32) -> u32 {
        match self {
            Calendar::Gregorian => match month {
                2 if NaiveDate::from_ymd_opt(year, 2, 29).is_some() => 29,
                2 => 28,
                4 | 6 | 9 | 11 => 30,
                _ => 31,
            },
            Calendar::Jalali => match month {
                1..=6 => 31,
                12 if !is_jalali_leap(year) => 29,
                _ => 30,
            },
        }
    }

    /// `day` in the month `delta` months after `year`/`month`, clamped to that
    /// month's last day.
    pub fn month_day(self, year: i32, month: u32, delta: i32, day: u32) -> Option<NaiveDate> {
        let index = year * 12 + month as i32 - 1 + delta;
        let (y, m) = (index.div_euclid(12), index.rem_euclid(12) as u32 + 1);
        self.date(y, m, day.min(self.days_in_month(y, m)))
    }
}

/// Weekday with Sunday as 0, as the original stores it.
pub fn weekday(date: NaiveDate) -> u32 {
    date.weekday().num_days_from_sunday()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn g(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    #[test]
    fn known_dates() {
        for (jalali, gregorian) in [
            ((1403, 1, 1), g(2024, 3, 20)),
            ((1403, 12, 30), g(2025, 3, 20)),
            ((1404, 1, 1), g(2025, 3, 21)),
            ((1405, 10, 3), g(2026, 12, 24)),
            ((1357, 11, 22), g(1979, 2, 11)),
            ((1399, 12, 30), g(2021, 3, 20)),
            ((1348, 10, 11), g(1970, 1, 1)),
        ] {
            assert_eq!(Calendar::Jalali.ymd(gregorian), jalali);
            let (y, m, d) = jalali;
            assert_eq!(Calendar::Jalali.date(y, m, d), Some(gregorian));
        }
    }

    #[test]
    fn leap_years() {
        let leaps: Vec<i32> = (1395..1425).filter(|&y| is_jalali_leap(y)).collect();
        assert_eq!(leaps, [1395, 1399, 1403, 1408, 1412, 1416, 1420, 1424]);
        assert_eq!(Calendar::Jalali.date(1404, 12, 30), None);
    }

    #[test]
    fn every_day_round_trips_and_advances_by_one() {
        let mut date = g(1950, 1, 1);
        let mut previous = Calendar::Jalali.ymd(date.pred_opt().unwrap());
        while date.year() < 2150 {
            let (y, m, d) = Calendar::Jalali.ymd(date);
            assert_eq!(Calendar::Jalali.date(y, m, d), Some(date));
            let (py, pm, pd) = previous;
            let expected = if pd < Calendar::Jalali.days_in_month(py, pm) {
                (py, pm, pd + 1)
            } else if pm < 12 {
                (py, pm + 1, 1)
            } else {
                (py + 1, 1, 1)
            };
            assert_eq!((y, m, d), expected);
            previous = (y, m, d);
            date = date.succ_opt().unwrap();
        }
    }
}
