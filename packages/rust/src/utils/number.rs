//! Numbers: every number of a document is an IEEE 754 double, written like ECMAScript does.

/// The largest integer a double holds exactly together with its neighbours: 2^53 - 1.
pub(crate) const MAX_SAFE_INTEGER: i64 = 9_007_199_254_740_991;

const MAX_SAFE: f64 = MAX_SAFE_INTEGER as f64;

fn is_whole(value: f64) -> bool {
    value.is_finite() && value.fract() == 0.0
}

/// Finite, and exactly representable when it is an integer (see spec, "Numbers").
pub(crate) fn is_representable(value: f64) -> bool {
    value.is_finite() && (!is_whole(value) || value.abs() <= MAX_SAFE)
}

/// The value as an integer, when it is one within ±(2^53 - 1); `1.0` is the integer 1.
pub(crate) fn integer(value: f64) -> Option<i64> {
    // Within the safe range a double converts to `i64` without loss.
    (is_whole(value) && value.abs() <= MAX_SAFE).then_some(value as i64)
}

/// RFC 8785 number serialization, which is ECMAScript's `Number.prototype.toString`.
pub(crate) fn format(value: f64) -> String {
    if value.is_nan() {
        return String::from("NaN");
    }
    if value == 0.0 {
        return String::from("0");
    }
    if value < 0.0 {
        return format!("-{}", format(-value));
    }
    if value.is_infinite() {
        return String::from("Infinity");
    }
    // `{:e}` gives the shortest digits that round-trip, as `d[.ddd]e<exponent>`.
    let scientific = format!("{value:e}");
    let (mantissa, exponent) = scientific
        .split_once('e')
        .unwrap_or((scientific.as_str(), "0"));
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    // The value is `0.<digits> x 10^point`.
    let point = exponent.parse::<i32>().unwrap_or(0) + 1;
    let count = i32::try_from(digits.len()).unwrap_or(i32::MAX);
    let zeros = |amount: i32| "0".repeat(usize::try_from(amount).unwrap_or(0));
    if count <= point && point <= 21 {
        return format!("{digits}{}", zeros(point - count));
    }
    if 0 < point && point <= 21 {
        let (whole, fraction) = digits.split_at(usize::try_from(point).unwrap_or(0));
        return format!("{whole}.{fraction}");
    }
    if -6 < point && point <= 0 {
        return format!("0.{}{digits}", zeros(-point));
    }
    let exponent = point - 1;
    let sign = if exponent > 0 { '+' } else { '-' };
    let (first, rest) = digits.split_at(1);
    let fraction = if rest.is_empty() {
        String::new()
    } else {
        format!(".{rest}")
    };
    format!("{first}{fraction}e{sign}{}", exponent.abs())
}

#[cfg(test)]
mod tests {
    use super::*;

    // Samples from RFC 8785, appendix B, plus the edges the spec calls out.
    #[test]
    fn formats_like_ecmascript() {
        let cases: &[(f64, &str)] = &[
            (0.0, "0"),
            (-0.0, "0"),
            (1.0, "1"),
            (-1.0, "-1"),
            (1.5, "1.5"),
            (-1.5, "-1.5"),
            (0.1, "0.1"),
            (100.0, "100"),
            (1e2, "100"),
            (1e-7, "1e-7"),
            (-1e-7, "-1e-7"),
            (1.5e-7, "1.5e-7"),
            (0.000001, "0.000001"),
            (0.00000123, "0.00000123"),
            (0.0000001234, "1.234e-7"),
            (5e-324, "5e-324"),
            (2.2250738585072014e-308, "2.2250738585072014e-308"),
            (9007199254740991.0, "9007199254740991"),
            (-9007199254740991.0, "-9007199254740991"),
            (9007199254740992.0, "9007199254740992"),
            (333333333.3333333, "333333333.3333333"),
            (1.7976931348623157e308, "1.7976931348623157e+308"),
            (1.5e300, "1.5e+300"),
            (0.1 + 0.2, "0.30000000000000004"),
            (123456789012345680000.0, "123456789012345680000"),
            (1e20, "100000000000000000000"),
            (1e21, "1e+21"),
            (1.2e21, "1.2e+21"),
            (999999999999999900000.0, "999999999999999900000"),
            (123456.789, "123456.789"),
            (4.35, "4.35"),
            (0.5, "0.5"),
            (10.0, "10"),
            (25.0, "25"),
            (1e-6, "0.000001"),
            (1.0e-5, "0.00001"),
            (295147905179352830000.0, "295147905179352830000"),
            (9.999999999999997e22, "9.999999999999997e+22"),
            (1e23, "1e+23"),
            (f64::INFINITY, "Infinity"),
            (f64::NEG_INFINITY, "-Infinity"),
            (f64::NAN, "NaN"),
        ];
        for (value, expected) in cases {
            assert_eq!(format(*value), *expected, "{value:e}");
        }
    }

    #[test]
    fn knows_which_numbers_are_representable() {
        for value in [
            0.0,
            -5.0,
            1.5,
            9007199254740991.0,
            -9007199254740991.0,
            1e-300,
            5.0,
        ] {
            assert!(is_representable(value), "{value}");
        }
        for value in [
            f64::NAN,
            f64::INFINITY,
            f64::NEG_INFINITY,
            9007199254740992.0,
            -9007199254740992.0,
            1e21,
            1.2089258196146292e24,
            -1.2089258196146292e24,
        ] {
            assert!(!is_representable(value), "{value}");
        }
    }

    #[test]
    fn reads_integers() {
        assert_eq!(integer(0.0), Some(0));
        assert_eq!(integer(-0.0), Some(0));
        assert_eq!(integer(1.0), Some(1));
        assert_eq!(integer(-3.0), Some(-3));
        assert_eq!(integer(9007199254740991.0), Some(MAX_SAFE_INTEGER));
        assert_eq!(integer(-9007199254740991.0), Some(-MAX_SAFE_INTEGER));
        for value in [1.5, f64::NAN, f64::INFINITY, 9007199254740992.0, 1e300] {
            assert_eq!(integer(value), None, "{value}");
        }
    }
}
