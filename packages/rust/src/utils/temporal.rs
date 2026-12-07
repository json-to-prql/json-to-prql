//! Dates, times and timestamps: checked by hand, and written as they were given.

fn digits(text: &[u8]) -> Option<u32> {
    if text.is_empty() || !text.iter().all(u8::is_ascii_digit) {
        return None;
    }
    Some(
        text.iter()
            .fold(0, |total, digit| total * 10 + u32::from(digit - b'0')),
    )
}

fn days_in(year: u32, month: u32) -> u32 {
    match month {
        2 if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// `YYYY-MM-DD`, a real calendar date.
pub(crate) fn is_date(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return false;
    }
    let (Some(year), Some(month), Some(day)) = (
        digits(&bytes[..4]),
        digits(&bytes[5..7]),
        digits(&bytes[8..]),
    ) else {
        return false;
    };
    (1..=12).contains(&month) && day >= 1 && day <= days_in(year, month)
}

/// `HH:MM`, `HH:MM:SS` or `HH:MM:SS.f` with one to six fractional digits.
pub(crate) fn is_time(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.len() < 5 || bytes[2] != b':' {
        return false;
    }
    let (Some(hours), Some(minutes)) = (digits(&bytes[..2]), digits(&bytes[3..5])) else {
        return false;
    };
    let mut seconds = 0;
    if bytes.len() > 5 {
        if bytes.len() < 8 || bytes[5] != b':' {
            return false;
        }
        let Some(value) = digits(&bytes[6..8]) else {
            return false;
        };
        seconds = value;
        if bytes.len() > 8 {
            let fraction = &bytes[9..];
            if bytes[8] != b'.' || fraction.len() > 6 || digits(fraction).is_none() {
                return false;
            }
        }
    }
    hours < 24 && minutes < 60 && seconds < 60
}

/// The length of the offset at the end of `time`: `Z` or `±HH:MM`. `None` when it is out of
/// range, 0 when there is no offset.
fn offset_length(time: &[u8]) -> Option<usize> {
    if time.last() == Some(&b'Z') {
        return Some(1);
    }
    let Some(start) = time.len().checked_sub(6) else {
        return Some(0);
    };
    let offset = &time[start..];
    if !matches!(offset[0], b'+' | b'-') || offset[3] != b':' {
        return Some(0);
    }
    let (Some(hours), Some(minutes)) = (digits(&offset[1..3]), digits(&offset[4..])) else {
        return Some(0);
    };
    (hours < 24 && minutes < 60).then_some(6)
}

/// `YYYY-MM-DDTHH:MM:SS[.f][Z|±HH:MM]`.
pub(crate) fn is_timestamp(value: &str) -> bool {
    let Some(separator) = value.find('T') else {
        return false;
    };
    let time = &value.as_bytes()[separator + 1..];
    let Some(offset) = offset_length(time) else {
        return false;
    };
    let time = &time[..time.len() - offset];
    // A timestamp always has seconds; a bare time may omit them.
    is_date(&value[..separator]) && time.len() >= 8 && std::str::from_utf8(time).is_ok_and(is_time)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_real_dates() {
        for value in [
            "2024-01-01",
            "2024-02-29",
            "2000-02-29",
            "1999-12-31",
            "0001-01-01",
            "2023-04-30",
        ] {
            assert!(is_date(value), "{value}");
        }
    }

    #[test]
    fn rejects_dates_that_do_not_exist_or_are_malformed() {
        for value in [
            "2023-02-29",
            "1900-02-29",
            "2024-13-01",
            "2024-00-10",
            "2024-04-31",
            "2024-01-00",
            "2024-1-01",
            "24-01-01",
            "2024/01/01",
            "2024-01-01 ",
            " 2024-01-01",
            "2024-01-01\n",
            "2024-01-0१",
            "",
            "2024-01-01T00:00:00",
            "+024-01-01",
        ] {
            assert!(!is_date(value), "{value:?}");
        }
    }

    #[test]
    fn accepts_times() {
        for value in [
            "00:00",
            "14:30",
            "23:59:59",
            "14:30:00.1",
            "14:30:00.123456",
        ] {
            assert!(is_time(value), "{value}");
        }
    }

    #[test]
    fn rejects_times_out_of_range_or_malformed() {
        for value in [
            "24:00",
            "12:60",
            "12:00:60",
            "1:00",
            "12:0",
            "12:00:0",
            "12:00:00.",
            "12:00:00.1234567",
            "12:00.5",
            "12:00:00Z",
            "12-00",
            "12:00:00,5",
            "",
            "12:00\n",
            "12:00:00.12a",
            "é2:00",
        ] {
            assert!(!is_time(value), "{value:?}");
        }
    }

    #[test]
    fn accepts_timestamps() {
        for value in [
            "2024-01-01T14:30:00",
            "2024-01-01T14:30:00Z",
            "2024-01-01T14:30:00.123456Z",
            "2024-01-01T14:30:00+02:00",
            "2024-01-01T14:30:00.5-03:30",
            "2024-02-29T23:59:59+23:59",
        ] {
            assert!(is_timestamp(value), "{value}");
        }
    }

    #[test]
    fn rejects_timestamps_that_are_malformed() {
        for value in [
            "2024-01-01",
            "2024-01-01 14:30:00",
            "2024-01-01T14:30",
            "2024-01-01T14:30Z",
            "2024-01-01T14:30+02:00",
            "2024-01-01T24:00:00",
            "2023-02-29T10:00:00",
            "2024-01-01T14:30:00+24:00",
            "2024-01-01T14:30:00+02:60",
            "2024-01-01T14:30:00+0200",
            "2024-01-01T14:30:00z",
            "2024-01-01T14:30:00ZZ",
            "2024-01-01t14:30:00",
            "T14:30:00",
            "2024-01-01T",
            "",
            "2024-01-01T14:30:00.1234567Z",
            "2024-01-01T14:30:00 Z",
            "2024-01-01T14:30:é0",
        ] {
            assert!(!is_timestamp(value), "{value:?}");
        }
    }
}
