//! Simplifying through the canonical form, with guards (Track C, C1d): the examples.

mod common;

use common::{assert_close, p};
use mathcore::{Condition, Definitions, Expr, Func, Rel, compile, diff, parse, simplify, solve_with};

/// The simplified text with its guards, as `show` prints it.
fn s(text: &str) -> String {
    simplify(&parse(text).unwrap()).to_string()
}

#[test]
fn identities_and_like_terms() {
    assert_eq!(s("0 + x*1"), "x");
    assert_eq!(s("x - x"), "0");
    assert_eq!(s("2*3 + x^0"), "7");
    assert_eq!(s("x*2"), "2*x");
    assert_eq!(s("x + x"), "2*x");
    assert_eq!(s("x*x"), "x^2");
    assert_eq!(s("1 + x + x^2 + 2*x"), "x^2 + 3*x + 1");
    assert_eq!(s("x + 1 - (1 + x)"), "0");
    assert_eq!(s("0.1*x + 0.2*x - 0.3*x"), "0");
    assert_eq!(s("1/x + 1/x"), "2/x"); // nothing cancelled: no guard
}

#[test]
fn cancelled_denominators_become_guards() {
    assert_eq!(s("x/x"), "1 {x ≠ 0}");
    assert_eq!(s("x^2/x"), "x {x ≠ 0}");
    assert_eq!(s("(x + 1)/(x + 1)"), "1 {x + 1 ≠ 0}");
    assert_eq!(s("(2*x + 2)/(x + 1)"), "2 {x + 1 ≠ 0}");
    assert_eq!(s("x*y/(x*y)"), "1 {x ≠ 0}{y ≠ 0}");
    assert_eq!(s("x*y/x"), "y {x ≠ 0}");
}

/// The three rules the old simplify had that lost the hole at x = 0 now keep it.
#[test]
fn the_old_rules_that_lost_holes_keep_them() {
    assert_eq!(s("0*(1/x)"), "0 {x ≠ 0}");
    assert_eq!(s("(1/x)^0"), "1 {x ≠ 0}");
    assert_eq!(s("1/x - 1/x"), "0 {x ≠ 0}");
}

#[test]
fn vanished_partial_functions_become_guards() {
    assert_eq!(s("ln(x) - ln(x)"), "0 {x > 0}");
    assert_eq!(s("sqrt(x) - sqrt(x)"), "0 {x ≥ 0}");
    assert_eq!(s("asin(x) - asin(x)"), "0 {-1 ≤ x ≤ 1}");
    assert_eq!(s("x^(1/3) - x^(1/3)"), "0 {x ≥ 0}");
    assert_eq!(s("x^(-1/2) - x^(-1/2)"), "0 {x > 0}");
    assert_eq!(s("tan(x) - tan(x)"), "0 {tan(x) defined}");
    // a nonzero denominator already says it's defined
    assert_eq!(s("sqrt(x)/sqrt(x)"), "1 {x > 0}"); // √x ≠ 0 is x > 0
    assert_eq!(s("1/sqrt(x) - x^(-1/2)"), "0 {x > 0}");
    // total functions need no guard
    assert_eq!(s("sin(x) - sin(x)"), "0");
    assert_eq!(s("0*exp(x)"), "0");
}

#[test]
fn guards_that_always_hold_are_dropped() {
    assert_eq!(s("sqrt(2) - sqrt(2)"), "0");
    assert_eq!(s("2/2"), "1");
    assert_eq!(s("pi/pi"), "1");
    // decided exactly: π and e are positive, so a number times their powers has a sign
    assert_eq!(s("(2pi)/(2pi)"), "1");
    assert_eq!(s("e^2/e^2"), "1");
    assert_eq!(s("ln(pi) - ln(pi)"), "0");
    assert_eq!(s("asin(1/2) - asin(1/2)"), "0");
}

#[test]
fn guards_with_no_variables_are_decided_exactly_or_kept() {
    // f64 says tan(π/2) ≈ 1.6e16, and once dropped this guard (O2)
    assert_eq!(s("tan(pi/2) - tan(pi/2)"), "0 {tan(pi/2) defined}");
    // true, and decided by the intervals of `enclose.rs` (π − 3 > 0, sin 1 ≠ 0), so no guard
    assert_eq!(s("(pi - 3)/(pi - 3)"), "1");
    assert_eq!(s("sin(1)/sin(1)"), "1");
    // an interval can't prove a value is 0 (atan 2 + atan 3 − 3π/4 is), so that one is kept
    assert_eq!(
        s("(atan(2) + atan(3) - 3*pi/4)/(atan(2) + atan(3) - 3*pi/4)"),
        "1 {3*pi - 4*atan(2) - 4*atan(3) ≠ 0}"
    );
    // ones that fail are kept: there's no value anywhere (sin(π) is exactly 0, and f64
    // once said 1.2e-16 and dropped the guard)
    assert_eq!(s("sin(pi)/sin(pi)"), "0 {0 ≠ 0}");
    assert_eq!(s("sqrt(-pi) - sqrt(-pi)"), "0 {-pi ≥ 0}");
    assert_eq!(s("asin(2) - asin(2)"), "0 {-1 ≤ 2 ≤ 1}");
}

#[test]
fn undefined_stays_written() {
    assert_eq!(s("1/0"), "1/0");
    assert_eq!(s("x/0"), "x/0");
}

#[test]
fn guards_are_expressions() {
    let simplified = simplify(&parse("ln(x)/x - ln(x)/x").unwrap());
    assert_eq!(simplified.expr.to_string(), "0");
    assert_eq!(
        simplified.guards,
        vec![
            Condition::NonZero(parse("x").unwrap()),
            Condition::Compare {
                sides: vec![parse("x").unwrap(), parse("0").unwrap()],
                ops: vec![Rel::Greater]
            }
        ]
    );
}

/// A derivative that cancels keeps its hole when it's drawn: diff gives the tree as
/// differentiated when simplifying it would lose something, and `show` finds the guards.
#[test]
fn derivatives_keep_their_holes() {
    let d = diff(&parse("x^2/x").unwrap(), "x").unwrap();
    let f = compile(&d, &["x"]).unwrap();
    assert!(!f.eval(&[0.0]).is_finite(), "{d} at 0");
    assert_eq!(f.eval(&[3.0]), 1.0);
    assert_eq!(simplify(&d).to_string(), "1 {x ≠ 0}");
    // nothing cancelled: the simplified derivative
    assert_eq!(diff(&parse("x^3 + 1/x").unwrap(), "x").unwrap().to_string(), "3*x^2 - 1/x^2");
}

