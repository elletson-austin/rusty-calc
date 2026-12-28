//! Integrals of |u|, sign, min, max and cases, stretch by stretch (round 35, I1;
//! docs/design/cas/c3-integration.md, "By cases").

mod common;

use common::p;
use mathcore::{Cause, Verdict, antiderivative, antiderivative_verdict, parse};

fn shown(f: &str) -> String {
    parse(f).unwrap_or_else(|e| panic!("{f}: {e}")).to_string()
}

fn integral(f: &str) -> String {
    shown(&format!("integrate({f}, x)"))
}

fn refused(f: &str) -> bool {
    matches!(antiderivative_verdict(&p(f), "x"), Ok(Verdict::CantTell(_)))
}

#[test]
fn the_design_table() {
    assert_eq!(integral("abs(x)"), "{x < 0: -x^2/2, x^2/2}");
    assert_eq!(integral("abs(x - 1)"), "{x < 1: -x^2/2 + x, x^2/2 - x + 1}");
    assert_eq!(integral("sign(x)"), "{x < 0: -x, x}");
    assert_eq!(integral("{x < 1: x, x^2}"), "{x < 1: x^2/2, x^3/3 + 1/6}");
    assert_eq!(integral("min(x, 1)"), "{x < 1: x^2/2, x - 0.5}");
    assert_eq!(integral("{x < 1: x, x > 2: x^2}"), "{x < 1: x^2/2, x > 2: x^3/3}");
    assert_eq!(integral("{x < a: x, x^2}"), "{x < a: x^2/2, -a^3/3 + a^2/2 + x^3/3}");
    assert_eq!(integral("x*abs(x)"), "{x < 0: -x^3/3, x^3/3}");
}

#[test]
fn written_cases_stay_where_one_formula_serves_each() {
    assert_eq!(integral("{x > 0: x, -x}"), "{x > 0: x^2/2, -x^2/2}");
    assert_eq!(integral("{1 > x: x, x^2}"), "{1 > x: x^2/2, x^3/3 + 1/6}");
    assert_eq!(integral("{x <= 1: x, x^2}"), "{x ≤ 1: x^2/2, x^3/3 + 1/6}");
    assert_eq!(integral("{x <= 1: x, x >= 2: x^2}"), "{x ≤ 1: x^2/2, x ≥ 2: x^3/3}");
    assert_eq!(integral("{x < 0: 1/x, 1}"), "{x < 0: ln(abs(x)), x}");
    // first match wins: x > 3 never does
    assert_eq!(integral("{x < 0: 1, x > 1: 2, x > 3: 3}"), "{x < 0: x, x > 1: 2*x}");
}

#[test]
fn left_to_right_where_a_written_case_needs_two_formulas() {
    assert_eq!(integral("{x^2 < 1: 1, 0}"), "{x < -1: 0, x < 1: x + 1, 2}");
    assert_eq!(integral("abs(x^2 - 1)"), "{x < -1: x^3/3 - x, x < 1: -x^3/3 + x + 4/3, x^3/3 - x + 8/3}");
    assert_eq!(integral("max(min(x, 2), 0)"), "{x < 0: 0, x < 2: x^2/2, 2*x - 2}");
    assert_eq!(
        integral("{x < 0: 1, x > 1: {x < 2: 1, x^2}}"),
        "{x < 0: x, 1 < x < 2: x, x ≥ 2: x^3/3 - 2/3}"
    );
}

#[test]
fn poles_are_breakpoints() {
    assert_eq!(integral("abs(1/x)"), "{x < 0: -ln(abs(x)), ln(abs(x))}");
    assert_eq!(integral("sign(1/x)"), "{x < 0: -x, x}");
}

#[test]
fn what_stays_unanswered() {
    for f in [
        "floor(x)",
        "abs(sin(x))",
        "min(sin(x), cos(x))",
        "abs(tan(x))",
        "abs(a*x - 1)",
        "abs(x)*x^x",
        // nine breakpoints
        "abs(x*(x-1)*(x-2)*(x-3)*(x-4)*(x-5)*(x-6)*(x-7)*(x-8))",
    ] {
        assert!(refused(f), "∫ {f}");
    }
}

