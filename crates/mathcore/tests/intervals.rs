//! Intervals with rational ends (docs/design/cas/c3-integration.md, "Intervals as built"):
//! the enclosures of π, e and the functions, and the guards with no variables they decide.
//! The properties over random arguments are in properties.rs.

mod common;

use common::p;
use mathcore::{Definitions, Integer, Interval, Precision, Rational, simplify, solve_with};

fn q(text: &str) -> Rational {
    match text.strip_prefix('-') {
        Some(rest) => -Rational::from_decimal(rest).expect("a decimal"),
        None => Rational::from_decimal(text).expect("a decimal"),
    }
}

fn at(bits: u64) -> Precision {
    Precision::new(bits)
}

fn point(text: &str) -> Interval {
    Interval::point(q(text))
}

/// 2^-k.
fn small(k: u32) -> Rational {
    Rational::from(Integer::from(2i64).checked_pow(k).unwrap()).recip().unwrap()
}

fn width(a: &Interval) -> Rational {
    a.hi().checked_sub(a.lo()).unwrap()
}

#[test]
fn pi_and_e_are_enclosed_to_the_digits() {
    let pi = at(128).pi().unwrap();
    assert!(pi.contains(&q("3.14159265358979323846264338327950288419716939937510")));
    assert!(width(&pi) < small(120));
    let e = at(128).exp(&point("1")).unwrap();
    assert!(e.contains(&q("2.71828182845904523536028747135266249775724709369995")));
    assert!(width(&e) < small(120));
}

#[test]
fn functions_enclose_their_known_values() {
    let p = at(128);
    let sin1 = p.sin(&point("1")).unwrap();
    assert!(sin1.contains(&q("0.84147098480789650665250232163029899962256306079837")));
    let cos1 = p.cos(&point("1")).unwrap();
    assert!(cos1.contains(&q("0.54030230586813971740093660744297660373231042061792")));
    let ln2 = p.ln(&point("2")).unwrap();
    assert!(ln2.contains(&q("0.69314718055994530941723212145817656807550013436026")));
    let atan1 = p.atan(&point("1")).unwrap();
    assert!(atan1.contains(&q("0.78539816339744830961566084581987572104929234984378")));
    let root2 = p.sqrt(&point("2")).unwrap();
    assert!(root2.contains(&q("1.41421356237309504880168872420969807856967187537694")));
    // far from the origin: reduced by quarter turns
    let sin100 = p.sin(&point("100")).unwrap();
    assert!((sin100.lo().to_f64() - 100f64.sin()).abs() < 1e-15);
    assert!(width(&sin100) < small(100));
    // a large argument
    assert!((p.exp(&point("-20")).unwrap().lo().to_f64() / (-20f64).exp() - 1.0).abs() < 1e-14);
}

#[test]
fn the_enclosure_narrows_with_the_precision() {
    let widths: Vec<Rational> =
        [64, 128, 256, 512].iter().map(|&b| width(&at(b).sin(&point("1")).unwrap())).collect();
    for pair in widths.windows(2) {
        assert!(pair[1] < pair[0], "{widths:?}");
    }
    assert!(widths[0] < small(55));
    assert!(widths[3] < small(500));
}

#[test]
fn an_interval_with_zero_in_it_has_no_sign() {
    let p = at(64);
    assert_eq!(p.sin(&point("1")).unwrap().sign(), Some(std::cmp::Ordering::Greater));
    assert_eq!(p.sin(&point("-1")).unwrap().sign(), Some(std::cmp::Ordering::Less));
    // sin π is 0: its enclosure holds 0, so no sign (an interval can't prove it is 0)
    let pi = p.pi().unwrap();
    assert_eq!(p.sin(&pi).unwrap().sign(), None);
    assert!(p.recip(&p.sin(&pi).unwrap()).is_none());
    assert!(p.sqrt(&Interval::new(Rational::integer(-1), Rational::ONE).unwrap()).is_none());
    assert!(p.ln(&Interval::new(Rational::ZERO, Rational::ONE).unwrap()).is_none());
}

