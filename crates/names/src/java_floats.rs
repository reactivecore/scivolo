//! Floating-point numbers as Java prints them.

/// Writes `x` as Java's `Double.toString` does.
pub fn double_text(x: f64) -> String {
    let two = format!("{x:.1e}");
    let sci =
        if is_one_digit(&format!("{x:e}")) && two.parse::<f64>() == Ok(x) { two } else { format!("{x:e}") };
    java_text(x, sci)
}

/// Writes `x` as Java's `Float.toString` does.
pub fn float_text(x: f32) -> String {
    let two = format!("{x:.1e}");
    let sci =
        if is_one_digit(&format!("{x:e}")) && two.parse::<f32>() == Ok(x) { two } else { format!("{x:e}") };
    java_text(x.into(), sci)
}

/// Whether the shortest digits `sci` (Rust's `{:e}`) have one digit, where Java writes the
/// two-digit decimal closest to the value.
fn is_one_digit(sci: &str) -> bool {
    sci.split_once('e').is_some_and(|(m, _)| m.chars().filter(|c| c.is_ascii_digit()).count() == 1)
}

/// Java's `Double.toString`/`Float.toString` of `x`, given its digits as Rust's `{:e}`.
fn java_text(x: f64, sci: String) -> String {
    if x.is_nan() {
        return "NaN".into();
    }
    if x.is_infinite() {
        return if x > 0.0 { "Infinity" } else { "-Infinity" }.into();
    }
    if x == 0.0 {
        return if x.is_sign_negative() { "-0.0" } else { "0.0" }.into();
    }
    let (mantissa, exp) = sci.split_once('e').expect("scientific notation");
    let exp: i32 = exp.parse().expect("an exponent");
    let (sign, mantissa) = mantissa.strip_prefix('-').map_or(("", mantissa), |m| ("-", m));
    let digits: String = mantissa.chars().filter(|c| c.is_ascii_digit()).collect();
    let digits = match digits.trim_end_matches('0') {
        "" => "0".to_string(),
        d => d.to_string(),
    };
    if (-3..7).contains(&exp) {
        let point = exp + 1;
        let (int, frac) = if point <= 0 {
            ("0".to_string(), format!("{}{digits}", "0".repeat(-point as usize)))
        } else if point as usize >= digits.len() {
            (format!("{digits}{}", "0".repeat(point as usize - digits.len())), String::new())
        } else {
            (digits[..point as usize].to_string(), digits[point as usize..].to_string())
        };
        let frac = if frac.is_empty() { "0".to_string() } else { frac };
        format!("{sign}{int}.{frac}")
    } else {
        let frac = if digits.len() > 1 { &digits[1..] } else { "0" };
        format!("{sign}{}.{frac}E{exp}", &digits[..1])
    }
}

#[cfg(test)]
mod tests {
    use super::{double_text, float_text};

    #[test]
    fn one_digit_values_get_the_closest_two_digits_as_on_jdk_19_and_later() {
        assert_eq!(double_text(f64::from_bits(1)), "4.9E-324");
        assert_eq!(double_text(-f64::from_bits(1)), "-4.9E-324");
        assert_eq!(float_text(f32::from_bits(1)), "1.4E-45");
        assert_eq!(double_text(1e-5), "1.0E-5");
        assert_eq!(double_text(100.0), "100.0");
        assert_eq!(float_text(1e10), "1.0E10");
        assert_eq!(double_text(f64::NAN), "NaN");
        assert_eq!(float_text(f32::NEG_INFINITY), "-Infinity");
        assert_eq!(double_text(-0.0), "-0.0");
        assert_eq!(double_text(0.001), "0.001");
        assert_eq!(double_text(1e7), "1.0E7");
    }
}
