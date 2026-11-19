//! Number formatting for messages, matching Python's `%g`.

/// `x` to `significant` digits, without trailing zeros, in scientific notation only when
/// very large or small: like Python's `f"{x:.{significant}g}"`.
///
/// `format_g(5.0, 6)` → `"5"`,  `format_g(0.5, 6)` → `"0.5"`,  `format_g(1e-5, 6)` → `"1e-05"`
pub fn format_g(x: f64, significant: usize) -> String {
    if x.is_nan() {
        return "nan".to_string();
    }
    if x.is_infinite() {
        return if x > 0.0 { "inf" } else { "-inf" }.to_string();
    }
    let significant = significant.max(1);
    // rounding to `significant` digits decides the exponent (9.9999995 → 1e+01)
    let scientific = format!("{:.*e}", significant - 1, x);
    let (mantissa, exponent) = scientific.split_once('e').expect("{:e} output has an 'e'");
    let exponent: i32 = exponent.parse().expect("{:e} output has an integer exponent");
    if exponent < -4 || exponent >= significant as i32 {
        let sign = if exponent < 0 { '-' } else { '+' };
        format!("{}e{sign}{:02}", trim_zeros(mantissa), exponent.abs())
    } else {
        let decimals = (significant as i32 - 1 - exponent) as usize;
        trim_zeros(&format!("{x:.decimals$}"))
    }
}

fn trim_zeros(text: &str) -> String {
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        text.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::format_g;

    #[test]
    fn matches_python() {
        // expected values from Python: f"{x:g}" and f"{x:.10g}"
        for (x, sig, expected) in [
            (5.0, 6, "5"),
            (0.5, 6, "0.5"),
            (-5.0, 6, "-5"),
            (0.0, 6, "0"),
            (-0.0, 6, "-0"),
            (1e-5, 6, "1e-05"),
            (0.0001, 6, "0.0001"),
            (123456.0, 6, "123456"),
            (1234567.0, 6, "1.23457e+06"),
            (1e100, 6, "1e+100"),
            (9.9999995, 6, "10"),
            (0.1 + 0.2, 6, "0.3"),
            (9.000000000000002, 10, "9"),
            (std::f64::consts::PI, 10, "3.141592654"),
            (2.0 / 3.0, 10, "0.6666666667"),
            (f64::NAN, 6, "nan"),
            (f64::NEG_INFINITY, 6, "-inf"),
        ] {
            assert_eq!(format_g(x, sig), expected, "{x} to {sig} digits");
        }
    }
}
