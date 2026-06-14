use std::time::{SystemTime, UNIX_EPOCH};

pub fn current_date_string() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    unix_secs_to_date(secs)
}

fn is_leap(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}

fn unix_secs_to_date(secs: u64) -> String {
    let mut days = (secs / 86400) as i64;
    let mut year = 1970i32;
    loop {
        let dim = if is_leap(year) { 366i64 } else { 365i64 };
        if days < dim {
            break;
        }
        days -= dim;
        year += 1;
    }
    let month_lengths: [i64; 12] = if is_leap(year) {
        [31, 29, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
    } else {
        [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
    };
    let mut month = 1u32;
    for &ml in &month_lengths {
        if days < ml {
            break;
        }
        days -= ml;
        month += 1;
    }
    let day = days + 1;
    format!("{:04}-{:02}-{:02}", year, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn epoch_is_1970_01_01() {
        assert_eq!(unix_secs_to_date(0), "1970-01-01");
    }

    #[test]
    fn known_date_2026_06_09() {
        // 1970..2026 = 56 years; leap years 1972..2024 = 14 → 56*365+14 = 20454 days to 2026-01-01
        // Jan(31)+Feb(28)+Mar(31)+Apr(30)+May(31) = 151 days; Jun 9 = day index 159
        // Total: 20454+159 = 20613 days * 86400 = 1780963200 secs
        assert_eq!(unix_secs_to_date(1780963200), "2026-06-09");
    }

    #[test]
    fn leap_year_feb_29() {
        // 2024-02-29: 2024 is a leap year
        // days to 2024: 1970..2024 = 54 years, leap years: 1972,1976,...,2020 = 13
        // 54*365 + 13 = 19710 + 13 = 19723 to start of 2024
        // Jan(31) + 29 days = 60 days into 2024 → day index 59
        // Total days = 19723 + 59 = 19782 * 86400 = 1709164800
        assert_eq!(unix_secs_to_date(1709164800), "2024-02-29");
    }

    #[test]
    fn current_date_string_is_nonempty() {
        let s = current_date_string();
        assert_eq!(s.len(), 10);
        assert_eq!(s.chars().nth(4), Some('-'));
        assert_eq!(s.chars().nth(7), Some('-'));
    }

    #[test]
    fn current_date_string_no_x_placeholders() {
        let s = current_date_string();
        assert!(!s.contains('x'));
    }
}
