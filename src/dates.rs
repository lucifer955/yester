//! Dates as people type and read them.

use anyhow::{Result, anyhow};
use chrono::{Duration, NaiveDate};

/// Parse `today`, `yesterday`, `-N` (N days ago) or `YYYY-MM-DD`.
pub fn parse(input: &str, today: NaiveDate) -> Result<NaiveDate> {
    let input = input.trim();
    let days_ago = match input.to_ascii_lowercase().as_str() {
        "today" => Some(0),
        "yesterday" => Some(1),
        other => other.strip_prefix('-').and_then(|n| n.parse::<u32>().ok()),
    };
    match days_ago {
        Some(days) => today.checked_sub_signed(Duration::days(days.into())),
        None => input.parse().ok(),
    }
    .ok_or_else(|| anyhow!("'{input}' is not a date. Use today, yesterday, -3 or 2026-12-31."))
}

/// `Today`, `Yesterday` or `Friday 25 December`.
pub fn friendly(date: NaiveDate, today: NaiveDate) -> String {
    match (today - date).num_days() {
        0 => "Today".to_string(),
        1 => "Yesterday".to_string(),
        _ => date.format("%A %-d %B").to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_formats() {
        let date = |s: &str| s.parse::<NaiveDate>().unwrap();
        let today = date("2026-12-15");
        assert_eq!(parse("today", today).unwrap(), today);
        assert_eq!(parse("Yesterday", today).unwrap(), date("2026-12-14"));
        assert_eq!(parse("-7", today).unwrap(), date("2026-12-08"));
        assert_eq!(parse("2026-01-02", today).unwrap(), date("2026-01-02"));
        assert!(parse("tomorrowish", today).is_err());
        assert!(parse("-4000000000", today).is_err());

        assert_eq!(friendly(today, today), "Today");
        assert_eq!(friendly(date("2026-12-14"), today), "Yesterday");
        assert_eq!(friendly(date("2026-12-04"), today), "Friday 4 December");
    }
}
