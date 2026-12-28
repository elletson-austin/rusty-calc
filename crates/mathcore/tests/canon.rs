//! The canonical form (Track C, C1c): the examples. The rules that must hold for every
//! input (it keeps the value, it's idempotent, order doesn't matter) are in properties.rs.

mod common;

use common::p;
use mathcore::Canon;

fn canon(text: &str) -> Canon {
    Canon::of(&p(text)).unwrap_or_else(|| panic!("{text} has a canonical form"))
}

/// The canonical form, printed.
fn canonical(text: &str) -> String {
    canon(text).to_expr().unwrap_or_else(|| panic!("{text} prints")).to_string()
}

#[track_caller]
fn same(a: &str, b: &str) {
    assert_eq!(canon(a), canon(b), "{a} and {b} should have the same canonical form");
}

#[track_caller]
fn different(a: &str, b: &str) {
    assert_ne!(canon(a), canon(b), "{a} and {b} should differ");
}

#[test]
fn like_terms_collect() {
    assert_eq!(canonical("x - x"), "0");
    assert_eq!(canonical("x + x"), "2*x");
    assert_eq!(canonical("3*x + 2*y - x + 5"), "2*x + 2*y + 5");
    assert_eq!(canonical("x*y + y*x"), "2*x*y");
    assert_eq!(canonical("pi*x + pi*x"), "2*pi*x");
}

#[test]
fn like_factors_collect() {
    assert_eq!(canonical("x*x"), "x^2");
    assert_eq!(canonical("x*x^2*x"), "x^4");
    assert_eq!(canonical("x^2*x^-1"), "x");
    assert_eq!(canonical("(x^2)^3"), "x^6");
    assert_eq!(canonical("(2*x)^2"), "4*x^2");
    assert_eq!(canonical("(x*y)^-1"), "1/(x*y)");
    assert_eq!(canonical("e^2*e"), "e^3");
    assert_eq!(canonical("x^0"), "1");
}

#[test]
fn a_quotient_of_equal_things_is_one() {
    // the hole at x = 0 is C1d's job (a guard), not the canonical form's
    assert_eq!(canonical("x/x"), "1");
    assert_eq!(canonical("sin(x)/sin(x)"), "1");
    assert_eq!(canonical("(x + 1)/(x + 1)"), "1");
}

#[test]
fn exact_coefficients_cancel_exactly() {
    assert_eq!(canonical("0.1*x + 0.2*x - 0.3*x"), "0");
    assert_eq!(canonical("0.1 + 0.2"), "0.3");
    assert_eq!(canonical("x/3 + x/6"), "x/2");
    assert_eq!(canonical("0.5*x"), "x/2");
}

#[test]
fn approximate_coefficients_stay_approximate() {
    assert_eq!(canonical("approx(0.5)*x + x"), "approx(1.5)*x");
    // only an exact zero vanishes
    assert_eq!(canonical("approx(0.5)*x - approx(0.5)*x"), "approx(0)*x");
    assert_eq!(canonical("x + approx(0)"), "x + approx(0)");
    // multiplied out only when taking the number back out gives the same sum: an exact
    // number over exact ones, or just a sign
    assert_eq!(canonical("approx(0.5)*(x + 1)"), "approx(0.5)*(x + 1)");
    assert_eq!(canonical("3*(x + approx(0.1))"), "3*(x + approx(0.1))");
    assert_eq!(canonical("-(x + approx(0.1))"), "-x - approx(0.1)");
    assert_eq!(canonical("x + approx(0.1) - (x + approx(0.1))"), "approx(0)"); // the x cancels exactly
    // a sum with an approximate first coefficient keeps it, up to sign
    same("y*(approx(0.5)*x + 1)", "-y*(-approx(0.5)*x - 1)");
    same("y*(approx(0)*x + 1)", "-y*(approx(0)*x - 1)");
}

#[test]
fn order_does_not_matter() {
    same("x + 1", "1 + x");
    same("x*y", "y*x");
    same("a + b + c", "c + (b + a)");
    same("a*b*c", "c*(b*a)");
    same("x - y", "-(y - x)");
    same("x/y", "x*y^-1");
    same("(x + 1)*y", "y*(1 + x)");
    same("y*(2*x + 2)", "2*y*(x + 1)");
    same("(1 - x)^2", "(x - 1)^2");
    same("1/(1 - x)", "-1/(x - 1)");
}

#[test]
fn nothing_is_expanded() {
    // multiplying out is `expand`'s job (C2a): x(x + 1) stays a product
    assert_eq!(canonical("x*(x + 1)"), "x*(x + 1)");
    assert_eq!(canonical("(x + 1)*(x + 1)"), "(x + 1)^2");
    assert_eq!(canonical("x*(x + 1) - (x + 1)*x"), "0");
    different("(x + 1)^2", "x^2 + 2*x + 1");
}

