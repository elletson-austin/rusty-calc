//! 7b: `taylor(f, x, a, n)`, the Taylor polynomial in powers of (x − a), written out while
//! parsing (docs/design/analysis.md).

mod common;

use common::{assert_close, p};
use mathcore::{MAX_TAYLOR_ORDER, compile, parse, taylor};

fn shown(text: &str) -> String {
    parse(text).unwrap().to_string()
}

fn refused(text: &str) -> String {
    parse(text).unwrap_err().message
}

#[test]
fn prints_in_powers_of_x_minus_a() {
    assert_eq!(shown("taylor(e^x, x, 1, 2)"), "e + e*(x - 1) + e/2*(x - 1)^2");
    assert_eq!(shown("taylor(sin(x), x, 0, 5)"), "x - x^3/6 + x^5/120");
    assert_eq!(shown("taylor(1/(1-x), x, 0, 3)"), "1 + x + x^2 + x^3");
    // a negative point adds, a coefficient of 1 is the bare power, a negative one subtracts
    assert_eq!(shown("taylor(x^3, x, -2, 3)"), "-8 + 12*(x + 2) - 6*(x + 2)^2 + (x + 2)^3");
    assert_eq!(shown("taylor(ln(x), x, 1, 3)"), "x - 1 - (x - 1)^2/2 + (x - 1)^3/3");
    // a point that is an expression, and other variables left symbolic
    assert_eq!(shown("taylor(sin(x), x, pi/2, 3)"), "1 - (x - pi/2)^2/2");
    assert_eq!(shown("taylor(y*x^2, x, 2, 2)"), "4*y + 4*y*(x - 2) + y*(x - 2)^2");
}

#[test]
fn exact_fractions_print_as_fractions_not_decimals() {
    // an exact 1/2, 1/4, 1/5 in a term was a decimal beside 1/6 (the Todos line)
    for text in [
        "taylor(e^x, x, 0, 6)",
        "taylor(sin(x), x, 0, 9)",
        "taylor(cos(x), x, 0, 8)",
        "taylor(ln(1+x), x, 0, 6)",
        "taylor(x^3/6 + x^2/2 + x^4/4, x, 0, 4)",
        "taylor(atan(x), x, 0, 11)",
    ] {
        let printed = shown(text);
        assert!(!printed.contains("0."), "{text} gave {printed}");
        assert!(!printed.contains("*x^"), "{text} gave {printed}");
    }
}

#[test]
fn zero_terms_drop_out() {
    assert_eq!(shown("taylor(x^2, x, 0, 0)"), "0");
    assert_eq!(shown("taylor(x^2, x, 0, 1)"), "0");
    assert_eq!(shown("taylor(cos(x), x, 0, 3)"), "1 - x^2/2");
    assert_eq!(shown("taylor(5, x, 3, 4)"), "5");
}

#[test]
fn expand_gives_powers_of_x() {
    // e + e(x − 1) + e/2 (x − 1)² = e/2 x² + e/2
    assert_eq!(shown("expand(taylor(e^x, x, 1, 2))"), "e*x^2/2 + e/2");
    assert_eq!(shown("expand(taylor(x^3, x, -2, 3))"), "x^3");
}

#[test]
fn it_is_an_ordinary_expression() {
    // plotted beside f, and the error f − taylor is an expression too
    let t = parse("taylor(sin(x), x, 0, 7)").unwrap();
    let f = compile(&t, &["x"]).unwrap();
    assert_close(f.eval(&[0.5]), 0.5f64.sin(), 1e-6, 1e-6);
    let error = parse("sin(x) - taylor(sin(x), x, 0, 7)").unwrap();
    let e = compile(&error, &["x"]).unwrap();
    assert!(e.eval(&[0.3]).abs() < 1e-8);
    assert_eq!(taylor(&p("x^2"), "x", &p("1"), 2).unwrap().to_string(), "1 + 2*(x - 1) + (x - 1)^2");
}

#[test]
fn a_slider_is_a_number_once_inlined() {
    let defs = mathcore::Definitions::new(&[mathcore::parse_definition("n = 3").unwrap()]).unwrap();
    let t = mathcore::parse_with("taylor(x^4, x, 1, n)", &defs).unwrap();
    assert_eq!(t.to_string(), "1 + 4*(x - 1) + 6*(x - 1)^2 + 4*(x - 1)^3");
}