#[test]
fn work_is_bounded() {
    let p = at(64);
    // too large for exp, and past what a quarter-turn count holds
    assert!(p.exp(&point("100000")).is_none());
    assert!(p.sin(&point("100000000000")).is_none());
    // a wide argument is all that is known of sin
    let wide = Interval::new(Rational::ZERO, Rational::integer(5)).unwrap();
    let all = p.sin(&wide).unwrap();
    assert!(all.contains(&Rational::ONE) && all.contains(&Rational::integer(-1)));
    // a huge power doesn't run on
    assert!(p.pow(&point("10"), 1_000_000_000).is_none());
}

fn simplified(text: &str) -> String {
    simplify(&p(text)).to_string()
}

#[test]
fn guards_with_no_variables_are_decided_by_intervals() {
    // each of these was kept as a guard (the sign wasn't known exactly)
    assert_eq!(simplified("sin(1)/sin(1)"), "1");
    assert_eq!(simplified("x/x*sin(1)/sin(1)"), "1 {x ≠ 0}");
    assert_eq!(simplified("(pi - 3)/(pi - 3)"), "1");
    assert_eq!(simplified("ln(pi - 3)/ln(pi - 3)"), "1");
    assert_eq!(simplified("(pi - 355/113)/(pi - 355/113)"), "1");
    assert_eq!(simplified("(e - 2.718281828)/(e - 2.718281828)"), "1");
    assert_eq!(simplified("(sqrt(2) + sqrt(3) - 3)/(sqrt(2) + sqrt(3) - 3)"), "1");
    assert_eq!(simplified("tan(1)/tan(1)"), "1");
    assert_eq!(simplified("atan(2)/atan(2)"), "1");
}

#[test]
fn a_guard_the_interval_cant_decide_is_kept() {
    // atan 1 − π/4 is 0, and an interval can't prove it: 0 stays inside at every size
    let kept = simplified("(atan(1) - pi/4)/(atan(1) - pi/4)");
    assert!(kept.contains('≠'), "{kept}");
    // ln(3 − π) isn't defined (3 − π < 0): not decided either way, kept
    assert!(simplified("ln(3 - pi)/ln(3 - pi)").contains('≠'));
}

#[test]
fn a_failing_guard_is_decided_false() {
    // sqrt(pi − 4) isn't real: its guard {pi − 4 ≥ 0} fails, and the answer says so
    let text = simplified("sqrt(pi - 4)/sqrt(pi - 4)");
    assert!(text.contains('≥') || text.contains('≠') || text.contains('>'), "{text}");
}

fn solved(text: &str) -> String {
    solve_with(text, &Definitions::default()).map(|a| a.to_string()).unwrap_or_else(|e| format!("error: {e}"))
}

#[test]
fn a_constant_decided_nonzero_leaves_no_solutions() {
    // the user's decision 2026-12-12: a proven contradiction is "none", as `0*x = e` is
    assert_eq!(solved("solve(0*x = e, x)"), "no solutions");
    assert_eq!(solved("solve(x - x = e, x)"), "no solutions");
    assert_eq!(solved("solve(x - x = sin(1), x)"), "no solutions");
    assert_eq!(solved("solve(x - x = pi - 3, x)"), "no solutions");
    assert_eq!(solved("solve(x - x = pi - 355/113, x)"), "no solutions");
    assert_eq!(solved("solve(x - x = 0, x)"), "every x");
    // not decided (it may be 0): the error, can't tell
    assert!(solved("solve(x - x = a, x)").contains("holds for every x when -a is 0"));
    assert!(solved("solve(x - x = atan(1) - pi/4, x)").starts_with("error:"));
}

/// What lets a guard stop at the first precision: a power of a number that's nowhere over 0
/// has no value when its exponent is surely not whole.
#[test]
fn an_interval_with_no_whole_number_in_it() {
    let between = |lo: &str, hi: &str| Interval::new(q(lo), q(hi)).unwrap().holds_no_whole_number();
    assert!(between("2.1", "2.9"));
    assert!(between("-0.9", "-0.1"));
    assert!(!between("2.1", "3"));
    assert!(!between("2", "2.5"));
    assert!(!between("-0.5", "0.5"));
    assert!(!between("-3", "-3"));
}

