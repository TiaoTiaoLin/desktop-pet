//! Seasons and holidays from the real calendar. The season changes how the
//! garden and trails look and what Mochi finds; on a few holidays Mochi
//! greets you specially, decorates the garden and brings you a keepsake.
//! Below the equator the seasons flip (by your weather city, if you set one).

use std::time::Duration;

use chrono::{DateTime, Datelike, Local, NaiveDate};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};

use crate::settings::SettingsStore;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Season {
    Spring,
    Summer,
    Autumn,
    Winter,
}

impl Season {
    /// Meteorological seasons: whole months, flipped south of the equator.
    pub fn of(date: NaiveDate, lat: f64) -> Season {
        let north = match date.month() {
            3..=5 => Season::Spring,
            6..=8 => Season::Summer,
            9..=11 => Season::Autumn,
            _ => Season::Winter,
        };
        if lat >= 0.0 {
            return north;
        }
        match north {
            Season::Spring => Season::Autumn,
            Season::Summer => Season::Winter,
            Season::Autumn => Season::Spring,
            Season::Winter => Season::Summer,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Season::Spring => "spring",
            Season::Summer => "summer",
            Season::Autumn => "autumn",
            Season::Winter => "winter",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Holiday {
    NewYear,
    SpringFestival,
    Halloween,
    Christmas,
}

impl Holiday {
    pub fn name(self) -> &'static str {
        match self {
            Holiday::NewYear => "New Year's Day",
            Holiday::SpringFestival => "Spring Festival (Chinese New Year)",
            Holiday::Halloween => "Halloween",
            Holiday::Christmas => "Christmas",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Holiday::NewYear => "🎆",
            Holiday::SpringFestival => "🧧",
            Holiday::Halloween => "🎃",
            Holiday::Christmas => "🎄",
        }
    }

    /// Mochi's own hello when the AI can't write one.
    pub fn hello(self, chinese: bool) -> &'static str {
        match (self, chinese) {
            (Holiday::NewYear, false) => "Happy New Year! A whole new year of adventures together~",
            (Holiday::SpringFestival, false) => "Happy Spring Festival! I hung up red lanterns in the garden~",
            (Holiday::Halloween, false) => "Happy Halloween! Boo! …did I scare you? The pumpkins are glowing~",
            (Holiday::Christmas, false) => "Merry Christmas! I put little lights in the garden for you~",
            (Holiday::NewYear, true) => "新年快乐！新的一年也要一起去冒险哦～",
            (Holiday::SpringFestival, true) => "春节快乐！我在花园里挂了红灯笼～",
            (Holiday::Halloween, true) => "万圣节快乐！嘿！……吓到你了吗？南瓜都亮起来啦～",
            (Holiday::Christmas, true) => "圣诞快乐！我在花园里挂了小彩灯～",
        }
    }
}

/// The first day of the Spring Festival (lunar new year), by year.
const SPRING_FESTIVAL: &[(i32, u32, u32)] = &[
    (2025, 1, 29),
    (2026, 2, 17),
    (2027, 2, 6),
    (2028, 1, 26),
    (2029, 2, 13),
    (2030, 2, 3),
    (2031, 1, 23),
    (2032, 2, 11),
    (2033, 1, 31),
    (2034, 2, 19),
    (2035, 2, 8),
    (2036, 1, 28),
];

impl Holiday {
    pub fn on(date: NaiveDate) -> Option<Holiday> {
        let (y, m, d) = (date.year(), date.month(), date.day());
        if SPRING_FESTIVAL.iter().any(|&(fy, fm, fd)| (fy, fm, fd) == (y, m, d)) {
            return Some(Holiday::SpringFestival);
        }
        match (m, d) {
            (1, 1) => Some(Holiday::NewYear),
            (10, 31) => Some(Holiday::Halloween),
            (12, 24) | (12, 25) => Some(Holiday::Christmas),
            _ => None,
        }
    }
}

/// What the windows need to dress up for today.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Today {
    pub season: Season,
    pub holiday: Option<Holiday>,
    /// Shelby the traveling snail is visiting the garden today.
    pub snail: bool,
    /// A critter friend visiting the garden today.
    pub visitor: Option<Visitor>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Visitor {
    pub id: &'static str,
    pub name: &'static str,
    pub icon: &'static str,
}

/// Today's date, where a day runs from 5 am (like the daily hello).
pub fn date(now: DateTime<Local>) -> NaiveDate {
    (now - chrono::Duration::hours(5)).date_naive()
}

/// Your weather city's latitude, or the northern hemisphere.
pub fn latitude(app: &AppHandle) -> f64 {
    app.state::<SettingsStore>().get().place.map_or(1.0, |p| p.lat)
}

/// The season right now.
pub fn current(app: &AppHandle) -> Season {
    Season::of(date(Local::now()), latitude(app))
}

pub fn today(app: &AppHandle) -> Today {
    let date = date(Local::now());
    let adventure = app.state::<crate::adventure::Adventure>();
    Today {
        season: Season::of(date, latitude(app)),
        holiday: Holiday::on(date),
        snail: adventure.snail_here(date),
        visitor: adventure.visitor(date).map(|c| Visitor { id: c.id, name: c.name, icon: c.icon }),
    }
}

/// A line for the chat, so Mochi knows the time of year.
pub fn chat_line(app: &AppHandle) -> String {
    let t = today(app);
    match t.holiday {
        Some(h) => format!("It's {} now, and today is {}.", t.season.name(), h.name()),
        None => format!("It's {} now.", t.season.name()),
    }
}

#[tauri::command]
pub fn season_today(app: AppHandle) -> Today {
    today(&app)
}

/// Tells the windows when the day (and so maybe the season, a holiday or
/// Shelby's visit) changes, and lets the garden show the snail.
pub fn spawn(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut last: Option<Today> = None;
        loop {
            app.state::<crate::adventure::Adventure>().set_latitude(latitude(&app));
            let now = today(&app);
            if last != Some(now) {
                let _ = app.emit("season", now);
                let guest = now.snail || now.visitor.is_some();
                let _ = app.state::<crate::pet::PetHandle>().tx.send(crate::pet::Cmd::Visitor(guest));
                if now.snail {
                    app.state::<crate::adventure::Adventure>().snail_arrived(&app);
                }
                if now.visitor.is_some() {
                    app.state::<crate::adventure::Adventure>().friend_arrived(&app);
                }
                last = Some(now);
            }
            tokio::time::sleep(Duration::from_secs(30)).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    #[test]
    fn seasons_flip_below_the_equator() {
        assert_eq!(Season::of(day(2026, 12, 10), 31.2), Season::Winter);
        assert_eq!(Season::of(day(2026, 12, 10), -33.9), Season::Summer);
        assert_eq!(Season::of(day(2026, 4, 1), 31.2), Season::Spring);
        assert_eq!(Season::of(day(2026, 4, 1), -33.9), Season::Autumn);
        assert_eq!(Season::of(day(2026, 9, 1), 0.0), Season::Autumn);
    }

    #[test]
    fn holidays_fall_on_their_days() {
        assert_eq!(Holiday::on(day(2027, 1, 1)), Some(Holiday::NewYear));
        assert_eq!(Holiday::on(day(2027, 2, 6)), Some(Holiday::SpringFestival));
        assert_eq!(Holiday::on(day(2026, 10, 31)), Some(Holiday::Halloween));
        assert_eq!(Holiday::on(day(2026, 12, 24)), Some(Holiday::Christmas));
        assert_eq!(Holiday::on(day(2026, 12, 25)), Some(Holiday::Christmas));
        assert_eq!(Holiday::on(day(2026, 12, 10)), None);
    }

    #[test]
    fn a_late_night_is_still_the_holiday() {
        use chrono::TimeZone;
        let late = Local.with_ymd_and_hms(2027, 1, 1, 2, 0, 0).unwrap();
        assert_eq!(Holiday::on(date(late)), None, "2 am on Jan 1 still belongs to Dec 31");
        let evening = Local.with_ymd_and_hms(2026, 12, 25, 23, 0, 0).unwrap();
        assert_eq!(Holiday::on(date(evening)), Some(Holiday::Christmas));
    }
}