#[test]
fn bad_input_is_a_clear_error() {
    assert!(refused("taylor(x, x, 0)").contains("is written taylor(f, x, a, n)"));
    assert!(refused("taylor(x, 2, 0, 1)").contains("is written taylor(f, x, a, n)"));
    assert!(refused("taylor(x, x, 0, 1.5)").contains("whole number"));
    assert!(refused("taylor(x, x, 0, y)").contains("whole number"));
    assert!(refused("taylor(x, x, 0, -1)").contains("between 0 and 20"));
    assert!(refused("taylor(x, x, 0, 21)").contains("between 0 and 20"));
    assert!(refused("taylor(x, x, x + 1, 2)").contains("can't use x"));
    // no Taylor polynomial where f or a derivative isn't a number
    assert!(refused("taylor(sqrt(x), x, 0, 1)").contains("no derivative of order 1 at x = 0"));
    assert!(refused("taylor(ln(x), x, 0, 1)").contains("isn't defined at x = 0"));
    // what diff refuses: polygamma's order, not min and max any more (D4)
    assert!(refused("taylor(polygamma(x, 2), x, 1, 1)").contains("polygamma()"));
}

/// Since D4 min and max have a derivative, so they have a Taylor polynomial: near 0,
/// max(x, 1) is the constant 1, and its derivative terms vanish.
#[test]
fn min_and_max_have_a_taylor_polynomial() {
    assert_eq!(parse("taylor(max(x, 1), x, 0, 2)").unwrap().to_string(), "1");
    assert_eq!(parse("taylor(min(x, x^2), x, 2, 1)").unwrap().to_string(), "2 + (x - 2)");
}

#[test]
fn the_cap_is_the_highest_order() {
    assert_eq!(MAX_TAYLOR_ORDER, 20);
    assert!(parse("taylor(e^x, x, 0, 20)").is_ok());
    assert!(parse("taylor(sin(x)*cos(x), x, 0, 20)").is_ok());
}

/// The polynomial text Σ sign·x^k/k for odd k up to 19, alternating: atan's Taylor polynomial.
fn atan_polynomial() -> String {
    let mut text = String::from("x");
    for (i, k) in (3..=19).step_by(2).enumerate() {
        text += &format!(" {} x^{k}/{k}", if i % 2 == 0 { "-" } else { "+" });
    }
    text
}

#[test]
fn rational_functions_reach_the_cap_exactly() {
    // 1/(1 + x²) and atan(x) used to stop at order 7 or 8 (diff's quotient rule squares the
    // denominator): now power-series division, exact at order 20 (7b as built, round 5)
    let geometric = "1 - x^2 + x^4 - x^6 + x^8 - x^10 + x^12 - x^14 + x^16 - x^18 + x^20";
    assert_eq!(shown("taylor(1/(1+x^2), x, 0, 20)"), geometric);
    assert_eq!(shown(&format!("expand(taylor(atan(x), x, 0, 20) - ({}))", atan_polynomial())), "0");
    assert!(shown("taylor(atan(x), x, 0, 20)").starts_with("x - x^3/3 + x^5/5 - x^7/7"));
    // more denominators that don't factor, and a numerator
    assert!(parse("taylor(x/(1+x+x^2), x, 0, 20)").is_ok());
    assert!(parse("taylor(1/(1+x^2)^2, x, 0, 20)").is_ok());
    assert_eq!(shown("taylor(1/(1+x^2)^2, x, 0, 4)"), "1 - 2*x^2 + 3*x^4");
}

#[test]
fn rational_functions_at_another_point() {
    // a ≠ 0, a negative point, and the exact value atan(1) kept as it is
    assert_eq!(shown("taylor(1/(1+x^2), x, 1, 3)"), "0.5 - (x - 1)/2 + (x - 1)^2/4");
    assert_eq!(shown("taylor(1/(1+x^2), x, -1, 2)"), "0.5 + (x + 1)/2 + (x + 1)^2/4");
    assert_eq!(shown("taylor(atan(x), x, 1, 2)"), "atan(1) + (x - 1)/2 - (x - 1)^2/4");
    assert!(parse("taylor(atan(x), x, 1, 20)").is_ok());
    assert!(parse("taylor(1/(1+x^2), x, 3/2, 20)").is_ok());
    // a pole at the point is still an error
    assert!(refused("taylor(1/(x^2-1), x, 1, 3)").contains("isn't defined at x = 1"));
    assert!(refused("taylor(ln(x), x, 0, 3)").contains("isn't defined at x = 0"));
}