#[test]
fn a_number_times_one_sum_stays_a_product() {
    // as the whole expression (C2 decision 5), so `factor` can show a common number
    assert_eq!(canonical("2*(x + 1)"), "2*(x + 1)");
    assert_eq!(canonical("(4*x + 4)/2"), "2*(x + 1)");
    assert_eq!(canonical("-3*(x - y)"), "-3*(x - y)");
    different("2*x + 2", "2*(x + 1)");
    // a sum written out stays a sum, and so does one with nothing to take out
    assert_eq!(canonical("2*x + 2"), "2*x + 2");
    assert_eq!(canonical("(2*x + 1)*1"), "2*x + 1");
    assert_eq!(canonical("(2*x + 2)/2"), "x + 1");
    // a sum to the power 1, or times 1, is the sum, even with fractions in common
    same("(x + 1/2)^1", "x + 1/2");
    same("(x - 1/3)*1", "x - 1/3");
    same("-(x - 1/3)*1", "1/3 - x");
    // a sign alone is no number to take out
    assert_eq!(canonical("-1*(x + 1)"), "-x - 1");
    assert_eq!(canonical("-(x + 1)"), "-x - 1");
    // inside a bigger sum it's multiplied out, so things still cancel
    assert_eq!(canonical("x + 1 - (x + 1)"), "0");
    assert_eq!(canonical("2*(x + 1) - 2*x"), "2");
    assert_eq!(canonical("2*(x + 1) + 1"), "2*x + 3");
    assert_eq!(canonical("2*(x + 1) + 3*(x + 1)"), "5*(x + 1)");
    assert_eq!(canonical("3*(x + 1) - 2*(x + 1)"), "x + 1");
    // still the same as the same product written another way
    same("2*(x + 1)", "(x + 1)*2");
    same("2*(x + 1)", "(2*x + 2)*1");
    same("y*(2*x + 2)", "2*y*(x + 1)");
}

#[test]
fn groups_print_with_whole_coefficients() {
    // canonically 6·(x − 1/2)·(x + 1/3): the 6 is shared out among the groups
    assert_eq!(canonical("(2*x - 1)*(3*x + 1)"), "(2*x - 1)*(3*x + 1)");
    assert_eq!(canonical("(2*x - 1)^2"), "(2*x - 1)^2");
    assert_eq!(canonical("3*(2*x + 1)^2"), "3*(2*x + 1)^2");
    assert_eq!(canonical("y*(2*x - 1)*(3*x + 1)"), "y*(2*x - 1)*(3*x + 1)");
    // what's left of the number stays in front
    assert_eq!(canonical("(x + 1/2)/2"), "(2*x + 1)/4");
    // (groups in canonical order: x + 1/3 before x + 1/2)
    assert_eq!(canonical("(x + 1/2)*(x + 1/3)"), "(3*x + 1)*(2*x + 1)/6");
    // and in denominators
    assert_eq!(canonical("1/(2*x + 1)"), "1/(2*x + 1)");
    assert_eq!(canonical("(3*x + 1)/(2*x + 1)^2"), "(3*x + 1)/(2*x + 1)^2");
    assert_eq!(canonical("x/(x/2 + 1/3)"), "6*x/(3*x + 2)");
    // approximate groups are printed as they are
    assert_eq!(canonical("y*(x + approx(0.5))"), "y*(x + approx(0.5))");
}

#[test]
fn printing_order() {
    // variables alphabetically, higher powers first, the number last
    assert_eq!(canonical("1 + 2*x + x^2"), "x^2 + 2*x + 1");
    assert_eq!(canonical("y^2 + x*y + x^2"), "x^2 + x*y + y^2");
    assert_eq!(canonical("sin(x) + x"), "x + sin(x)");
    assert_eq!(canonical("1 + 1/x"), "1/x + 1");
    // negative coefficients print as subtraction; denominators under one bar
    assert_eq!(canonical("1 - x"), "-x + 1");
    assert_eq!(canonical("x - 2*y - 3"), "x - 2*y - 3");
    assert_eq!(canonical("-(x*y)"), "-x*y");
    assert_eq!(canonical("x*y^-1"), "x/y");
    assert_eq!(canonical("x/(2*y)"), "x/(2*y)");
    assert_eq!(canonical("2*x/3"), "2*x/3");
    assert_eq!(canonical("-2/(3*x^2)"), "-2/(3*x^2)");
    assert_eq!(canonical("-1/x"), "-1/x");
    assert_eq!(canonical("-x/2"), "-x/2");
    assert_eq!(canonical("x - x^2/3"), "-x^2/3 + x");
}

#[test]
fn function_arguments_are_canonical_too() {
    assert_eq!(canonical("sin(x + x)"), "sin(2*x)");
    assert_eq!(canonical("sin(x + 1) - sin(1 + x)"), "0");
    assert_eq!(canonical("(x + x)!"), "(2*x)!");
    assert_eq!(canonical("min(y + y, x)"), "min(2*y, x)");
    assert_eq!(canonical("diff(x*x, x)"), "diff(x^2, x)");
    // an integrand not defined everywhere stays an integral (C3, decision 5)
    assert_eq!(canonical("integrate(sqrt(t + t), t, 0, x + x)"), "integrate(sqrt(2*t), t, 0, 2*x)");
}