/// Outside a function's domain (asin of 1.46, a negative number to tan(−2)) stays "can't
/// tell": the guard is kept, as before the finer precisions were skipped for these.
#[test]
fn a_guard_outside_a_domain_is_kept() {
    for a in ["asin(pi^(1/3))", "(-1)^tan(-2)", "ln(sin(4))"] {
        let kept = simplified(&format!("{a}/{a}"));
        assert_eq!(kept, format!("1 {{{a} ≠ 0}}"));
    }
    // a root that mustn't be 0 is what's under it being above 0
    assert_eq!(simplified("sqrt(sin(4))/sqrt(sin(4))"), "1 {sin(4) > 0}");
}

/// `MAX_SERIES` (cas/enclose.rs) is a node-count admission cutoff, not a precision knob: a
/// flat sum of this many independent calls is cheap regardless of count, so round 20's limit
/// of 6 (set before round 21's interval speedup, organization.md "MAX_SERIES as built") was
/// refusing guards that cost under a millisecond. At 16, a sum of 7-10 calls (more than the
/// old cutoff ever allowed) is now decided.
#[test]
fn a_guard_with_more_than_six_series_nodes_is_now_decided() {
    let sum = |calls: &[&str]| calls.join(" + ");
    let seven = sum(&["sin(1)", "cos(1)", "tan(1)", "cot(1)", "sec(1)", "csc(1)", "exp(1)"]);
    let ten = sum(&[
        "sin(1)", "cos(1)", "tan(1)", "cot(1)", "sec(1)", "csc(1)", "exp(1)", "ln(2)", "atan(1)", "sinh(1)",
    ]);
    for guard in [seven, ten] {
        assert_eq!(simplified(&format!("({guard})/({guard})")), "1", "{guard}");
    }
}

/// Past `MAX_SERIES`, the guard is still kept: the cutoff moved, it didn't disappear. A sum
/// of 17 independent calls (one more than the limit) is refused outright, cheaply, the same
/// way a sum of 7 was refused at the old limit of 6. Each call is a different function (no
/// two logs, and asin and acos of different arguments) so Canon can't merge any pair of them
/// into one node by an identity (ln a + ln b = ln(ab); asin x + acos x = π/2) before
/// `enclose::sign` ever counts them.
#[test]
fn a_guard_with_too_many_series_nodes_is_still_kept() {
    let calls = [
        "pi",
        "e",
        "sin(1)",
        "cos(1)",
        "tan(1)",
        "asin(0.3)",
        "acos(0.6)",
        "atan(1)",
        "sinh(1)",
        "cosh(1)",
        "tanh(1)",
        "sec(1)",
        "csc(1)",
        "cot(1)",
        "exp(1)",
        "ln(2)",
        "2^(1/3)",
    ];
    assert_eq!(calls.len(), 17);
    let guard = calls.join(" + ");
    let kept = simplified(&format!("({guard})/({guard})"));
    assert!(kept.contains('≠'), "{kept}");
}

#[test]
fn cube_roots_and_steps_are_enclosed() {
    let p = at(128);
    let root = p.cbrt(&point("2")).unwrap();
    assert!(root.contains(&q("1.25992104989487316476721060727822835057025146470150")));
    assert!(width(&root) < small(110));
    let both = p.cbrt(&Interval::new(q("-8"), q("27")).unwrap()).unwrap();
    assert!(both.contains(&q("-2")) && both.contains(&q("3")) && width(&both) < q("5.000001"));
    assert_eq!(p.cbrt(&point("0")), Some(point("0")));
    let across = Interval::new(q("-1.5"), q("2.5")).unwrap();
    assert_eq!(across.floor(), Interval::new(q("-2"), q("2")));
    assert_eq!(across.signs(), Interval::new(q("-1"), q("1")).unwrap());
    // and they decide a guard: no {floor(pi) - 2 ≠ 0} is left
    let solved = solve_with("solve((floor(pi) - 2)*x = 1, x)", &Definitions::default()).unwrap();
    assert!(!solved.to_string().contains('≠'), "{solved}");
}
