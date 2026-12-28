//! `show` of a value with a numeric integral in it: only the digits its error supports,
//! marked `≈`, or "can't tell" with why (mathcore's analysis.md).
//!
//! |t| is written `sqrt(t^2)` here: the exact step (cas/integrate) splits at `abs` and takes
//! `max` by cases, and the rule under test would never be reached.

use document::display::{Display, Worked};
use document::reading::Line;
use document::{Document, format_g, vector_rows::show};
use mathcore::{BinOp, Expr, Number, Refusal};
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
        ("integrate(sqrt(t^2), t, -1, 2)", "≈ 2.5"),
    ] {
        assert_eq!(said(integral), format!("{integral} {shown}"));
    }
}

#[test]
fn only_the_supported_digits_are_printed() {
    assert_eq!(value("integrate(sqrt(sin(t)^2), t, 0, 1000)"), "≈ 636.4");
    assert_eq!(value("integrate(1/sqrt(sqrt((t - 0.3)^2)), t, 0, 1)"), "≈ 2.7688");
    assert_eq!(value("2*integrate(e^(-t^2), t, 0, 1) + 1"), "≈ 2.493648266");
    assert_eq!(value("integrate(sin(t)*e^(t^4), t, -1, 1)"), "≈ 0");
    assert_eq!(value("integrate(e^(i*t^2), t, 0, 1)"), "≈ 0.9045242379 + 0.3102683017*i");
    assert_eq!(value("integrate(sqrt(-sqrt(t^2) + 0*i), t, 0, 1)"), "≈ 0.6666666667*i");
}

#[test]
fn an_unsettled_integral_is_never_a_number() {
    let text = "integrate(1/sqrt(t^2 + t - t), t, -1, 1)";
    let why = "can't tell: the numeric integral doesn't settle: its error stays large near 0";
    assert_eq!(value(text), why);
    assert_eq!(said(text), format!("{text}: {why}"));
    for text in [
        "integrate(1/sqrt(t^2 + t - t), t, -1, 2)",
        "integrate(1/sqrt((t - 0.3)^2), t, 0, 1)",
        "10^18*integrate(sin(t)*e^(t^4), t, -1, 1)",
        "floor(integrate(sqrt(t^2), t, -1, 1))",
        "1/(integrate(e^(-t^2), t, 0, 1) - integrate(e^(-t^2), t, 0, 1))",
    ] {
        let shown = value(text);
        assert!(shown.starts_with("can't tell: "), "{text}: {shown}");
    }
}