// ---- cancelling common factors, and the smaller of two forms (C2d) ----

#[test]
fn common_polynomial_factors_cancel_with_a_guard() {
    assert_eq!(s("(x^2 - 1)/(x - 1)"), "x + 1 {x - 1 ≠ 0}");
    assert_eq!(s("(x^2 + x)/x"), "x + 1 {x ≠ 0}");
    assert_eq!(s("(x^2 - 1)/(x^2 + 2*x + 1)"), "(x - 1)/(x + 1)");
    assert_eq!(s("(x^4 - 1)/(x^2 - 1)"), "x^2 + 1 {x - 1 ≠ 0}{x + 1 ≠ 0}");
    assert_eq!(s("(x^3 + 1)/(x + 1)"), "x^2 - x + 1 {x + 1 ≠ 0}");
    // only the common part: what's left keeps its written form
    assert_eq!(s("(x^3 - x)/(x^2 - 2*x + 1)"), "(x^2 + x)/(x - 1)");
    // in any one atom, and term by term in a sum
    assert_eq!(s("(sin(y)^2 - 1)/(sin(y) - 1)"), "sin(y) + 1 {sin(y) - 1 ≠ 0}");
    assert_eq!(s("(x^2 - 1)/(x - 1) + 1"), "x + 2 {x - 1 ≠ 0}");
    // nothing in common: as before
    assert_eq!(s("(x^2 + 1)/(x - 1)"), "(x^2 + 1)/(x - 1)");
    assert_eq!(s("(x + 1)/(y + 1)"), "(x + 1)/(y + 1)");
    // two atoms or more: the gcd in several variables (c2-polynomials.md)
    assert_eq!(s("(x^2 - y^2)/(x - y)"), "x + y {x - y ≠ 0}");
    assert_eq!(s("x*y/(x*y + y^2)"), "x/(x + y) {y ≠ 0}");
    assert_eq!(s("(x^2 + 2*x*y + y^2)/(x^2 - y^2)"), "(x + y)/(x - y) {x + y ≠ 0}");
    assert_eq!(s("(x*y + y)/(x + 1)"), "y {x + 1 ≠ 0}");
}

#[test]
fn the_expanded_form_is_kept_only_when_smaller() {
    assert_eq!(s("x*(y + 1) - x*y"), "x");
    assert_eq!(s("(x + 1)^2 - x^2"), "2*x + 1");
    assert_eq!(s("(x + 1)^2"), "(x + 1)^2");
    assert_eq!(s("(x - 1)*(x + 1)"), "x^2 - 1");
    assert_eq!(s("x*(x + 1)"), "x*(x + 1)");
}

#[test]
fn a_cancelled_hole_is_still_a_hole_when_drawn() {
    let d = diff(&parse("(x^3 - x)/(x - 1)").unwrap(), "x").unwrap();
    let f = compile(&d, &["x"]).unwrap();
    assert!(f.eval(&[1.0]).is_nan(), "{d}");
    assert_eq!(f.eval(&[2.0]), 5.0);
}

/// Simplifying a simplified result changes nothing, also with an approximate zero kept as a
/// term (found by the 200 000-case property run, 2026-11-24; docs/design/cas/c2-polynomials.md,
/// "Found after C2").
#[test]
fn simplifying_twice_changes_nothing_with_an_approximate_zero() {
    for text in ["((pi + approx(0))/(-2) + pi^2)*pi", "pi*(pi^2 - pi/2 + approx(0))"] {
        let once = simplify(&parse(text).unwrap());
        let twice = simplify(&once.expr);
        assert_eq!(twice.expr, once.expr, "{text} → {once} → {twice}");
    }
}

#[test]
fn square_roots_of_fractions_are_exact() {
    // C4: the roots the quadratic formula gives, in one form each (as SymPy writes them)
    assert_eq!(s("sqrt(4)"), "2");
    assert_eq!(s("sqrt(8)"), "2*sqrt(2)");
    assert_eq!(s("sqrt(1/2)"), "sqrt(2)/2");
    assert_eq!(s("1/sqrt(2)"), "sqrt(2)/2");
    assert_eq!(s("sqrt(2)^2"), "2");
    assert_eq!(s("sqrt(2)*sqrt(8)"), "4");
    assert_eq!(s("sqrt(2)^3"), "2*sqrt(2)");
    assert_eq!(s("sqrt(12)/4"), "sqrt(3)/2");
    // different radicals stay apart (√x² is |x|, not x: untouched)
    assert_eq!(s("sqrt(2)*sqrt(3)"), "sqrt(6)");
    // (sqrt(x))² is x, where x ≥ 0 (C5)
    assert_eq!(s("sqrt(x)^2"), "x {x ≥ 0}");
    // the sign of a + b√m is known exactly, so these guards are decided
    assert_eq!(s("(1 - sqrt(2))/(1 - sqrt(2))"), "1");
    assert_eq!(s("ln(3 - 2*sqrt(2)) - ln(3 - 2*sqrt(2))"), "0");
    assert_eq!(s("ln(2*sqrt(2) - 3) - ln(2*sqrt(2) - 3)"), "0 {2*sqrt(2) - 3 > 0}");
}

// ---- trig identities (C5; docs/design/cas/c5-trig-identities.md) ----

#[test]
fn sin_squared_plus_cos_squared_is_one() {
    assert_eq!(s("sin(x)^2 + cos(x)^2"), "1");
    assert_eq!(s("cos(2*x)^2 + sin(x + x)^2"), "1");
    assert_eq!(s("3*sin(x)^2 + 3*cos(x)^2 + y"), "y + 3");
    assert_eq!(s("x*sin(t)^2 + x*cos(t)^2"), "x");
    assert_eq!(s("sin(x)^2 + cos(x)^2 - 1"), "0");
    assert_eq!(s("(x + 1)^5*(sin(x)^2 + cos(x)^2)"), "(x + 1)^5");
    assert_eq!(s("ln(x + sin(x)^2 + cos(x)^2)"), "ln(x + 1)");
    assert_eq!(s("sqrt(sin(x*y)^2 + cos(x*y)^2)"), "1");
    assert_eq!(s("(sin(x)^2 + cos(x)^2)*(sin(y)^2 + cos(y)^2)"), "1");
}

