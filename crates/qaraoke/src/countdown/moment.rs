//! What the countdown shows at a time.

use std::time::Duration;

use jiff::{SignedDuration, ZonedDateTime, civil::Date, tz::TimeZone};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moment {
    /// The time left, in whole seconds, while it is small.
    Small { seconds: u32 },
    /// One of the last seconds, which fills the screen.
    Number(u32),
    /// The new year, in the Buddhist calendar, is here.
    Greeting { year: i16 },
}

impl Moment {
    /// Whether nothing else can be seen.
    pub fn fills_screen(self) -> bool {
        !matches!(self, Self::Small { .. })
    }
}

/// The time left when the small countdown starts.
const SMALL: Duration = Duration::from_secs(5 * 60);

/// The time left when the numbers start to fill the screen.
const NUMBERS: Duration = Duration::from_secs(10);

/// How long the greeting stays, and with it the pause of a song.
pub const GREETING: Duration = Duration::from_secs(15);

/// Years that the Buddhist calendar is ahead.
const BUDDHIST: i16 = 543;

/// Gives `None` when it is not the time for a countdown.
///
/// It depends on the time and its time zone alone, so a computer that slept and a clock that was
/// changed need nothing special.
pub fn moment(now: &ZonedDateTime) -> Option<Moment> {
    if since_new_year(now)? < GREETING {
        let year = now.year() + BUDDHIST;
        return Some(Moment::Greeting { year });
    }
    let next = start_of_year(now.year() + 1, now.time_zone())?;
    let left = now.duration_until(&next).unsigned_abs();
    if left > SMALL {
        return None;
    }
    // A second counts until it is over, so that the last number is 1.
    let seconds = left.as_secs_f64().ceil() as u32;
    if left <= NUMBERS {
        Some(Moment::Number(seconds))
    } else {
        Some(Moment::Small { seconds })
    }
}

/// How long it is until the numbers start.
pub fn until_numbers(now: &ZonedDateTime) -> Option<SignedDuration> {
    let next = start_of_year(now.year() + 1, now.time_zone())?;
    let numbers = SignedDuration::try_from(NUMBERS).ok()?;
    now.duration_until(&next).checked_sub(numbers)
}

/// How old the year is.
pub fn since_new_year(now: &ZonedDateTime) -> Option<Duration> {
    let start = start_of_year(now.year(), now.time_zone())?;
    Some(now.duration_since(&start).unsigned_abs())
}

/// Gives `None` for a year that the calendar of the computer does not reach.
fn start_of_year(year: i16, zone: &TimeZone) -> Option<ZonedDateTime> {
    let day = Date::new(year, 1, 1).ok()?;
    day.to_zoned_datetime(zone.clone()).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(time: &str) -> Option<Moment> {
        moment(&time.parse().unwrap())
    }

    fn in_bangkok(time: &str) -> Option<Moment> {
        at(&format!("{time}[Asia/Bangkok]"))
    }

    fn greeting(year: i16) -> Option<Moment> {
        Some(Moment::Greeting { year })
    }

    #[test]
    fn the_small_time_shows_from_five_minutes_before_midnight() {
        for (time, expected) in [
            ("2026-12-31T23:54:59.999", None),
            ("2026-12-31T23:55:00", Some(300)),
            ("2026-12-31T23:55:00.001", Some(300)),
            ("2026-12-31T23:55:01", Some(299)),
            ("2026-12-31T23:59:49.999", Some(11)),
        ] {
            let expected = expected.map(|seconds| Moment::Small { seconds });
            assert_eq!(in_bangkok(time), expected, "{time}");
        }
    }

    #[test]
    fn the_last_ten_seconds_are_numbers() {
        for (time, number) in [
            ("23:59:50", 10),
            ("23:59:50.999", 10),
            ("23:59:51", 9),
            ("23:59:59", 1),
            ("23:59:59.999999999", 1),
        ] {
            let shown = in_bangkok(&format!("2026-12-31T{time}"));
            assert_eq!(shown, Some(Moment::Number(number)), "{time}");
        }
    }

    #[test]
    fn the_greeting_stays_for_fifteen_seconds() {
        assert_eq!(in_bangkok("2027-01-01T00:00:00"), greeting(2570));
        assert_eq!(in_bangkok("2027-01-01T00:00:14.999"), greeting(2570));
        assert_eq!(in_bangkok("2027-01-01T00:00:15"), None);
    }

    #[test]
    fn the_year_comes_from_the_date() {
        assert_eq!(in_bangkok("2030-01-01T00:00:01"), greeting(2573));
    }

    #[test]
    fn the_age_of_the_year_starts_at_midnight() {
        let since = |time: &str| since_new_year(&time.parse().unwrap());
        let at_midnight = since("2027-01-01T00:00:00[Asia/Bangkok]");
        assert_eq!(at_midnight, Some(Duration::ZERO));
        let later = since("2027-01-01T00:00:02.5[Asia/Bangkok]");
        assert_eq!(later, Some(Duration::from_millis(2500)));
    }

    #[test]
    fn midnight_of_another_day_is_nothing_special() {
        for time in [
            "2026-12-30T23:59:55",
            "2026-12-31T00:00:05",
            "2026-11-30T23:59:55",
            "2027-01-02T00:00:05",
            "2026-07-01T12:00:00",
        ] {
            assert_eq!(in_bangkok(time), None, "{time}");
        }
    }

    #[test]
    fn midnight_is_the_one_of_the_time_zone() {
        let now: jiff::Timestamp = "2026-12-31T16:59:55Z".parse().unwrap();
        let shown =
            ["Asia/Bangkok", "Asia/Tokyo", "UTC"].map(|zone| moment(&now.in_tz(zone).unwrap()));
        assert_eq!(shown, [Some(Moment::Number(5)), None, None]);
    }

    #[test]
    fn a_time_zone_can_be_half_an_hour_off() {
        for (time, shown) in [
            ("2026-12-31T18:29:55Z", Some(Moment::Number(5))),
            ("2026-12-31T18:30:00Z", greeting(2570)),
        ] {
            let now: jiff::Timestamp = time.parse().unwrap();
            let now = now.in_tz("Asia/Kolkata").unwrap();
            assert_eq!(moment(&now), shown, "{time}");
        }
    }

    #[test]
    fn the_last_year_that_exists_does_not_panic() {
        assert_eq!(at("9999-12-30T12:00:00[UTC]"), None);
        assert_eq!(at("-009999-01-02T12:00:00[UTC]"), None);
    }
}