#[test]
fn a_shaped_value_marks_each_numeric_part() {
    assert_eq!(value("(integrate(sqrt(t^2), t, -1, 2), 3)"), "(≈ 2.5, 3)");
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
    for integral in ["integrate(sqrt(sin(t)^2), t, 0, inf)", "integrate(sin(t)*e^(sin(t)), t, -inf, 0)"] {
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
                format!("integrate(sqrt((t - {c})^2), t, {a}, {b})"),
                half(b) - half(a),
                half(b).abs() + half(a).abs(),
            )
        }),
        // a jump (`sign` has an antiderivative, so it wouldn't be worked out numerically)
        (bounds.clone(), c.clone()).prop_map(|((a, b), c)| {
            let at = |x: f64| (x - c).abs();
            (
                format!("integrate({{t - {c} + floor(t - t + 0.5) > 0: 1, -1}}, t, {a}, {b})"),
                at(b) - at(a),
                at(b) + at(a),
            )
        }),
        // an integrable singularity
        (bounds.clone(), c.clone()).prop_map(|((a, b), c)| {
            let at = |x: f64| 2.0 * (x - c).abs().sqrt() * (x - c).signum();
            (
                format!("integrate(1/sqrt(sqrt((t - {c})^2)), t, {a}, {b})"),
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
            let f = format!("integrate(1/sqrt(((t - {c})^2 + {})^2), t, {a}, {b})", w * w);
            (f, at(b) - at(a), at(b).abs() + at(a).abs())
        }),
        // oscillation and kinks
        (1..400i32, 1..600i32).prop_map(|(k, l)| {
            let (k, l) = (f64::from(k) / 10.0, f64::from(l) / 10.0);
            let turns = (k * l / std::f64::consts::PI).floor();
            let rest = k * l - turns * std::f64::consts::PI;
            let exact = (2.0 * turns + 1.0 - rest.cos()) / k;
            (format!("integrate(sqrt(sin({k}*t)^2), t, 0, {l})"), exact, exact + 1.0 / k)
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
                Some(Worked::Approximate(n)) => {
                    let said = format!("≈ {}", written_out(&n));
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

/// A shown number as text: `1.2*10^2`, two digits known, as `1.2e+02`.
fn written_out(shown: &Expr) -> String {
    match shown {
        Expr::Num(n) => format_g(n.to_f64(), 6),
        Expr::Bin(BinOp::Mul, mantissa, ten) => {
            let Expr::Bin(BinOp::Pow, _, power) = &**ten else { panic!("not a power: {shown}") };
            let power: i32 = power.to_string().parse().expect("a whole power");
            format!("{}e+{power:02}", written_out(mantissa))
        }
        other => panic!("not a number: {other}"),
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
    for (text, shown) in [("a", "≈ 0.8862269255"), ("2*a + 1", "≈ 2.772453851")] {
        assert_eq!(show(&doc, text).value.as_deref(), Some(shown), "{text}");
    }
}

#[test]
fn the_column_shows_only_the_digits_an_integral_supports() {
    approximately(&["a = integrate(1/sqrt(sqrt((t - 0.3)^2)), t, 0, 1)"], 2.7688);
    approximately(&["integrate(sqrt(sin(t)^2), t, 0, 1000)"], 636.4);
    approximately(&["f(x) = x*integrate(e^(-t^2), t, 0, 1000)", "f(1)"], 0.886227);
}

#[test]
fn a_row_whose_integral_cant_tell_says_why() {
    let why = "can't tell: the numeric integral doesn't settle: its error stays large near 0";
    assert_eq!(column(&["a = integrate(1/sqrt(t^2 + t - t), t, -1, 2)"]), Display::Error(why.to_string()));
    match column(&["integrate(1/sqrt(t^2 + t - t), t, -1, 2)"]) {
        Display::Shown(shown) => {
            assert!(matches!(shown.result, Some(Worked::Unanswered(Refusal::CantTell(_)))), "{shown:?}");
        }
        other => panic!("{other:?}"),
    }
}

/// A document of `lines`, none of them indented.
fn written(lines: &[&str]) -> Document {
    let mut doc = Document::default();
    for (i, text) in lines.iter().enumerate() {
        doc = doc.insert_line(i, Line::new(0, *text, [1.0, 0.0, 0.0])).0;
    }
    doc
}

fn shows(doc: &Document, text: &str) -> String {
    show(doc, text).value.unwrap_or_else(|| panic!("show {text}: {:?}", show(doc, text).messages))
}

/// About five digits of it are known: 2.768765…
const ROOTS: &str = "a = integrate(1/sqrt(sqrt((t - 0.3)^2)), t, 0, 1)";

#[test]
fn a_constants_error_goes_where_its_value_is_printed() {
    let doc = written(&[ROOTS, "b = 2*a", "c = a + i", "f(x) = x*a", "g(x) = f(x) + 1"]);
    for (text, shown) in [
        ("a", "≈ 2.7688"),
        ("2*a", "≈ 5.5375"),
        ("b", "≈ 5.5375"),
        ("f(2)", "≈ 5.5375"),
        ("g(2)", "≈ 6.5375"),
        ("c", "≈ 2.7688 + i"),
        ("sum(n*a, n, 1, 3)", "≈ 16.613"),
        ("integrate(a*t, t, 0, 1)", "≈ 1.3844"),
        ("a - a", "0"),
    ] {
        assert_eq!(shows(&doc, text), shown, "{text}");
    }
    // the column, for a row that only uses the constant
    approximately(&[ROOTS, "a + 1"], 3.7688);
    approximately(&[ROOTS, "b = 2*a"], 5.5375);
    approximately(&[ROOTS, "b = 2*a", "b"], 5.5375);
    // no digit is left
    let cancelled = column(&[ROOTS, "h = 1000000*a - 2768765"]);
    assert!(matches!(&cancelled, Display::Error(why) if why.starts_with("can't tell: ")), "{cancelled:?}");
    assert!(shows(&doc, "floor(100000*a) - 276876").starts_with("can't tell: "));
    // a formula in a variable keeps the digits of its coefficient too
    assert_eq!(shows(&doc, "a*x"), "≈ approx(2.7688)*x");
}

#[test]
fn a_points_coordinates_and_a_matrixs_entries_have_their_errors() {
    let doc = written(&[
        ROOTS,
        "P = (integrate(sqrt(t^2), t, -1, 2), 3)",
        "Q = 2*P",
        "v = vector(a, 1)",
        "A = [[a, 0], [0, integrate(e^(-t^2), t, 0, 1000)]]",
    ]);
    for (text, shown) in [
        ("P", "(≈ 2.5, 3)"),
        ("P.x", "≈ 2.5"),
        ("Q", "(≈ 5, 6)"),
        ("P + Q", "(≈ 7.5, 9)"),
        ("v", "vector(≈ 2.7688, 1)"),
        ("2*v", "vector(≈ 5.5375, 2)"),
        ("A", "[[≈ 2.7688, 0], [0, ≈ 0.8862269255]]"),
        ("A*A", "[[≈ 7.666, 0], [0, ≈ 0.7853981634]]"),
        ("A[1, 1]", "≈ 2.7688"),
        ("det(A)", "≈ 2.454"),
    ] {
        assert_eq!(shows(&doc, text), shown, "{text}");
    }
}

#[test]
fn a_shaped_rows_column_is_marked_and_rounded() {
    let rounded = |lines: &[&str]| match column(lines) {
        Display::Shown(shown) => match shown.result {
            Some(Worked::Rounded(inner)) => *inner,
            other => panic!("{lines:?}: {other:?}"),
        },
        other => panic!("{lines:?}: {other:?}"),
    };
    let parts = |x: f64, y: Expr| vec![Expr::Num(Number::Approx(x)), y];
    let point = "P = (integrate(sqrt(t^2), t, -1, 2), 3)";
    assert_eq!(rounded(&[point]), Worked::Tuple(parts(2.5, Expr::int(3))));
    assert_eq!(rounded(&[ROOTS, "v = vector(a, 1)"]), Worked::Column(parts(2.7688, Expr::int(1))));
    for lines in [&[ROOTS, "A = [[a, 1], [0, 1]]"][..], &[ROOTS, "A = [[a, 1], [0, 1]]", "A*A"]] {
        assert!(matches!(rounded(lines), Worked::Matrix(_)), "{lines:?}");
    }
    // a coordinate or entry that doesn't settle is said, not dropped
    for (line, start) in [
        ("R = (integrate(1/sqrt(t^2 + t - t), t, -1, 1), 1)", "the x coordinate: can't tell: "),
        ("M = [[1, integrate(1/sqrt(t^2 + t - t), t, -1, 1)], [0, 1]]", "entry [1, 2]: can't tell: "),
    ] {
        let shown = column(&[line]);
        assert!(matches!(&shown, Display::Error(why) if why.starts_with(start)), "{shown:?}");
    }
}

#[test]
fn a_file_stores_the_text_not_the_errors() {
    let doc = written(&[ROOTS, "P = (a, integrate(sqrt(t^2), t, -1, 2))"]);
    let text = document::script::to_script(&doc);
    assert!(!text.contains("approx") && !text.contains('≈'), "{text}");
    let again = document::script::load_script(&Document::default(), &text).doc;
    assert_eq!(shows(&again, "P"), "(≈ 2.7688, ≈ 2.5)");
}

proptest! {
    #[test]
    fn what_uses_a_constant_claims_no_wrong_digit(
        (text, exact, size) in known(),
        k in -30..30i32,
        m in -30..30i32,
    ) {
        let (line, used) = (format!("a = {text}"), format!("b = {k}*a + {m}"));
        let doc = written(&[&line, &used]);
        let (k, m) = (f64::from(k), f64::from(m));
        for (asked, exact, size) in [
            ("a".to_string(), exact, size),
            ("b".to_string(), k * exact + m, k.abs() * size + m.abs()),
            (format!("{k}*a + {m}"), k * exact + m, k.abs() * size + m.abs()),
            ("a - b".to_string(), exact * (1.0 - k) - m, size * (1.0 + k.abs()) + m.abs()),
        ] {
            let Some(shown) = show(&doc, &asked).value else { continue }; // `a` is refused
            // an exact value (0*a) is printed as one
            if shown.starts_with("≈ ") {
                prop_assert!(
                    every_digit_is_right(&shown, exact, 1e-13 * size),
                    "{line}, {used}: {asked} {shown}, exactly {exact}"
                );
            } else {
                prop_assert!(
                    shown.starts_with("can't tell: ") || shown.parse::<f64>().is_ok(),
                    "{line}, {used}: {asked} {shown}"
                );
            }
        }
    }
}

#[test]
fn a_slow_tail_shows_the_value_it_sums_to() {
    for (integral, shown) in [
        ("integrate(sin(t)/(t + sqrt(t)), t, 0, inf)", "≈ 0.6841588848"),
        ("integrate(cos(t)/ln(t + 2), t, 0, inf)", "≈ 0.3751926878"),
    ] {
        assert_eq!(value(integral), shown, "{integral}");
    }
}

#[test]
fn functions_of_every_kind_carry_a_constants_error() {
    let doc = written(&[ROOTS, "R(s) = [[s*a, 0], [0, 1]]", "F(x, y) = (a*x, y)", "d(B) = det(B)*a"]);
    for (text, shown) in [
        ("R(2)", "[[≈ 5.5375, 0], [0, 1]]"),
        ("F(1, 2)", "vector(≈ 2.7688, 2)"),
        ("d([[1, 0], [0, 2]])", "≈ 5.5375"),
    ] {
        assert_eq!(shows(&doc, text), shown, "{text}");
    }
}

/// What the command `text` says in a document of `lines`.
fn printed(lines: &[&str], text: &str) -> String {
    let command = document::commands::parse(text).unwrap_or_else(|e| panic!("{text}: {e:?}"));
    let out = document::commands::run_command(&written(lines), command);
    out.messages.iter().map(|m| m.text.as_str()).collect::<Vec<_>>().join("\n")
}

/// e^(sin t) over [0, 2], to 1e-9 or so, and 1/√|t − 0.3|, to 1e-4.
const SHARP: &str = "a = integrate(e^(sin(t)), t, 0, 2)";
const ROUGH: &str = "c = integrate(1/sqrt(sqrt((t - 0.3)^2)), t, 0, 1)";

#[test]
fn a_formula_over_a_constant_keeps_the_digits_it_supports() {
    for (text, shown) in [
        ("show a*x", "a*x ≈ approx(4.236531157)*x"),
        ("show diff(a*x^2, x)", "diff(a*x^2, x) ≈ approx(8.473062314)*x"),
        ("show c*x + y", "c*x + y ≈ approx(2.7688)*x + y"),
        ("show c*x - c*x", "c*x - c*x = 0"),
        (
            "show (c - 2.768765)*x",
            "(c - 2.768765)*x: can't tell: the numeric error is as large as the value, so no digit of it is known",
        ),
    ] {
        assert_eq!(printed(&[SHARP, ROUGH], text), shown);
    }
    let column = column(&[ROUGH, "y = diff(c*x^2, x)"]);
    match column {
        Display::Shown(shown) => {
            assert!(matches!(shown.result, Some(Worked::Approximate(_))), "{shown:?}")
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_numeric_root_keeps_the_digits_its_equation_supports() {
    let root = |lines: &[&str], text: &str| {
        let said = printed(lines, text);
        said.split_once("approximate: ").map_or_else(|| said.clone(), |(_, roots)| roots.to_string())
    };
    // erf⁻¹(1/√π)
    assert_eq!(root(&[], "solve(integrate(e^(-t^2), t, 0, x) = 1/2, x, 0, 1000)"), "x ≈ 0.5510394276");
    let rough = root(&[ROUGH], "solve(cos(x) = c*x, x)");
    assert_eq!(rough, "x ≈ 0.34044", "c is 2.7688 to within about 1e-4");
    // a double root has no sign to see
    let touching = printed(&[], "solve((integrate(e^(-t^2), t, 0, x) - 1/2)^2 = 0, x, 0, 3)");
    assert!(touching.contains("the search saw a root in 0 ≤ x ≤ 3"), "{touching}");
    // the fixed rule's roots far out aren't there
    let far = printed(&[], "solve(integrate(sin(t^2), t, 0, x) = 1/2, x, 0, 20)");
    assert!(!far.contains("x ≈ 13.") && far.contains("x ≈ 1.20391531"), "{far}");
    assert!(far.contains("can't tell"), "{far}");
}

#[test]
fn a_point_keeps_the_digits_its_function_supports() {
    let said = printed(&[], "critical(integrate(e^(-t^2)*cos(t^3), t, 0, x) + y^2)");
    // the fixed rule's z was -0.694035
    assert!(said.contains("(x, y) ≈ (-9.41322, 0), z ≈ -0.694054: test fails"), "{said}");
    let said = printed(&[SHARP], "critical(a*x^2 + y^2 - x)");
    assert!(said.contains("(x, y) ≈ (0.118021, 0), z ≈ -0.0590105: min"), "{said}");
    let said = printed(&[ROUGH], "critical(c*x^2 + y^2 - x)");
    assert!(said.contains("(x, y) ≈ (0.1806, 0), z ≈ -0.0903: min"), "{said}");
    // c − 2.768762 is 0 to within c's error: which way y² goes isn't known
    let said = printed(&[ROUGH], "critical(x^2 + 1000*(c - 2.768762)*y^2 + x^4)");
    assert!(said.contains("the numeric error could change which kind of point it is"), "{said}");
}

#[test]
fn equilibria_and_extrema_of_an_uncertain_system() {
    let said = printed(&[ROUGH], "equilibria(x' = y, y' = c - x^2 - y)");
    assert!(said.contains("(x, y) ≈ (-1.664, 0): saddle"), "{said}");
    let said = printed(&[ROUGH], "extrema(x + c*y, x^2 + y^2 = 1)");
    assert!(said.contains("z ≈ 2.9438, λ ≈ 1.4719: max"), "{said}");
    let said = printed(&[SHARP], "critical(x^2 + y^2 + z^2 - a*x)");
    assert!(said.contains("(x, y, z) ≈ (2.11827, 0, 0), f ≈ -4.48705: min"), "{said}");
}

proptest! {
    /// ∫₀ˣ |t| = c at x = √(2c): every digit a root prints is right.
    #[test]
    fn a_root_of_an_integral_claims_no_wrong_digit(c in 1u32..4000) {
        let c = f64::from(c) / 1000.0;
        let said = printed(&[], &format!("solve(integrate(sqrt(t^2), t, 0, x) = {c}, x, 0, 3)"));
        let root = said.split_once("x ≈ ").map(|(_, root)| root.split_whitespace().next().unwrap_or(""));
        if let Some(root) = root {
            let said = format!("≈ {}", root.trim_end_matches(';'));
            prop_assert!(every_digit_is_right(&said, (2.0 * c).sqrt(), 1e-12), "{c}: {said}");
        } else {
            prop_assert!(said.contains("can't tell") || said.contains("x = "), "{c}: {said}");
        }
    }
}

/// √(e^c) is e^(c/2) for a real c, and its negative for this one (c ≈ 4.15·i): a complex
/// constant's name isn't simplified as the real number a letter is.
#[test]
fn a_complex_constant_isnt_simplified_by_its_name() {
    let doc = written(&[ROOTS, "c = 1.5*a*i"]);
    let root = shows(&doc, "sqrt(e^c)");
    assert!(root.starts_with("≈ 0.48") && root.contains("- 0.87"), "{root}");
    assert_eq!(shows(&doc, "sqrt(e^c) + x - x"), root);
    let twice = shows(&doc, "sqrt(e^c) - e^(c/2)");
    assert!(twice.starts_with("≈ 0.9"), "{twice}");
}

/// Digits that stop short of the units say so: 13.45 known to one digit isn't 10, nor is
/// 124.5 to two digits 120.
#[test]
fn a_zero_that_isnt_known_isnt_printed() {
    let line = "a = integrate(1/sqrt(sqrt((t - 3.913)^2)), t, -3.6, 19.799999999999997)";
    let Display::Shown(shown) = column(&[line]) else { panic!("{line}") };
    let Some(Worked::Approximate(n)) = shown.result else { panic!("{line}") };
    assert_eq!(n.to_string(), "approx(1)*10^1");
    let doc = written(&["a = integrate(1/sqrt(sqrt((t + 1.987)^2)), t, -4.1, 20.799999999999997)"]);
    assert_eq!(shows(&doc, "10*a"), "≈ 1.2e+02");
    // known to the units and beyond: as ever
    assert_eq!(value("100*integrate(sqrt(t^2), t, -1, 2)"), "≈ 250");
}

/// The searches work out a function with a slow tail in it, so its proof reaches them
/// (`numeric/measured.rs`).
#[test]
fn searches_over_a_slow_tail_keep_their_points() {
    let tail = "integrate(sin(t)/(t + sqrt(t)), t, 0, inf)";
    let surface = format!("f(x, y) = x^2 + y^2 + x*{tail}");
    let system = format!("F(x, y) = (x - y*{tail}, y - 1)");
    for (line, command, point) in [
        (&surface, "critical(f)", "(x, y) ≈ (-0.342079, 0), z ≈ -0.117018: min"),
        (&surface, "extrema(f, x^2 + y^2 = 1)", "(x, y) ≈ (1, 0), z ≈ 1.68416, λ ≈ 1.34208"),
        (&system, "equilibria(F)", "(x, y) ≈ (0.684159, 1): unstable node"),
    ] {
        let said = printed(&[line], command);
        assert!(said.contains(point), "{command}: {said}");
    }
}

/// A listed point's numbers stop where their digits do, as `show`'s: `1.2e+02`, not `120`
/// (round 35, P3).
#[test]
fn a_listed_points_digits_short_of_the_units_are_written_so() {
    let doc = written(&[ROOTS]);
    let listed = |command: &str| {
        let out = document::commands::run(&doc, command);
        out.messages.iter().map(|m| m.text.clone()).collect::<Vec<_>>().join("\n")
    };
    // two digits known, as `show` has it
    assert_eq!(shows(&doc, "120 + 100000*(a - 2.768765)"), "≈ 1.2e+02");
    let critical = listed("critical(x^2 + y^2 + sin(x*y)/10 + 120 + 100000*(a - 2.768765))");
    assert!(critical.contains("(x, y) ≈ (0, 0), z ≈ 1.2e+02: min"), "{critical}");
    // the multiplier and the value of a constrained point
    let extrema = listed("extrema(x^2 + y^2 + exp(x)/100 + 44000*a, x + y = 2)");
    assert!(extrema.contains("z ≈ 1.2183e+05, λ ≈ 2.0135: min"), "{extrema}");
    // an eigenvalue
    let rest = listed("equilibria(x' = -(120 + 100000*(a - 2.768765))*x + sin(x*y), y' = -y)");
    assert!(rest.contains("λ ≈ -1.2e+02, -1"), "{rest}");
}
