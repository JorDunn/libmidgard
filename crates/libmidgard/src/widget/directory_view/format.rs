//! The words for a size and a time.
//!
//! Lifted from `src/core/fs/format.rs` of `MidgardDesktop/skidbladnir` at
//! commit `536d6cc` (`MIT OR Apache-2.0`). Later fixes there do not reach this
//! copy by themselves.

use std::time::{SystemTime, UNIX_EPOCH};

/// A size in steps of 1024, with one decimal from KB on.
pub(super) fn size(bytes: u64) -> String {
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut size = bytes as f64 / 1024.0;
    let mut units = ["KB", "MB", "GB", "TB", "PB", "EB"].into_iter();
    let mut unit = units.next().unwrap_or_default();
    // From here on, one decimal would round up to 1024.0.
    while size >= 1023.95 {
        size /= 1024.0;
        unit = units.next().unwrap_or(unit);
    }
    format!("{size:.1} {unit}")
}

/// A time in UTC as `2026-08-10 09:41`, or nothing for one before 1970.
pub(super) fn date(time: SystemTime) -> String {
    let Ok(since) = time.duration_since(UNIX_EPOCH) else {
        return String::new();
    };
    let minutes = since.as_secs() / 60;
    let (year, month, day) = civil(minutes / (24 * 60));
    let (hour, minute) = (minutes / 60 % 24, minutes % 60);
    format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}")
}

/// The year, month and day that is this many days after 1970-01-01. This is
/// `civil_from_days` of
/// <http://howardhinnant.github.io/date_algorithms.html>.
fn civil(days: u64) -> (u64, u64, u64) {
    let days = days + 719_468;
    let era = days / 146_097;
    let of_era = days % 146_097;
    let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let shifted = (5 * of_year + 2) / 153;
    let day = of_year - (153 * shifted + 2) / 5 + 1;
    let month = if shifted < 10 {
        shifted + 3
    } else {
        shifted - 9
    };
    (year + era * 400 + u64::from(month <= 2), month, day)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn sizes_have_a_unit_that_keeps_them_short() {
        for (bytes, text) in [
            (0, "0 B"),
            (1023, "1023 B"),
            (1024, "1.0 KB"),
            (1024 * 1024 - 1, "1.0 MB"),
            (3 * 1024 * 1024, "3.0 MB"),
            (u64::MAX, "16.0 EB"),
        ] {
            assert_eq!(size(bytes), text);
        }
    }

    #[test]
    fn dates_are_in_utc() {
        for (seconds, text) in [
            (0, "1970-01-01 00:00"),
            (946_684_800, "2000-01-01 00:00"),
            (951_868_799, "2000-02-29 23:59"),
            (1_786_354_860, "2026-08-10 09:41"),
        ] {
            assert_eq!(date(UNIX_EPOCH + Duration::from_secs(seconds)), text);
        }
        assert_eq!(date(UNIX_EPOCH - Duration::from_secs(1)), "");
    }
}
