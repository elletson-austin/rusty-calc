//! V1: the roots in a range, proven (docs/design/confidence.md §5, "V1 as built").

use mathcore::{Definitions, Interval, Rational, narrowed, parse, roots_in, solve_with};

fn range(lo: &str, hi: &str) -> Interval {
    let end = |text: &str| {
        let (sign, digits) = text.strip_prefix('-').map_or((1, text), |rest| (-1, rest));
        let q = Rational::from_decimal(digits).unwrap();
        if sign < 0 { -q } else { q }
    };
    Interval::new(end(lo), end(hi)).unwrap()
}

/// How many roots are proven in the range, or why it isn't proven.
fn count(f: &str, lo: &str, hi: &str) -> Result<usize, String> {
    let r = range(lo, hi);
    roots_in(&parse(f).unwrap(), "x", &r, &r).map(|boxes| boxes.len()).map_err(|why| why.to_string())
}

fn shown(text: &str) -> String {
    solve_with(text, &Definitions::default()).unwrap().to_string()
}

#[test]
fn every_box_decided_is_all_of_them() {
    assert_eq!(count("cos(x) - x", "-5", "5"), Ok(1));
    assert_eq!(count("sin(x) - x/3", "-10", "10"), Ok(3));
    assert_eq!(count("e^x - 3*x", "-10", "10"), Ok(2));
    assert_eq!(count("e^x - x", "-10", "10"), Ok(0));
    assert_eq!(count("2^x - x^2", "-5", "5"), Ok(3));
    assert_eq!(count("abs(x) - cos(x)", "-3", "3"), Ok(2));
    assert_eq!(count("x^9 - 9*x^7 + 3*x^2 - 1", "-10", "10"), Ok(3));
}

#[test]
fn boxes_hold_their_roots_and_narrow_onto_them() {
    let f = parse("x^2 - 2").unwrap();
    let r = range("0", "5");
    let boxes = roots_in(&f, "x", &r, &r).unwrap();
    let [only] = &boxes[..] else { panic!("{boxes:?}") };
    let narrow = narrowed(&f, "x", only);
    assert!((narrow.lo().to_f64() - 2f64.sqrt()).abs() < 1e-12, "{narrow:?}");
    assert!((narrow.hi().to_f64() - 2f64.sqrt()).abs() < 1e-12, "{narrow:?}");
}

#[test]
fn a_root_at_an_end_or_on_a_cut() {
    assert_eq!(count("x*(x - 1)", "0", "1"), Ok(2));
    assert_eq!(count("sin(x)", "0", "3"), Ok(1));
    // a root where the domain ends can't be boxed: sqrt has no derivative at 0
    assert!(count("sqrt(x) - x", "0", "5").is_err());
    assert_eq!(count("sqrt(x) - 1", "0", "5"), Ok(1));
    // 63/128 of [0, 128], where the first cut is made
    assert_eq!(count("sin(x - 63)", "0", "128"), Ok(41));
    // outside the range, clear of it, and too near to tell
    assert_eq!(count("x - 1.1", "0", "1"), Ok(0));
    assert_eq!(count("x - 1 - 1/2^50", "0", "1"), Err(near_end()));
    // 2^-50 inside the end is inside
    assert_eq!(count("x - 1 + 1/2^50", "0", "1"), Ok(1));
}

fn near_end() -> String {
    "a root is too near an end of the range to prove which side it is on".to_string()
}

#[test]
fn a_root_of_even_or_higher_order_is_not_claimed_unless_square_free_finds_it() {
    // a polynomial is replaced by its square-free part
    assert_eq!(count("(x - 1)^2*(x + 2)^3", "-5", "5"), Ok(2));
    assert_eq!(count("(x^5 - x - 1)^2", "-5", "5"), Ok(1));
    for f in ["e^x - 1 - x", "1 - cos(x)", "tan(x) - x", "(sin(x) - 1/2)^2"] {
        let why = count(f, "-2", "2").unwrap_err();
        assert!(why.contains("flat"), "{f}: {why}");
    }
}

#[test]
fn an_interval_of_roots_is_never_all() {
    for f in ["abs(x) - x", "sin(x)^2 + cos(x)^2 - 1", "x - x"] {
        assert!(count(f, "-5", "5").is_err(), "{f}");
    }
}

#[test]
fn a_root_must_be_where_the_function_is() {
    // no root at a pole, a hole or outside the domain
    assert_eq!(count("1/x", "-1", "1"), Ok(0));
    assert_eq!(count("tan(x)", "1", "2"), Ok(0));
    assert_eq!(count("ln(-1 - x^2)", "-5", "5"), Ok(0));
    assert_eq!(count("(x^2 - 1)/(x + 3)", "-5", "5"), Ok(2));
    // the numerator is 0 where the denominator is: not told apart from a root
    for f in ["(x^2 - 1)/(x - 1)", "1/tan(x)", "x/x - 1 + x^2/x"] {
        assert!(count(f, "-2", "2").is_err(), "{f}");
    }
}

