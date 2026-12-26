//! All interface text, so that another language needs a change in one place only.

pub const APP_NAME: &str = "Qaraoke";

/// The greeting at midnight, above the year.
pub const HAPPY_NEW_YEAR: &str = "สวัสดีปีใหม่";

/// The time until the new year, such as 4:59.
pub fn time_left(seconds: u32) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}