#[test]
fn the_series_path_agrees_with_the_derivative_path() {
    // a parameter in f sends it down the derivative way: same numbers where both apply
    let by_series = parse("taylor(1/(2+x^2), x, 1, 6)").unwrap();
    let by_diff = parse("taylor(y/(2+x^2), x, 1, 6)").unwrap();
    let (s, d) = (compile(&by_series, &["x"]).unwrap(), compile(&by_diff, &["x", "y"]).unwrap());
    for x in [-0.5, 0.3, 1.2, 2.0] {
        assert_close(s.eval(&[x]), d.eval(&[x, 1.0]), 1e-12, 1e-12);
    }
}

// ---- coverage round (O8j) ---------------------------------------------------------------

#[test]
fn a_function_whose_slope_is_a_fraction_has_its_terms_from_the_slope() {
    // ln x at 2: f = ln 2, f' = 1/2, f'' = -1/4 so the x² term is -1/4/2! = -1/8
    assert_eq!(shown("taylor(ln(x), x, 2, 2)"), "ln(2) + (x - 2)/2 - (x - 2)^2/8");
    // atan x = x - x³/3 + x⁵/5 - …
    assert_eq!(shown("taylor(atan(x), x, 0, 5)"), "x - x^3/3 + x^5/5");
    // 1/x at 1 = 1 - (x - 1) + (x - 1)² - (x - 1)³
    assert_eq!(shown("taylor(1/x, x, 1, 3)"), "1 - (x - 1) + (x - 1)^2 - (x - 1)^3");
    // order 0 is the value at the point
    assert_eq!(shown("taylor(ln(x), x, 2, 0)"), "ln(2)");
    assert_eq!(shown("taylor(ln(x), x, 1, 0)"), "0");
    assert_eq!(shown("taylor(atan(x), x, 0, 0)"), "0");
    // 1/(1 + x²) at 1: f = 1/2, f' = -2x/(1 + x²)² = -1/2, f'' = (6x² - 2)/(1 + x²)³ = 1/2, so 1/4
    let f = compile(&parse("taylor(1/(x^2+1), x, 1, 2)").unwrap(), &["x"]).unwrap();
    assert_close(f.eval(&[1.5]), 0.5 - 0.25 + 0.0625, 1e-15, 0.0);
}

/// The sign of a term sits on its first factor when the coefficient is a quotient or product
/// (`-sin(1)/2` is `(-sin(1))/2`): it must still subtract, never print `+ -…`.
#[test]
fn a_negative_symbolic_coefficient_subtracts() {
    assert_eq!(shown("taylor(sin(x), x, 1, 2)"), "sin(1) + cos(1)*(x - 1) - sin(1)/2*(x - 1)^2");
    assert_eq!(shown("taylor(cos(x), x, 1, 2)"), "cos(1) - sin(1)*(x - 1) - cos(1)/2*(x - 1)^2");
    for text in [
        "taylor(sin(x), x, 2, 5)",
        "taylor(cos(x), x, 3, 5)",
        "taylor(y*cos(x), x, 1, 4)",
        "taylor(-sin(x)*y, x, 1, 3)",
        "taylor(ln(x), x, 2, 4)",
        "taylor(e^(-x), x, 1, 4)",
    ] {
        let printed = shown(text);
        assert!(!printed.contains("+ -"), "{text}: {printed}");
    }
}

#[test]
fn the_order_limit_holds_for_a_direct_call_too() {
    let e = taylor(&parse("e^x").unwrap(), "x", &mathcore::Expr::int(0), MAX_TAYLOR_ORDER as usize + 1)
        .unwrap_err();
    assert_eq!(e.message, format!("taylor's order can't be more than {MAX_TAYLOR_ORDER}"));
    assert!(taylor(&parse("e^x").unwrap(), "x", &mathcore::Expr::int(0), MAX_TAYLOR_ORDER as usize).is_ok());
}