#[test]
fn smaller_forms_are_taken() {
    assert_eq!(s("1 - sin(x)^2"), "cos(x)^2");
    assert_eq!(s("1 - cos(x)^2"), "sin(x)^2");
    assert_eq!(s("sin(x)^4 - cos(x)^4"), "2*sin(x)^2 - 1");
    assert_eq!(s("(1 - cos(x)^2)/sin(x)"), "sin(x) {sin(x) ≠ 0}");
}

#[test]
fn what_is_not_smaller_is_left_alone() {
    for same in [
        "sin(x)^2",
        "cos(x)^2",
        "sin(x)^2 - cos(x)^2",
        "sin(x)^2 + cos(y)^2",
        "sin(2*x)^2 + cos(x)^2",
        "sin(x)*cos(x)",
        "tan(x)^2",
        "cosh(x)^2 + sinh(x)^2",
    ] {
        let e = parse(same).unwrap();
        assert_eq!(s(same), simplify(&e).expr.to_string());
        assert_eq!(simplify(&e).expr, simplify(&simplify(&e).expr).expr, "{same}");
    }
    assert_eq!(s("sin(x)^2 + cos(y)^2"), "sin(x)^2 + cos(y)^2");
}

#[test]
fn a_denominator_that_is_one_needs_no_guard() {
    assert_eq!(s("1/(sin(x)^2 + cos(x)^2)"), "1");
    assert_eq!(s("y/(sin(x)^2 + cos(x)^2) - y"), "0");
}

/// What's left after a term reduces to 0 is weighed against its expanded form again.
#[test]
fn simplifying_a_reduced_form_again_changes_nothing() {
    let zero = "2*sin(x)*(sin(x)^2 + cos(x)^2 - 1)";
    let text = format!("(sin(x) + cos(2*y))*(sin(x) - cos(2*y)) + {zero}");
    assert_eq!(s(&text), "sin(x)^2 - cos(2*y)^2");
}

// ---- logs of exact numbers combine ----

#[test]
fn logs_of_positive_numbers_combine() {
    assert_eq!(s("ln(2) + ln(3)"), "ln(6)");
    assert_eq!(s("ln(0.5)/2 - ln(1/3)/2"), "ln(3/2)/2");
    assert_eq!(s("ln(2) - ln(3)"), "-ln(3/2)");
    assert_eq!(s("x + ln(2) + ln(3)"), "x + ln(6)");
    assert_eq!(s("ln(8) - 3*ln(2)"), "0");
    assert_eq!(s("ln(1/2) + ln(1/3)"), "-ln(6)");
    assert_eq!(s("ln(2)/2 + ln(3)/3"), "ln(72)/6");
    assert_eq!(s("log(2) + ln(5)"), "ln(10)");
    assert_eq!(s("x*(ln(2) + ln(3))"), "x*ln(6)");
}

/// ln(1/3) is −ln(3) (the user's call, 2026-12-25): a log of a number below 1 is minus the
/// log of its reciprocal, alone, in a product, under a power and in an exponent.
#[test]
fn a_log_of_a_number_below_one_turns_over() {
    assert_eq!(s("ln(1/3)"), "-ln(3)");
    assert_eq!(s("ln(0.5)"), "-ln(2)");
    assert_eq!(s("ln(2/3)"), "-ln(3/2)");
    assert_eq!(s("log(1/3)"), "-log(3)");
    assert_eq!(s("x*ln(1/3)"), "-x*ln(3)");
    assert_eq!(s("ln(1/2)*ln(1/3)"), "ln(2)*ln(3)");
    assert_eq!(s("ln(1/2)^2"), "ln(2)^2");
    assert_eq!(s("ln(1/3) + ln(3)"), "0");
    assert_eq!(s("1/ln(1/3)"), "-1/ln(3)");
    assert_eq!(s("x - ln(1/3)"), "x + ln(3)");
    for same in ["ln(3)", "ln(3/2)", "ln(-1/3)", "ln(0)", "ln(approx(0.5))", "ln(x/3)"] {
        assert_eq!(s(same), parse(same).unwrap().to_string(), "{same}");
    }
}

/// x·ln 2 + x·ln 3 is x·ln 6 (the user's call, 2026-12-25): logs of numbers combine where
/// they have the same other factors.
#[test]
fn logs_with_the_same_other_factors_combine() {
    assert_eq!(s("x*ln(2) + x*ln(3)"), "x*ln(6)");
    assert_eq!(s("x*ln(2) - x*ln(3)"), "-x*ln(3/2)");
    assert_eq!(s("x*ln(2)/2 + x*ln(3)/3"), "x*ln(72)/6");
    assert_eq!(s("pi*ln(2) + pi*ln(3)"), "pi*ln(6)");
    assert_eq!(s("x*ln(8) - 3*x*ln(2)"), "0");
    assert_eq!(s("sin(x)*ln(2) + sin(x)*ln(3)"), "sin(x)*ln(6)");
    assert_eq!(s("ln(2)/x + ln(3)/x"), "ln(6)/x");
    // each set of other factors by itself
    assert_eq!(s("x*ln(2) + y*ln(5) + x*ln(3) + y*ln(7)"), "x*ln(6) + y*ln(35)");
    assert_eq!(s("ln(2) + ln(3) + x*ln(5)"), "x*ln(5) + ln(6)");
    // a log that stays keeps its spelling
    assert_eq!(s("x*log(2) + ln(3) + ln(5)"), "x*log(2) + ln(15)");
    // one past its bounds doesn't stop another
    assert_eq!(s("1000*x*ln(2) + x*ln(3) + ln(2) + ln(3)"), "1000*x*ln(2) + x*ln(3) + ln(6)");
}

#[test]
fn other_logs_stay_apart() {
    for same in [
        "ln(x) + ln(2)",
        "ln(x) + ln(y)",
        "3*ln(2)",
        "ln(-2) + ln(-3)",
        "ln(2)*ln(3) + ln(5)",
        // which of the two would stay? neither combines
        "ln(2)*ln(3) + ln(2)*ln(5)",
        "x*ln(2) + y*ln(3)",
        "x*ln(2) + x^2*ln(3)",
        "ln(2) + pi*ln(3)",
        // past the bounds: the power of 2 would be 1000
        "1000*ln(2) + ln(3)",
    ] {
        let e = parse(same).unwrap();
        let found = simplify(&e).expr;
        assert!(found.to_string().matches("ln").count() == same.matches("ln").count(), "{same} → {found}");
    }
}

