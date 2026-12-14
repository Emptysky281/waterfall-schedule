//! Date helpers and Chinese formatting.

use jiff::Span;
use jiff::civil::{Date, Weekday};

const WEEKDAYS: [&str; 7] = ["一", "二", "三", "四", "五", "六", "日"];

pub fn days(n: i64) -> Span {
    Span::new().days(n)
}

/// Signed number of days from `a` to `b` (`b - a`).
pub fn days_between(a: Date, b: Date) -> i64 {
    a.until(b).map(|s| i64::from(s.get_days())).unwrap_or(0)
}

pub fn today() -> Date {
    jiff::ZonedDateTime::now().date()
}

pub fn monday_of(d: Date) -> Date {
    d.saturating_sub(days(i64::from(d.weekday().to_monday_zero_offset())))
}

/// "一" … "日"
pub fn weekday_cn(d: Date) -> &'static str {
    WEEKDAYS[d.weekday().to_monday_zero_offset() as usize]
}

pub fn is_weekend(d: Date) -> bool {
    matches!(d.weekday(), Weekday::Saturday | Weekday::Sunday)
}

/// "12月3日"
pub fn month_day(d: Date) -> String {
    format!("{}月{}日", d.month(), d.day())
}

/// "12月3日 周三"
pub fn month_day_weekday(d: Date) -> String {
    format!("{} 周{}", month_day(d), weekday_cn(d))
}

/// "2026年12月3日 周三"
pub fn full(d: Date) -> String {
    format!("{}年{}", d.year(), month_day_weekday(d))
}

/// What a search query can match for a date: "2026-12-03 2026年12月3日 周三".
pub fn search_text(d: Date) -> String {
    format!("{d} {}", full(d))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(s: &str) -> Date {
        s.parse().unwrap()
    }

    #[test]
    fn monday() {
        assert_eq!(monday_of(date("2026-12-02")), date("2026-11-30"));
        assert_eq!(monday_of(date("2026-11-30")), date("2026-11-30"));
        assert_eq!(monday_of(date("2026-12-06")), date("2026-11-30"));
    }

    #[test]
    fn formatting() {
        assert_eq!(month_day_weekday(date("2026-12-02")), "12月2日 周三");
        assert_eq!(full(date("2027-01-03")), "2027年1月3日 周日");
        assert!(is_weekend(date("2026-12-05")));
        assert!(!is_weekend(date("2026-12-04")));
    }
}