#[test]
fn what_cannot_be_enclosed_is_said() {
    for f in ["floor(x) - 2", "gamma(x) - 2", "erf(x) - 1/2", "polygamma(1, x) - 1"] {
        assert!(count(f, "-5", "5").is_err(), "{f}");
    }
}

#[test]
fn what_is_shown_says_all_only_when_proven() {
    assert_eq!(
        shown("solve(1/x = sin(x), x, -5, 5)"),
        "all the roots in -5 ≤ x ≤ 5, approximate: x ≈ -2.772604708 or x ≈ -1.114157141 or x ≈ \
         1.114157141 or x ≈ 2.772604708"
    );
    assert_eq!(shown("solve(ln(-1 - x^2) = x, x, -5, 5)"), "no roots in -5 ≤ x ≤ 5");
    assert!(shown("solve(tan(x) = x, x, -6, 6)").starts_with("roots found in"));
    assert!(shown("solve(ln(x) = cos(x), x, 0.1, 10)").starts_with("all the roots in"));
    // the range's end is the nearest float to pi, not pi
    assert!(!shown("solve(sin(x) = x - pi, x, 0, pi)").starts_with("all"));
}

#[test]
fn a_root_the_search_missed_is_added() {
    // two roots 2^-40 apart: one float root, two proven boxes
    let text = shown("solve((cos(x) - x)*(cos(x) - x - 1/2^40) = 0, x, -5, 5)");
    assert!(text.starts_with("all the roots in") && text.matches("x ≈").count() == 2, "{text}");
}

/// "all the roots", and how many.
fn all_of(text: &str) -> usize {
    let said = shown(text);
    assert!(said.starts_with("all the roots in"), "{text}: {said}");
    said.matches("x ≈").count()
}

#[test]
fn a_domain_may_end_inside_the_range() {
    assert_eq!(
        shown("solve(sqrt(x) = cos(x), x, -10, 10)"),
        "all the roots in -10 ≤ x ≤ 10, approximate: x ≈ 0.6417143709"
    );
    assert_eq!(
        shown("solve(ln(x) = cos(x), x, -10, 10)"),
        "all the roots in -10 ≤ x ≤ 10, approximate: x ≈ 1.302964001"
    );
    assert_eq!(all_of("solve(ln(x) = x - 2, x, -5, 5)"), 2);
    assert_eq!(all_of("solve(x^x = 2, x, -5, 5)"), 1);
    // the derivative is infinite at both edges
    assert_eq!(all_of("solve(sqrt(4 - x^2) = e^x/2, x, -10, 10)"), 2);
    assert_eq!(all_of("solve(x^(3/2) = cos(x), x, -10, 10)"), 1);
    assert_eq!(all_of("solve(x*ln(x) = 1, x, -5, 5)"), 1);
    assert_eq!(all_of("solve(asin(x) = 1 - x, x, -5, 5)"), 1);
    assert_eq!(all_of("solve(acos(x) = x, x, -5, 5)"), 1);
    assert_eq!(all_of("solve(sqrt(x - 1)*ln(5 - x) = cos(x), x, -10, 10)"), 2);
    // the range starts at the edge
    assert_eq!(all_of("solve(sqrt(x) = cos(x), x, 0, 10)"), 1);
    // a root of the factor outside the domain isn't one
    assert_eq!(count("(x + 3)*(x - 2)*(sqrt(x) + 1)", "-5", "5"), Ok(1));
    assert_eq!(count("(x + 3)*(x - 2)/sqrt(x)", "-5", "5"), Ok(1));
    assert_eq!(count("sqrt(x - 1) + 1", "-5", "5"), Ok(0));
}

#[test]
fn a_root_at_the_edge_of_a_domain_is_never_claimed_complete() {
    for f in ["sqrt(x) - x*cos(x)", "sqrt(x)*(x - 2)", "(x - 2)*sqrt(x - 2)", "asin(x) - pi/2", "acos(x)"] {
        let why = count(f, "-5", "5").unwrap_err();
        assert!(why.contains("edge"), "{f}: {why}");
    }
    // x^x has a value at some points of the negative half only
    assert!(shown("solve(x^x = 1/4, x, -5, 5)").starts_with("roots found in"));
    // ln x + 1/x is -∞ + ∞ to intervals beside 0
    assert!(shown("solve(ln(x) + 1/x = 3, x, -10, 10)").starts_with("roots found in"));
}

#[test]
fn cube_roots_and_steps() {
    assert_eq!(all_of("solve(cbrt(x) = cos(x), x, -10, 10)"), 1);
    assert_eq!(all_of("solve(floor(x) = 10*x + 1/3, x, -5, 5)"), 1);
    assert_eq!(all_of("solve(ceil(x) = 10*x - 1/3, x, -5, 5)"), 1);
    assert_eq!(all_of("solve(sign(x) = 3*x - 5 + cos(x)/9, x, -5, 5)"), 1);
    // a jump from one side of 0 to the other is not a root, and not claimed either way
    assert!(count("floor(x) - x + 1/2", "-2", "2").is_err());
    assert!(count("sign(x)", "-2", "2").is_err());
}