#[test]
fn identities_reach_every_level_of_a_nest() {
    // a level with nothing of its own is passed over, not what's inside it
    let nest = |inner: &str| format!("{}{inner}{}", "sin(1 + ".repeat(40), ")".repeat(40));
    assert_eq!(s(&nest("sin(x)^2 + cos(x)^2")), s(&nest("1")));
    assert_eq!(s("sin(x*(sin(y)^2 + cos(y)^2) + sin(x*(sec(y)^2 - tan(y)^2) + sin(x)))"), {
        "sin(x + sin(x + sin(x))) {sec(y) defined}"
    });
    // more levels than the 64 sums that are worked on, then one with something to do
    let idle = format!("{}x{}", "cos(".repeat(70), ")".repeat(70));
    assert_eq!(s(&format!("{idle} + sin(y*(sin(x)^2 + cos(x)^2))")), s(&format!("{idle} + sin(y)")));
}

#[test]
fn an_identity_beside_a_division_by_zero_ends() {
    // the 0 kept as a factor is its own only term: the degree once recursed into it forever
    assert_eq!(s("cos(x)^2/0"), "cos(x)^2/0");
    let _ = s("(cos(x)/0)^2 + sin(x)^2/0");
    let _ = s("(cos(x - 1)/(cos(x - 1) - cos(1 - x)))^2");
}

// ---- parity and double angles (C5) ----

#[test]
fn sine_and_tangent_are_odd_and_cosine_even() {
    assert_eq!(s("sin(-x)"), "-sin(x)");
    assert_eq!(s("cos(-x)"), "cos(x)");
    assert_eq!(s("tan(-x)"), "-tan(x)");
    assert_eq!(s("cos(-2*x - 1)"), "cos(2*x + 1)");
    assert_eq!(s("sin(-x) + sin(x)"), "0");
    // an argument that only starts negative is negated where its negative is there too
    assert_eq!(s("sin(1 - x)"), "sin(-x + 1)");
    assert_eq!(s("sin(1 - x) + sin(x - 1)"), "0");
    assert_eq!(s("cos(x - 1) - cos(1 - x)"), "0");
    // a minus that only shows once worked out
    assert_eq!(s("sin(cos(pi)*x) + sin(x)"), "0");
}

#[test]
fn double_angles_where_they_simplify() {
    assert_eq!(s("sin(2*x) - 2*sin(x)*cos(x)"), "0");
    assert_eq!(s("cos(2*x) - cos(x)^2 + sin(x)^2"), "0");
    assert_eq!(s("sin(2*x)/sin(x)"), "2*cos(x) {sin(x) ≠ 0}");
    assert_eq!(s("cos(2*x) + 2*sin(x)^2"), "1");
    assert_eq!(s("(1 - cos(2*x))/sin(x)"), "2*sin(x) {sin(x) ≠ 0}");
    assert_eq!(s("sin(2*x + 2) - 2*sin(x + 1)*cos(x + 1)"), "0");
    // alone, or where writing it out only grows, it stays
    assert_eq!(s("sin(2*x)"), "sin(2*x)");
    assert_eq!(s("cos(2*x) + 1"), "cos(2*x) + 1");
    assert_eq!(s("sin(2*x) + sin(x)"), "sin(x) + sin(2*x)");
}

/// Terms over denominators are put together where something then cancels (rational.rs).
#[test]
fn rational_sums_cancel_over_one_denominator() {
    assert_eq!(s("x/(x - 1) - 1/(x - 1)"), "1 {x - 1 ≠ 0}");
    assert_eq!(s("x^2/(x + 1) - 1/(x + 1)"), "x - 1 {x + 1 ≠ 0}");
    assert_eq!(s("x/(x^2 - 1) + 1/(x^2 - 1)"), "1/(x - 1) {x + 1 ≠ 0}");
    assert_eq!(s("x/(1 - x) - 1/(1 - x)"), "-1 {x - 1 ≠ 0}");
    assert_eq!(s("a*d/(a*d - b*c) - b*c/(a*d - b*c)"), "1 {a*d - b*c ≠ 0}");
    assert_eq!(s("(x + y)/(x*y) - 1/x - 1/y"), "0 {x ≠ 0}{y ≠ 0}");
    // in a factor, one level down
    assert_eq!(s("2*(x/(x - 1) - 1/(x - 1))"), "2 {x - 1 ≠ 0}");
    assert_eq!(s("y + y*(x/(x - 1) - 1/(x - 1))"), "2*y {x - 1 ≠ 0}");
    // the hole is still in the result: no guard
    assert_eq!(s("x/(x - 1)^2 - 1/(x - 1)^2"), "1/(x - 1)");
}

/// Nothing cancels: the sum stays as it was written, and a line asking for a form keeps it.
#[test]
fn rational_sums_with_nothing_to_cancel_stay() {
    assert_eq!(s("1/(x - 1) - 1/(x + 1)"), "1/(x - 1) - 1/(x + 1)");
    assert_eq!(s("1/x + 1/y"), "1/x + 1/y");
    assert_eq!(s("x/(x - 1)^2 + 1/(x - 1)"), "1/(x - 1) + x/(x - 1)^2");
    let kept = mathcore::simplify_keeping_form(&parse("x/(x - 1) - 1/(x - 1)").unwrap());
    assert_eq!(kept.to_string(), "x/(x - 1) - 1/(x - 1)");
}

// ---- the other Pythagorean pairs, parity of sec, csc, cot, and roots of powers ----

#[test]
fn tan_sec_cot_csc_and_the_hyperbolic_pair() {
    assert_eq!(s("1 + tan(x)^2"), "sec(x)^2");
    assert_eq!(s("sec(x)^2 - 1"), "tan(x)^2");
    assert_eq!(s("sec(x)^2 - tan(x)^2"), "1 {sec(x) defined}");
    assert_eq!(s("1 + cot(x)^2"), "csc(x)^2");
    assert_eq!(s("csc(x)^2 - cot(x)^2"), "1 {csc(x) defined}");
    assert_eq!(s("cosh(x)^2 - sinh(x)^2"), "1");
    assert_eq!(s("1 + sinh(x)^2"), "cosh(x)^2");
    assert_eq!(s("cosh(x)^2 - 1"), "sinh(x)^2");
    assert_eq!(s("(sec(x) - 1)*(sec(x) + 1)"), "tan(x)^2");
}

#[test]
fn sec_is_even_and_csc_and_cot_are_odd() {
    assert_eq!(s("sec(-x)"), "sec(x)");
    assert_eq!(s("csc(-x)"), "-csc(x)");
    assert_eq!(s("cot(-2*x)"), "-cot(2*x)");
    assert_eq!(s("cot(-2*x)*cot(2*x)"), "-cot(2*x)^2");
}

