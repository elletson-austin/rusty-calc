//! `show` of a value with a numeric integral in it: only the digits its error supports,
//! marked `≈`, or "can't tell" with why (mathcore's analysis.md).
//!
//! |t| is written `max(t, -t)` here: the exact step (cas/integrate) splits at `abs`, and the
//! rule under test would never be reached.

use document::display::{Display, Worked};
use document::reading::Line;
use document::{Document, format_g, vector_rows::show};
use mathcore::{Expr, Number, Refusal};
use proptest::prelude::*;

fn said(text: &str) -> String {
    let out = show(&Document::default(), text);
    out.messages[0].text.clone()
}

fn value(text: &str) -> String {
    show(&Document::default(), text).value.unwrap_or_else(|| panic!("show {text}"))
}

#[test]
fn wrong_digits_of_the_fixed_rule_are_gone() {
    for (integral, shown) in [
        ("integrate(e^(-t^2), t, 0, 1000)", "≈ 0.8862269255"),
        ("integrate(sin(t^2), t, 0, 50)", "≈ 0.6190601187"),
        ("integrate(max(t, -t), t, -1, 2)", "≈ 2.5"),
    ] {
        assert_eq!(said(integral), format!("{integral} {shown}"));
    }
}

#[test]
fn only_the_supported_digits_are_printed() {
    assert_eq!(value("integrate(max(sin(t), -sin(t)), t, 0, 1000)"), "≈ 636.4");
    assert_eq!(value("integrate(1/sqrt(max(t - 0.3, 0.3 - t)), t, 0, 1)"), "≈ 2.7688");
    assert_eq!(value("2*integrate(e^(-t^2), t, 0, 1) + 1"), "≈ 2.493648266");
    assert_eq!(value("integrate(sin(t)*e^(t^4), t, -1, 1)"), "≈ 0");
    assert_eq!(value("integrate(e^(i*t^2), t, 0, 1)"), "≈ 0.9045242379 + 0.3102683017*i");
    assert_eq!(value("integrate(sqrt(-max(t, -t) + 0*i), t, 0, 1)"), "≈ 0.6666666667*i");
}

#[test]
fn an_unsettled_integral_is_never_a_number() {
    let text = "integrate(1/max(t, -t), t, -1, 1)";
    let why = "can't tell: the numeric integral doesn't settle: its error stays large near 0";
    assert_eq!(value(text), why);
    assert_eq!(said(text), format!("{text}: {why}"));
    for text in [
        "integrate(1/max(t, -t), t, -1, 2)",
        "integrate(1/max(t - 0.3, 0.3 - t), t, 0, 1)",
        "10^18*integrate(sin(t)*e^(t^4), t, -1, 1)",
        "floor(integrate(max(t, -t), t, -1, 1))",
        "1/(integrate(e^(-t^2), t, 0, 1) - integrate(e^(-t^2), t, 0, 1))",
    ] {
        let shown = value(text);
        assert!(shown.starts_with("can't tell: "), "{text}: {shown}");
    }
}

#[test]
fn a_shaped_value_marks_each_numeric_part() {
    assert_eq!(value("(integrate(max(t, -t), t, -1, 2), 3)"), "(≈ 2.5, 3)");
}

#[test]
fn values_with_no_numeric_integral_print_as_before() {
    assert_eq!(value("integrate(t^2, t, 0, 3)"), "9");
    // split at the kink and worked out exactly
    assert_eq!(value("integrate(abs(t), t, -1, 2)"), "2.5");
    assert_eq!(said("sin(1) + 2"), "sin(1) + 2 = 2.841470985");
}