#[test]
fn only_integer_powers_combine() {
    // x^(1/3)·x^(2/3) isn't x for x < 0, and (x^2)^(1/2) is |x|: they stay as written
    assert_eq!(canonical("x^(1/3)*x^(2/3)"), "x^(1/3)*x^(2/3)");
    assert_eq!(canonical("(x^2)^(1/2)"), "sqrt(x^2)");
    assert_eq!(canonical("x^y*x^y"), "(x^y)^2");
    assert_eq!(canonical("2^(1/2)"), "sqrt(2)");
    assert_eq!(canonical("1/sqrt(2*pi)*(2*pi)^(-2x)*(2*pi)^(2x)"), canonical("(2*pi)^(-1/2)"));
    // sqrt(pi) is a power of pi, not a base that takes its own atom
    same("(sqrt(pi)*sqrt(sqrt(pi)))*pi", "sqrt(pi)*(sqrt(sqrt(pi))*pi)");
    assert_eq!(canonical("x^approx(2)"), "x^approx(2)");
}

#[test]
fn numbers_that_dont_work_out_stay_written() {
    assert_eq!(canonical("1/0"), "1/0");
    assert_eq!(canonical("x/(x - x)"), "x/0");
    // not 1/(2*0): reading that back, 2·0 is 0 and the 2 is lost
    assert_eq!(canonical("(1/2)/0"), "0.5/0");
    assert_eq!(canonical("0^(-2)"), "1/0");
    assert_eq!(canonical("-1/0/pi"), "-1/0/pi");
    assert_eq!(canonical("-1/(0*pi)"), "-1/0"); // 0·pi is 0
    assert_eq!(canonical("x/0^3*(1/0)"), "x/0");
    assert_eq!(canonical("(1/3)/0"), "1/3/0");
    // powers work out up to MAX_BITS (I3a: 2^1000 is its 302 digits); past it, as written
    assert_eq!(canonical("2^1000").len(), 302);
    assert_eq!(canonical("2^100000"), "2^100000");
    assert_eq!(canonical("2^100000*2^100000"), "2^200000");
    assert_eq!(canonical("(-2)^100001"), "(-2)^100001");
    assert_eq!(canonical("(1/3)^-100000"), "1/(1/3)^100000");
    // an exact sum that would have overflowed i128 is exact now
    let big = "100000000000000000000000000000000000000";
    assert_eq!(canonical(&format!("{big}*x + {big}*x + {big}*x")), "3e38*x");
    // a number that can't be multiplied into a sum exactly stays outside it
    assert_eq!(canonical("1e20*(x + 1e20)"), "1e20*(x + 1e20)");
}

#[test]
fn canonical_forms_read_back_as_themselves() {
    for text in [
        "x^2 + 2*x + 1",
        "x*(x + 1)",
        "-x*y/(2*z) + sin(x)^2",
        "2*y*(x + 1)^-3",
        "approx(1/3)*x - pi",
        "1/0 + 2^1000",
        "(x^(1/2))^3",
        "-(x + 1)^2",
        "2*(x + 1)",
        "-2*(x - 1/3)",
        "(2*x + 1)/4",
        "(2*x - 1)*(3*x + 1)/(2*y + 1)",
        "3*(2*x + 1)^2/(5*y - 2)^3",
        "100000000000000000000*(x + 1/3)",
    ] {
        let printed = canonical(text);
        assert_eq!(canonical(&printed), printed, "{text}");
    }
}

/// C4c: `sec(pi*s) {s in Z}` is (-1)^s, an atom that exists only where s is known to be a
/// whole number. The canonical form holds the value and the guard travels apart, so the
/// printed form alone reads back as a different atom: it must be read back under the same
/// guard. Where answers are shown (`simplify`, which keeps the guard as a piece) the guard
/// is printed and the answer reads back as itself.
#[test]
fn parity_forms_need_their_guard_to_read_back() {
    for text in ["sec(pi*s) {s in Z}", "cos(pi*s) {s in Z}", "(-1)^(s + 1) {s in Z}", "cos(pi*s)*x {s in Z}"]
    {
        let c = canon(text);
        let printed = c.to_expr().unwrap().to_string();
        // alone, the print is an ordinary power of -1 (not the parity atom)
        assert_ne!(Canon::of(&p(&printed)), Some(c.clone()), "{text} printed as {printed}");
        // with its guard, it is the same form
        assert_eq!(Canon::of(&p(&format!("{printed} {{s in Z}}"))), Some(c), "{text}");
        // what is shown keeps the guard, and shows the same thing again
        let shown = mathcore::simplify(&p(text)).to_expr().to_string();
        assert!(shown.contains("{s in Z}"), "{text} simplified to {shown}");
        assert_eq!(mathcore::simplify(&p(&shown)).to_expr().to_string(), shown, "{text}");
    }
}