#[test]
fn what_comes_out_of_a_root() {
    assert_eq!(s("sqrt(x^3)"), "x*sqrt(x)");
    assert_eq!(s("sqrt(x^5) - x^2*sqrt(x)"), "0 {x ≥ 0}");
    assert_eq!(s("sqrt((2*x + 1)^3) - (2*x + 1)*sqrt(2*x + 1)"), "0 {2*x + 1 ≥ 0}");
    assert_eq!(s("sqrt(x^3) - x*sqrt(x)"), "0 {x ≥ 0}");
    assert_eq!(s("sqrt(x)^3 - x*sqrt(x)"), "0 {x ≥ 0}");
    assert_eq!(s("cbrt(x)^3"), "x");
    assert_eq!(s("cbrt(x^3)"), "x");
    assert_eq!(s("cbrt(x^4)"), "x*cbrt(x)");
    assert_eq!(s("cbrt(x)^(-3)"), "1/x");
    // what would be bigger stays as written, as do odd powers of a root; and |x| isn't x
    for same in ["sqrt(x^5)", "sqrt(x)^3", "cbrt(x)^4", "sqrt(x^2)", "sqrt(x^6)"] {
        assert_eq!(s(same), same);
    }
}

/// A root written as a power has what comes out of it taken out as the call does, anywhere
/// in the expression; a cube root left over is written `cbrt`.
#[test]
fn both_spellings_of_a_root_of_a_power_agree() {
    for (power, call) in [
        ("(x^3)^(1/2)", "sqrt(x^3)"),
        ("1 + (x^3)^(1/2)", "1 + sqrt(x^3)"),
        ("sin((x^3)^(1/2))", "sin(sqrt(x^3))"),
        ("sqrt((x^3)^(1/2))", "sqrt(sqrt(x^3))"),
        ("(x^4)^(1/3)", "cbrt(x^4)"),
        ("(x^6)^(1/3)", "cbrt(x^6)"),
        ("2*(x^4)^(1/3) - x", "2*cbrt(x^4) - x"),
    ] {
        assert_eq!(s(power), s(call), "{power}");
    }
    assert_eq!(s("(x^3)^(1/2)"), "x*sqrt(x)");
    assert_eq!(s("(x^4)^(1/3)"), "x*cbrt(x)");
    // u^(1/3) has no value below 0, where cbrt(u) has one: what the result no longer says
    // is a guard
    assert_eq!(s("(x^3)^(1/3)"), "x {x ≥ 0}");
    assert_eq!(s("(x^(1/3))^3"), "x {x ≥ 0}");
    // |x| isn't x, and what would be bigger stays as written in either spelling
    for (power, kept) in [
        ("(x^2)^(1/2)", "sqrt(x^2)"),
        ("(x^6)^(1/2)", "sqrt(x^6)"),
        ("(x^5)^(1/2)", "sqrt(x^5)"),
        ("(sin(x)^3)^(1/2)", "sqrt(sin(x)^3)"),
        ("(x^(1/3))^4", "(x^(1/3))^4"),
    ] {
        assert_eq!(s(power), kept);
    }
    assert_eq!(s("sqrt(sin(x)^3)"), "sqrt(sin(x)^3)");
}

/// A number that isn't real isn't 0, whatever its form: (−1 + √3·i)/4 is kept as ¼ of
/// one sum, and `solve(x^-3 = 8, x)` left `≠ 0` on it as a guard.
#[test]
fn a_complex_root_is_not_guarded_against_zero() {
    let solved = |t: &str| solve_with(t, &Definitions::default()).unwrap().to_string();
    assert_eq!(
        solved("solve(x^-3 = 8, x)"),
        "x = 0.5; in ℂ also: x = (-1 - sqrt(3)*i)/4 or x = (-1 + sqrt(3)*i)/4"
    );
    assert_eq!(
        solved("solve(x^-3 = -8, x)"),
        "x = -0.5; in ℂ also: x = (1 - sqrt(3)*i)/4 or x = (1 + sqrt(3)*i)/4"
    );
    assert_eq!(
        solved("solve(1/x^3 = 8, x)"),
        "x = 0.5; in ℂ also: x = (-1 - sqrt(3)*i)/4 or x = (-1 + sqrt(3)*i)/4"
    );
}

// ---- nested fractions ---------------------------------------------------------

#[test]
fn nested_fractions_are_written_as_one() {
    assert_eq!(s("1/(1 + 1/x)"), "x/(x + 1) {x ≠ 0}");
    assert_eq!(s("(1 + 1/x)/(1 - 1/x)"), "(x + 1)/(x - 1) {x ≠ 0}");
    assert_eq!(s("1/(1/x + 1/y)"), "x*y/(x + y) {x ≠ 0}{y ≠ 0}");
    assert_eq!(s("1/(x + 1/x)"), "x/(x^2 + 1) {x ≠ 0}");
    assert_eq!(s("1/(1 + 1/(1 + 1/x))"), "(x + 1)/(2*x + 1) {x ≠ 0}{x + 1 ≠ 0}");
    assert_eq!(s("(1/x + 1/y)/(x + y)"), "1/(x*y) {x + y ≠ 0}");
    assert_eq!(s("-y/(x^2*(1 + y^2/x^2))"), "-y/(x^2 + y^2) {x ≠ 0}");
    // over one denominator it would be bigger: as it is
    assert_eq!(s("1/(1/x + 1/y + 1/z)"), "1/(1/x + 1/y + 1/z)");
}

/// The gcd in several variables meets (2x - 1) as an atom and x inside it: what it leaves
/// is a fraction in x alone, which one simplify must cancel too.
#[test]
fn a_cancellation_across_atoms_is_finished_at_once() {
    let text = "(cbrt((2*x - 1)^2)^(3) + sqrt((2*x - 1)^2)^(4))*cbrt((2*x - 1)^6)^(-1)";
    let before = parse(text).unwrap();
    let once = simplify(&before);
    assert_eq!(once.expr.to_string(), "4*x^2 - 4*x + 2");
    assert_eq!(simplify(&once.expr).expr, once.expr);
    let value = |e| compile(e, &["x"]).unwrap().eval(&[1.7]);
    assert!((value(&before) - value(&once.expr)).abs() < 1e-9);
}