#[test]
fn infinite_bounds_are_written_inf() {
    let fifth = std::f64::consts::PI / 5.0;
    for (integral, exact) in [
        // Γ(5/4)
        ("integrate(e^(-t^4), t, 0, inf)", 0.906_402_477_055_477),
        ("integrate(e^(-t^4), t, -inf, 0)", 0.906_402_477_055_477),
        ("integrate(e^(-t^4), t, -inf, inf)", 1.812_804_954_110_954),
        ("integrate(1/(1 + t^5), t, 0, inf)", fifth / fifth.sin()),
        // e^t overflows far out, where the integrand is next to nothing
        ("integrate(t^3/(e^t - 1), t, 0, inf)", std::f64::consts::PI.powi(4) / 15.0),
        ("integrate(t/(e^t - 1), t, 0, inf)", std::f64::consts::PI.powi(2) / 6.0),
        ("integrate(t^3/(e^t + 1), t, 0, inf)", 7.0 * std::f64::consts::PI.powi(4) / 120.0),
        // (6/π)·Li₄(1/2)
        ("integrate(t^3/(2*e^t*pi - pi), t, 0, inf)", 6.0 / std::f64::consts::PI * 0.517_479_061_673_899),
    ] {
        assert_eq!(value(integral), format!("≈ {}", format_g(exact, 10)), "{integral}");
    }
    for integral in ["integrate(max(sin(t), -sin(t)), t, 0, inf)", "integrate(sin(t)*e^(sin(t)), t, -inf, 0)"]
    {
        let shown = value(integral);
        assert!(shown.starts_with("can't tell: "), "{integral}: {shown}");
    }
}

/// Whether every digit of `shown` (`≈ 1.25`) is a digit of `exact`, itself known to within
/// `slack` of rounding.
fn every_digit_is_right(shown: &str, exact: f64, slack: f64) -> bool {
    let text = shown.strip_prefix("≈ ").unwrap_or_else(|| panic!("not marked approximate: {shown}"));
    if text == "0" {
        return exact.abs() <= 1e-9;
    }
    let mantissa = text.split('e').next().expect("a number");
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    let digits = digits.trim_start_matches('0').len().max(1);
    // trailing zeros are trimmed, and a whole number's aren't digits dropped: the exact
    // value rounded to as many digits, or to more that trim to the same text
    [exact - slack, exact, exact + slack].iter().any(|x| (digits..=10).any(|d| format_g(*x, d) == text))
}

/// An integral the CAS has no closed form for, its exact value, and the size of the terms
/// that value is the difference of.
fn known() -> impl Strategy<Value = (String, f64, f64)> {
    let tenth = |lo: i32, hi: i32| (lo..hi).prop_map(|n| f64::from(n) / 10.0);
    let bounds = (tenth(-60, 60), tenth(1, 600)).prop_map(|(a, w)| (a, a + w));
    let c = tenth(-50, 50).prop_map(|c| c + 0.013);
    prop_oneof![
        // a kink
        (bounds.clone(), c.clone()).prop_map(|((a, b), c)| {
            let half = |x: f64| 0.5 * (x - c) * (x - c).abs();
            (
                format!("integrate(max(t - {c}, {c} - t), t, {a}, {b})"),
                half(b) - half(a),
                half(b).abs() + half(a).abs(),
            )
        }),
        // a jump (`sign` has an antiderivative, so it wouldn't be worked out numerically)
        (bounds.clone(), c.clone()).prop_map(|((a, b), c)| {
            let at = |x: f64| (x - c).abs();
            (format!("integrate({{max(t, {c}) > {c}: 1, -1}}, t, {a}, {b})"), at(b) - at(a), at(b) + at(a))
        }),
        // an integrable singularity
        (bounds.clone(), c.clone()).prop_map(|((a, b), c)| {
            let at = |x: f64| 2.0 * (x - c).abs().sqrt() * (x - c).signum();
            (
                format!("integrate(1/sqrt(max(t - {c}, {c} - t)), t, {a}, {b})"),
                at(b) - at(a),
                at(b).abs() + at(a).abs(),
            )
        }),
        // a narrow peak in a wide range
        (1..400i32, -900..900i32).prop_map(|(k, m)| {
            let (k, m) = (f64::from(k) / 100.0, f64::from(m));
            let exact = (std::f64::consts::PI / k).sqrt();
            (format!("integrate(e^(-{k}*(t - {m})^2), t, -1000, 1000)"), exact, exact)
        }),
        // a narrow Lorentzian
        (bounds.clone(), c, 1..2000i32).prop_map(|((a, b), c, w)| {
            let w = f64::from(w) / 1000.0;
            let at = |x: f64| ((x - c) / w).atan() / w;
            let f = format!("integrate(1/max((t - {c})^2 + {}, 0), t, {a}, {b})", w * w);
            (f, at(b) - at(a), at(b).abs() + at(a).abs())
        }),
        // oscillation and kinks
        (1..400i32, 1..600i32).prop_map(|(k, l)| {
            let (k, l) = (f64::from(k) / 10.0, f64::from(l) / 10.0);
            let turns = (k * l / std::f64::consts::PI).floor();
            let rest = k * l - turns * std::f64::consts::PI;
            let exact = (2.0 * turns + 1.0 - rest.cos()) / k;
            (format!("integrate(max(sin({k}*t), -sin({k}*t)), t, 0, {l})"), exact, exact + 1.0 / k)
        }),
    ]
}