#[test]
fn a_piece_without_an_antiderivative_gives_its_reason() {
    let why = |f: &str| match antiderivative_verdict(&p(f), "x") {
        Ok(Verdict::CantTell(why)) => match why.cause {
            Cause::NoAntiderivative { why, .. } => format!("{why:?}"),
            other => panic!("{other:?}"),
        },
        other => panic!("∫ {f}: {other:?}"),
    };
    assert_eq!(why("abs(x)*sin(sin(x))"), why("sin(sin(x))*x"));
}

#[test]
fn steps_start_with_the_split() {
    let first = |f: &str| antiderivative(&p(f), "x").unwrap().steps[0].to_string();
    for (f, line) in [
        ("abs(x)", "split at x = 0, where abs(x) changes; each piece on its own"),
        (
            "abs(x) + abs(x - 1)",
            "split at x = 0 and x = 1, where abs(x) and abs(x - 1) change; each piece on its own",
        ),
        ("min(x, 1)", "split at x = 1, where min(x, 1) changes; each piece on its own"),
        ("max(x, x^2)", "split at x = 0 and x = 1, where max(x, x^2) changes; each piece on its own"),
        ("{x < 1: x, x^2}", "split at x = 1, where the cases change; each piece on its own"),
        (
            "sign(x) + abs(x - 1) + abs(x - 2)",
            "split at x = 0, x = 1 and x = 2, where sign(x), abs(x - 1) and abs(x - 2) change; each piece on its own",
        ),
        // what never changes isn't named
        ("abs(x^2 + 1) + abs(x)", "split at x = 0, where abs(x) changes; each piece on its own"),
        ("abs(x - a)", "split at x = a, where abs(x - a) changes; each piece on its own"),
    ] {
        assert_eq!(first(f), line, "{f}");
    }
}

#[test]
fn definite_with_number_bounds() {
    assert_eq!(shown("integrate(max(x, x^2), x, 0, 2)"), "17/6");
    assert_eq!(shown("integrate(max(x, x^2), x, 2, 0)"), "-17/6");
    assert_eq!(shown("integrate({x < 1: x, x^2}, x, 0, 2)"), "17/6");
    assert_eq!(shown("integrate(min(x, 1), x, 0, 3)"), "2.5");
}

#[test]
fn definite_with_one_letter_bound() {
    assert_eq!(shown("integrate(abs(x), x, 0, a)"), "{a < 0: -a^2/2, a^2/2}");
    assert_eq!(shown("integrate(abs(x), x, 1, a)"), "{a < 0: -a^2/2 - 0.5, a^2/2 - 0.5}");
    assert_eq!(shown("integrate(abs(x), x, a, 1)"), "{a < 0: a^2/2 + 0.5, -a^2/2 + 0.5}");
    // two letters stay the integral
    assert_eq!(shown("integrate(abs(x), x, a, b)"), "integrate(abs(x), x, a, b)");
}

#[test]
fn breakpoints_that_are_roots_once_simplified() {
    assert_eq!(integral("abs(e^x - 1)"), "{x < 0: x - e^x, -x + e^x - 2}");
    assert_eq!(integral("abs(2*x - pi)"), "{x < pi/2: pi*x - x^2, pi^2/2 - pi*x + x^2}");
    assert_eq!(shown("integrate(abs(x^2 - 2), x, -3, 3)"), "16*sqrt(2)/3 + 6");
    assert_eq!(shown("integrate(abs(sin(x) - 1/2), x, -3, 3)"), "-2*pi/3 + 2*sqrt(3) + 3");
    // e^ln(3) isn't 3 to `simplify`, so nothing can be proven beside ln 3
    assert!(refused("abs(e^x - 3)"));
}