/// A guard that every real value satisfies is dropped, not kept and then misjudged.
/// `sqrt(u)` needs u ≥ 0; where u is an even power, every real x satisfies it. Kept, the
/// guard was expanded to its monomials, and near x = −1 that expansion is catastrophic in
/// f64 — `(x + 1)^6` is 1.4e−15 there while its monomials cancel into rounding noise that
/// can come out negative. The guard then read false and a correct answer became NaN.
/// Found by `roots_of_powers_keep_the_value` at 20k cases.
#[test]
fn a_guard_an_even_power_always_satisfies_is_dropped() {
    assert_eq!(s("sqrt((x + 1)^6)^2"), "(x + 1)^6");
    assert_eq!(s("sqrt(x^2)^2"), "x^2");
    assert_eq!(s("sqrt((x^2 + 1)^4)^2"), "(x^2 + 1)^4");
    // the value survives where the guard used to fail
    let text = "sqrt((x + 1)^6)^(2)*cbrt((x)^1)^(1)*cbrt((x)^1)^(1)";
    let (before, once) = (parse(text).unwrap(), simplify(&parse(text).unwrap()));
    let at = |e: &mathcore::Expr, x| compile(e, &["x"]).unwrap().eval(&[x]);
    for x in [-0.996_672_673_301_474, -1.0, -0.5, 0.0, 2.0] {
        let (a, b) = (at(&before, x), at(&once.to_expr(), x));
        assert!(a.is_finite() && b.is_finite() || a.is_nan() && !b.is_finite(), "at {x}: {a} vs {b}");
        if a.is_finite() {
            assert!((a - b).abs() <= 1e-7 * (1.0 + a.abs()), "at {x}: {a} vs {b}");
        }
    }
}

/// An odd power keeps its guard: `sqrt(x^3)` really is undefined below 0, so nothing here
/// may drop it. Nor may a negative multiple of a square (−x² ≥ 0 holds only at 0).
#[test]
fn an_odd_power_and_a_negative_square_keep_their_guards() {
    assert_eq!(s("sqrt(x^3)^2"), "x^3 {x ≥ 0}"); // x³ ≥ 0 reduces to x ≥ 0 already
    assert_eq!(s("sqrt(-x^2)^2"), "-x^2 {-x^2 ≥ 0}");
    assert_eq!(s("sqrt(x^2 - 1)^2"), "x^2 - 1 {x^2 - 1 ≥ 0}");
}

/// A piecewise whose conditions hold no variables is decided: the branch that holds is the
/// value. Without this, `taylor` of a `min` or `max` (whose derivative is a piecewise since
/// D4) printed its conditions unevaluated at the point — `{1 < 0: 1, 0 < 1: 0}*x` where
/// `0*x` was meant.
#[test]
fn a_piecewise_with_no_variables_in_its_conditions_is_decided() {
    assert_eq!(s("{1 < 0: 1, 0 < 1: 5}"), "5");
    assert_eq!(s("{0 < 1: 2 + 3}"), "5");
    assert_eq!(s("{1 < 0: 1, 2 < 1: 5, 7}"), "7"); // none holds: the otherwise
    // inside a larger expression, and more than one level deep
    assert_eq!(s("x*{1 < 0: 1, 0 < 1: 0} + 1"), "1");
    // a condition with a variable is left alone, as are the branches' own variables
    assert_eq!(s("{x < 0: -x, 0 <= x: x}"), "{x < 0: -x, 0 ≤ x: x}");
    assert_eq!(s("{0 < 1: x^2 - x^2}"), "0");
    // no branch holds and no otherwise: no value, so nothing to reduce to
    assert_eq!(s("{1 < 0: 1}"), "{1 < 0: 1}");
}

/// `min` and `max` of two exact numbers are one of them: nothing is undecided there. Left
/// unfolded, `taylor(max(x, 1), x, 0, 2)` printed `max(0, 1)` where 1 was meant.
#[test]
fn min_and_max_of_exact_numbers_are_one_of_them() {
    assert_eq!(s("max(0, 1)"), "1");
    assert_eq!(s("min(0, 1)"), "0");
    assert_eq!(s("max(-3/2, -5/2)"), "-1.5"); // as -3/2 alone prints
    assert_eq!(s("min(2, 2)"), "2");
    // a variable, or a number that isn't exact, is still an atom
    assert_eq!(s("max(x, 1)"), "max(x, 1)");
    assert_eq!(s("max(pi, 1)"), "max(pi, 1)");
}

/// u^(1/2) and sqrt(u) are one atom, so they meet; u^(1/3) has no value below 0, where
/// cbrt(u) has one, so those two don't.
#[test]
fn a_half_power_is_a_square_root() {
    assert_eq!(s("x^(1/2) - sqrt(x)"), "0 {x ≥ 0}");
    assert_eq!(s("x^0.5*sqrt(x)"), "x {x ≥ 0}");
    assert_eq!(s("x^(-1/2) - 1/sqrt(x)"), "0 {x > 0}");
    assert_eq!(s("x^(-1/2)"), "1/sqrt(x)");
    assert_eq!(s("2^(1/2) - sqrt(2)"), "0");
    assert_eq!(s("12^(1/2) - 2*sqrt(3)"), "0");
    assert_eq!(s("x^(1/3) - cbrt(x)"), "-cbrt(x) + x^(1/3)");
    // |x|, not x
    assert_eq!(s("(x^2)^(1/2) - sqrt(x^2)"), "0");
    assert_eq!(s("sqrt(x^2) - x"), "-x + sqrt(x^2)");
}

/// The powers of a positive base meet whether one of them is written `sqrt`.
#[test]
fn a_square_root_of_a_positive_base_is_one_of_its_powers() {
    assert_eq!(s("sqrt(pi)*sqrt(pi)"), "pi");
    assert_eq!(s("pi/sqrt(pi)"), "sqrt(pi)");
    assert_eq!(s("pi*sqrt(pi) - pi^(3/2)"), "0");
    assert_eq!(s("sqrt(2)*2^(1/3) - 2^(5/6)"), "0");
    assert_eq!(s("sqrt(2)*2^x - 2^(x + 1/2)"), "0");
    // √12 is 2√3, so √3 beside a power of 12 is a half of it
    assert_eq!(s("12^(1/4)*12^(1/4)*12^(1/4) - 12^(3/4)"), "0");
    assert_eq!(s("sqrt(2)*8^x"), "sqrt(2)*8^x");
    assert_eq!(s("1/sqrt(2*pi) - (2*pi)^(-1/2)"), "0");
    assert_eq!(s("1/sqrt(2*pi)"), "sqrt(2*pi)/(2*pi)"); // as 1/sqrt(2) is sqrt(2)/2
    assert_eq!(s("1/sqrt(pi*sqrt(pi + 1))"), "1/sqrt(pi*sqrt(pi + 1))"); // not written twice
    // no {-1 > 0}: that root is not real
    assert_eq!(s("sqrt(-1)*(1/sqrt(-1))"), "1 {sqrt(-1) ≠ 0}");
}

