//! When a campaign may send: its working days and daily window, in its own timezone.

use laravel::time::{Timestamp, ToSpan, civil};

#[derive(Debug, Clone)]
pub struct Window {
    pub timezone: String,
    /// ISO weekdays, 1 = Monday.
    pub days: Vec<i8>,
    pub start: civil::Time,
    pub end: civil::Time,
}

pub fn parse_time(text: &str) -> Option<civil::Time> {
    let (hour, minute) = text.trim().split_once(':')?;
    civil::Time::new(hour.parse().ok()?, minute.parse().ok()?, 0, 0).ok()
}

impl Window {
    pub fn new(timezone: &str, days: Vec<i8>, start: &str, end: &str) -> Self {
        Self {
            timezone: timezone.to_owned(),
            days,
            start: parse_time(start).unwrap_or(civil::Time::constant(9, 0, 0, 0)),
            end: parse_time(end).unwrap_or(civil::Time::constant(17, 0, 0, 0)),
        }
    }

    fn sends_on(&self, date: civil::Date) -> bool {
        self.days.contains(&date.weekday().to_monday_one_offset())
    }

    /// The earliest moment at or after `at` inside the window. Falls back to `at` itself if
    /// the window can never open (no working days, or start after end).
    pub fn next_open(&self, at: Timestamp) -> Timestamp {
        let Ok(zoned) = at.in_tz(&self.timezone) else { return at };

        if self.days.is_empty() || self.start >= self.end {
            return at;
        }

        let mut date = zoned.date();
        let time = zoned.time();

        for offset in 0..14 {
            if offset > 0 {
                date = date.tomorrow().unwrap_or(date);
            }
            if !self.sends_on(date) {
                continue;
            }
            if offset == 0 && time >= self.end {
                continue;
            }

            let opens = if offset == 0 && time >= self.start {
                time
            } else {
                self.start
            };
            if let Ok(moment) = date.to_datetime(opens).in_tz(&self.timezone) {
                return moment.timestamp();
            }
        }

        at
    }

    /// `days` sending days after `at`, at the same time of day. Without working days it
    /// counts calendar days.
    pub fn add_working_days(&self, at: Timestamp, days: i32) -> Timestamp {
        let Ok(zoned) = at.in_tz(&self.timezone) else {
            return at + (i64::from(days.max(0)) * 24).hours();
        };
        let mut date = zoned.date();
        let mut left = days.max(0);
        let mut guard = 0;
        while left > 0 && guard < 400 {
            date = date.tomorrow().unwrap_or(date);
            guard += 1;
            if self.days.is_empty() || self.sends_on(date) {
                left -= 1;
            }
        }
        date.to_datetime(zoned.time())
            .in_tz(&self.timezone)
            .map(|moment| moment.timestamp())
            .unwrap_or(at)
    }

    pub fn is_open(&self, at: Timestamp) -> bool {
        self.next_open(at) == at
    }

    /// When today's window (in the campaign's timezone) began, for counting today's sends.
    pub fn day_start(&self, at: Timestamp) -> Timestamp {
        at.in_tz(&self.timezone)
            .ok()
            .and_then(|zoned| zoned.start_of_day().ok())
            .map(|start| start.timestamp())
            .unwrap_or_else(|| at - 24.hours())
    }
}