proptest! {
    #[test]
    fn every_printed_digit_of_a_known_integral_is_right((text, exact, size) in known(), times in 1..4i32) {
        // the closed form's own rounding, and that of the constants in the text
        let slack = 1e-13 * size * f64::from(times);
        let text = format!("{times}*{text}");
        let shown = value(&text);
        // a value without the mark never reached the rule: the property would test nothing
        prop_assert!(shown.starts_with("≈ ") || shown.starts_with("can't tell: "), "{text}: {shown}");
        if !shown.starts_with("can't tell: ") {
            let exact = exact * f64::from(times);
            prop_assert!(every_digit_is_right(&shown, exact, slack), "{text}: {shown}, exactly {exact}");
        }
    }
}

proptest! {
    #[test]
    fn a_defined_constant_claims_no_wrong_digit((text, exact, size) in known()) {
        let line = format!("a = {text}");
        match column(&[&line]) {
            Display::Error(why) => prop_assert!(why.starts_with("can't tell: "), "{line}: {why}"),
            Display::Shown(shown) => match shown.result {
                Some(Worked::Approximate(Expr::Num(n))) => {
                    let said = format!("≈ {}", format_g(n.to_f64(), 6));
                    prop_assert!(
                        every_digit_is_right(&said, exact, 1e-13 * size),
                        "{line}: {said}, exactly {exact}"
                    );
                }
                other => prop_assert!(false, "{line}: {other:?}"),
            },
            Display::Nothing => prop_assert!(false, "{line} shows nothing"),
        }
    }
}

/// The display column of the last of `lines`.
fn column(lines: &[&str]) -> Display {
    let mut doc = Document::default();
    let mut last = None;
    for (i, text) in lines.iter().enumerate() {
        let (next, id) = doc.insert_line(i, Line::new(0, *text, [1.0, 0.0, 0.0]));
        doc = next;
        last = Some(id);
    }
    doc.display_of(last.expect("a line")).expect("every line has a display").clone()
}

fn approximately(lines: &[&str], value: f64) {
    match column(lines) {
        Display::Shown(shown) => {
            assert_eq!(
                shown.result,
                Some(Worked::Approximate(Expr::Num(Number::Approx(value)))),
                "{lines:?}"
            );
        }
        other => panic!("{lines:?}: {other:?}"),
    }
}

#[test]
fn a_defined_integral_shows_and_is_used_as_its_value() {
    let a = "a = integrate(e^(-t^2), t, 0, 1000)";
    approximately(&[a], 0.886227);
    let mut doc = Document::default();
    doc = doc.insert_line(0, Line::new(0, a, [1.0, 0.0, 0.0])).0;
    for (text, start) in [("a", "approx(0.886226925452"), ("2*a + 1", "approx(2.772453850905")] {
        let shown = show(&doc, text).value.expect("a value");
        assert!(shown.starts_with(start), "{text}: {shown}");
    }
}

#[test]
fn the_column_shows_only_the_digits_an_integral_supports() {
    approximately(&["a = integrate(1/sqrt(max(t - 0.3, 0.3 - t)), t, 0, 1)"], 2.7688);
    approximately(&["integrate(max(sin(t), -sin(t)), t, 0, 1000)"], 636.4);
    approximately(&["f(x) = x*integrate(e^(-t^2), t, 0, 1000)", "f(1)"], 0.886227);
}

#[test]
fn a_row_whose_integral_cant_tell_says_why() {
    let why = "can't tell: the numeric integral doesn't settle: its error stays large near 0";
    assert_eq!(column(&["a = integrate(1/max(t, -t), t, -1, 2)"]), Display::Error(why.to_string()));
    match column(&["integrate(1/max(t, -t), t, -1, 2)"]) {
        Display::Shown(shown) => {
            assert!(matches!(shown.result, Some(Worked::Unanswered(Refusal::CantTell(_)))), "{shown:?}");
        }
        other => panic!("{other:?}"),
    }
}