/// Exact trig values reach the integrals: ∫₀^(π/2) 1/(2 + cos x) printed with tan(π/4).
#[test]
fn a_definite_integral_through_a_textbook_angle_is_written_out() {
    let text = "integrate(1/(2 + cos(x)), x, 0, pi/2)";
    assert_eq!(parse(text).unwrap().to_string(), "pi*sqrt(3)/9");
}

/// 1/q^approx(1e300) merges to q^approx(-1e300), which is approx(0), as reading it says
/// (found by `canon_reads_back_as_itself`).
#[test]
fn a_merged_power_that_works_out_is_worked_out() {
    assert_eq!(s("1/(2726402525682093/10000000000)^approx(1e300)"), "approx(0)");
}

/// A root of a power of a number known positive comes down (round 34); a letter's sign isn't
/// known, so its roots keep their form and guards.
#[test]
fn a_root_of_a_positive_power_comes_down() {
    for (written, result) in [
        ("sqrt(e^2)", "e"),
        ("sqrt(e^4)", "e^2"),
        ("sqrt(pi^2)", "pi"),
        ("(e^2)^(1/3)", "e^(2/3)"),
        ("sqrt(pi^3)", "pi^(3/2)"),
        ("sqrt(1/e^2)", "1/e"),
        ("sqrt(e^x)", "e^(x/2)"),
        ("(e^2)^x", "e^(2*x)"),
        ("sqrt(4*e^2)", "2*e"),
        ("sqrt((1 - sqrt(2))^2)", "sqrt(2) - 1"),
        ("sqrt(sqrt(2))", "2^(1/4)"),
        ("cbrt(-8)", "-2"),
        ("8^(1/6)", "sqrt(2)"),
        ("4^(1/3)", "2^(2/3)"),
        ("4^x*4^(1/3 - x)*4^x", "2^(2/3)*4^x"),
        // not a power of a number known positive
        ("sqrt(x^2)", "sqrt(x^2)"),
        ("sqrt((pi + 1)^2)", "sqrt((pi + 1)^2)"),
        ("sqrt(2*e^2)", "sqrt(2*e^2)"),
        ("(e^(i*x))^y", "(e^(i*x))^y"),
    ] {
        assert_eq!(s(written), result, "{written}");
    }
}

#[test]
fn inverse_trig_at_textbook_values() {
    for (written, result) in [
        ("asin(1)", "pi/2"),
        ("asin(-1)", "-pi/2"),
        ("acos(1)", "0"),
        ("acos(-1)", "pi"),
        ("acos(0)", "pi/2"),
        ("asin(1/2)", "pi/6"),
        ("acos(sqrt(3)/2)", "pi/6"),
        ("acos(-sqrt(2)/2)", "3*pi/4"),
        ("atan(sqrt(3))", "pi/3"),
        ("atan(1/sqrt(3))", "pi/6"),
        ("atan(-1)", "-pi/4"),
        // not a textbook value
        ("atan(2)", "atan(2)"),
        ("asin(2)", "asin(2)"),
        ("asin(approx(0.5))", "asin(approx(0.5))"),
    ] {
        assert_eq!(s(written), result, "{written}");
    }
}

#[test]
fn one_to_any_real_power_is_one() {
    for (written, result) in [
        ("1^x", "1"),
        ("sqrt(1^x)", "1"),
        ("(3/3)^(x/2) + y", "y + 1"),
        ("1^(1/x)", "1 {x ≠ 0}"),
        // a power of i is several numbers, and approx(1) only rounds to 1
        ("1^(i*x)", "1^(i*x)"),
        ("approx(1)^x", "approx(1)^x"),
    ] {
        assert_eq!(s(written), result, "{written}");
    }
}

// ---- trig of inverse trig (round 35, C1) ----

#[test]
fn trig_of_inverse_trig_is_written_out() {
    assert_eq!(s("sin(asin(x))"), "x {-1 ≤ x ≤ 1}");
    assert_eq!(s("sin(acos(x))"), "sqrt(-x^2 + 1)");
    assert_eq!(s("sin(atan(x))"), "x/sqrt(x^2 + 1)");
    assert_eq!(s("cos(asin(x))"), "sqrt(-x^2 + 1)");
    assert_eq!(s("cos(acos(x))"), "x {-1 ≤ x ≤ 1}");
    assert_eq!(s("cos(atan(x))"), "1/sqrt(x^2 + 1)");
    assert_eq!(s("tan(asin(x))"), "x/sqrt(-x^2 + 1)");
    assert_eq!(s("tan(acos(x))"), "sqrt(-x^2 + 1)/x");
    assert_eq!(s("tan(atan(x))"), "x");
    // what disappeared must still be defined, said once
    assert_eq!(s("sin(acos(x)) - sin(acos(x))"), "0 {-1 ≤ x ≤ 1}");
    assert_eq!(s("cos(asin(sqrt(x)))"), "sqrt(-x + 1) {x ≥ 0}");
    assert_eq!(s("tan(acos(x)) - tan(acos(x))"), "0 {x ≠ 0}{-1 ≤ x ≤ 1}");
    assert_eq!(s("tan(atan(ln(x)))"), "ln(x)");
    assert_eq!(s("tan(atan(ln(x))) - ln(x)"), "0 {x > 0}");
    // with i, and what's out, stays as written
    assert_eq!(s("sin(atan(i*x))"), "sin(atan(i*x))");
    assert_eq!(s("sin(2*atan(x))"), "sin(2*atan(x))");
    assert_eq!(s("asin(sin(x))"), "asin(sin(x))");
}

/// Two of the forms write u twice, so past 40 nodes the call stays.
#[test]
fn trig_of_a_big_inverse_stays() {
    let big = (1..=12).map(|k| format!("x^{k}")).collect::<Vec<_>>().join(" + ");
    assert!(s(&format!("sin(atan({big}))")).starts_with("sin(atan("));
}

// ---- angles at pi/12 (round 35, C2) ----

#[test]
fn trig_at_multiples_of_pi_over_12() {
    assert_eq!(s("sin(pi/12)"), "(sqrt(6) - sqrt(2))/4");
    assert_eq!(s("cos(pi/12)"), "(sqrt(2) + sqrt(6))/4");
    assert_eq!(s("sin(5*pi/12)"), "(sqrt(2) + sqrt(6))/4");
    assert_eq!(s("tan(pi/12)"), "2 - sqrt(3)");
    assert_eq!(s("tan(5*pi/12)"), "sqrt(3) + 2");
    assert_eq!(s("sec(pi/12)"), "sqrt(6) - sqrt(2)");
    assert_eq!(s("csc(pi/12)"), "sqrt(2) + sqrt(6)");
    assert_eq!(s("atan(2 - sqrt(3))"), "pi/12");
    assert_eq!(s("asin((sqrt(6) - sqrt(2))/4)"), "pi/12");
    assert_eq!(s("asin(sqrt(6)/4 - sqrt(2)/4)"), "pi/12");
    assert_eq!(s("acos((sqrt(2) - sqrt(6))/4)"), "7*pi/12");
    assert_eq!(s("atan(-2 - sqrt(3))"), "-5*pi/12");
    // a pair of surds is written with the positive one first; no other sum changes
    assert_eq!(s("1 - sqrt(2)"), "1 - sqrt(2)");
    assert_eq!(s("sqrt(2) - sqrt(3)"), "sqrt(2) - sqrt(3)");
    assert_eq!(s("sqrt(3) - sqrt(5) - 1"), "sqrt(3) - sqrt(5) - 1");
    assert_eq!(s("x - sqrt(2)"), "x - sqrt(2)");
    assert_eq!(s("pi - 4"), "pi - 4");
}

fn value(e: &Expr) -> f64 {
    compile(e, &[]).unwrap().eval(&[])
}

/// Every function of every function of a number is worth the same simplified.
#[test]
fn every_function_of_a_function_keeps_its_value() {
    let mut compared = 0;
    for f in Func::ALL {
        for g in Func::ALL {
            for u in ["1/3", "-1/3", "2", "-5/2", "1", "0"] {
                let text = format!("{}({}({u}))", f.name(), g.name());
                let e = p(&text);
                let (written, simplified) = (value(&e), value(&simplify(&e).expr));
                if written.is_finite() && written.abs() < 1e12 && simplified.is_finite() {
                    assert!(
                        (simplified - written).abs() <= 1e-7 * (1.0 + written.abs()),
                        "{text}: {written}, {simplified}"
                    );
                    compared += 1;
                }
            }
        }
    }
    assert!(compared > 2000, "{compared}");
}

/// Only the six trig functions have values there: ln(pi/12) was csc's, found by comparing
/// random answers with the round before.
#[test]
fn every_function_keeps_its_value_at_twelfths_of_pi() {
    let mut compared = 0;
    for f in Func::ALL {
        for k in -30..=30 {
            let text = format!("{}({k}*pi/12)", f.name());
            let e = p(&text);
            let (written, simplified) = (value(&e), value(&simplify(&e).expr));
            // a pole's f64 is a huge number or not one; the simplified one stays undefined
            if written.is_finite() && written.abs() < 1e12 && simplified.is_finite() {
                assert_close(simplified, written, 1e-9, 1e-9);
                compared += 1;
            }
        }
    }
    assert!(compared > 1000, "{compared}");
}

// ---- one root per index (round 35, C3) ----

#[test]
fn numeric_roots_have_one_form() {
    assert_eq!(s("sqrt(2)*sqrt(3)"), "sqrt(6)");
    assert_eq!(s("sqrt(6)/sqrt(2)"), "sqrt(3)");
    for grouped in ["3^(1/3)*sqrt(3)*12^(1/3)", "3^(1/3)*(sqrt(3)*12^(1/3))", "(3^(1/3)*12^(1/3))*sqrt(3)"] {
        assert_eq!(s(grouped), "3*2^(2/3)*3^(1/6)", "{grouped}");
    }
    assert_eq!(s("10^(1/3)*4^(1/3)"), "2*5^(1/3)");
    for same in ["12^(1/3)", "18^(1/3)", "sqrt(6)"] {
        assert_eq!(s(same), same);
    }
    assert_eq!(s("2^(1/3)/3^(1/3)"), "18^(1/3)/3");
    // what's out stays
    assert_eq!(s("cbrt(2)*cbrt(3)"), "cbrt(2)*cbrt(3)");
    assert_eq!(s("sqrt(2)*2^x"), "2^(x + 0.5)");
    assert_eq!(s("sqrt(2)*sqrt(pi)"), "sqrt(2)*sqrt(pi)");
    // a root of roots too
    for (root, of) in [("(24^(1/3))^(1/3)", "24^(1/9)"), ("sqrt(12^(1/3))", "12^(1/6)")] {
        assert_eq!(s(root), s(of), "{root}");
    }
    // the same base however it is grouped with its powers with letters
    assert_eq!(s("(3*sqrt(2))^x*(3*sqrt(2))^(1/3)"), s("(3*sqrt(2))^(x + 1/3)"));
    // a power with letters takes its own prime, however it was grouped
    assert_eq!(s("sqrt(2)*sqrt(3)*2^x"), s("sqrt(6)*2^x"));
}

// ---- quotients of a pair cancel as a whole (round 35, C4) ----

#[test]
fn a_quotient_of_a_pair_cancels() {
    assert_eq!(s("cos(x)^2/(1 - sin(x))"), "sin(x) + 1 {sin(x) - 1 ≠ 0}");
    assert_eq!(s("sin(x)^2/(1 + cos(x))"), "-cos(x) + 1 {cos(x) + 1 ≠ 0}");
    assert_eq!(s("tan(x)^2/(sec(x) - 1)"), "sec(x) + 1 {sec(x) - 1 ≠ 0}");
    assert_eq!(s("cot(x)^2/(csc(x) + 1)"), "csc(x) - 1 {csc(x) + 1 ≠ 0}");
    assert_eq!(s("sinh(x)^2/(cosh(x) - 1)"), "cosh(x) + 1 {cosh(x) - 1 ≠ 0}");
    assert_eq!(s("x + cos(x)^2/(1 - sin(x))"), "x + sin(x) + 1 {sin(x) - 1 ≠ 0}");
    // nothing shared, two arguments, or not a polynomial in one of the pair: as written
    assert_eq!(s("sin(x)/(1 - cos(x))"), "-sin(x)/(cos(x) - 1)");
    assert_eq!(s("cos(x)^2/(1 - sin(y))"), "-cos(x)^2/(sin(y) - 1)");
    assert_eq!(s("cos(x)^3/(1 - sin(x))"), "-cos(x)^3/(sin(x) - 1)");
}
