//! Solving (C4, docs/design/cas/c4-solving.md): `solve(x^2 = 2, x)`, exact first. C4a:
//! polynomials over ℝ, by factoring and the quadratic formula. Planted roots are in
//! properties.rs.

mod common;

use common::{p, roots_hold};
use mathcore::{
    Definitions, Expr, MathError, Solutions, compile_complex, expand, parse_definition, simplify, solve_with,
    substitute,
};

fn solve(args: &str) -> mathcore::Result<Solutions> {
    let answer = common::refusing(solve_with(&format!("solve({args})"), &Definitions::default()));
    let x = args.rsplit(',').next().expect("an unknown").trim();
    match &answer {
        Err(e) => Err(e.clone()),
        Ok(verdict) => Ok(common::equation_of(&answer, x)
            .unwrap_or_else(|| panic!("solve({args}) is one equation solved exactly, not {verdict}"))),
    }
}

/// `solve(args)`, printed. Also checks that each root makes the equation hold exactly.
fn solved(args: &str) -> String {
    let found = solve(args).unwrap_or_else(|e| panic!("solve({args}): {e}"));
    let equation = args.rsplit_once(',').expect("an unknown").0;
    let difference = match equation.split_once('=') {
        Some((lhs, rhs)) => p(&format!("({lhs}) - ({rhs})")),
        None => p(equation),
    };
    for root in found.roots.iter().chain(&found.non_real) {
        let at_root = substitute(&difference, &found.unknown, root).unwrap();
        assert_eq!(
            simplify(&expand(&at_root).unwrap()).expr,
            Expr::int(0),
            "solve({args}): {root} isn't a root"
        );
    }
    found.to_string()
}

fn refused(args: &str) -> String {
    let e: MathError = solve(args).expect_err(args);
    e.to_string()
}

#[test]
fn linear_and_quadratic() {
    assert_eq!(solved("2x + 3 = 7, x"), "x = 2");
    assert_eq!(solved("x^2 = 2, x"), "x = -sqrt(2) or x = sqrt(2)");
    assert_eq!(solved("x^2 = 8, x"), "x = -2*sqrt(2) or x = 2*sqrt(2)");
    assert_eq!(solved("x^2 = 1/2, x"), "x = -sqrt(2)/2 or x = sqrt(2)/2");
    assert_eq!(solved("x^2 - 3x + 1 = 0, x"), "x = (3 - sqrt(5))/2 or x = (3 + sqrt(5))/2");
    assert_eq!(solved("x^2 - 5x + 6 = 0, x"), "x = 2 or x = 3");
    // no '=' means = 0
    assert_eq!(solved("x^2 - 2, x"), "x = -sqrt(2) or x = sqrt(2)");
}

#[test]
fn factoring_first() {
    assert_eq!(solved("x^3 - 2x = 0, x"), "x = -sqrt(2) or x = 0 or x = sqrt(2)");
    assert_eq!(solved("(x - 1)^2 = 0, x"), "x = 1");
    assert_eq!(solved("(x^2 - 2)*(x - 3) = 0, x"), "x = -sqrt(2) or x = sqrt(2) or x = 3");
    // a factor of degree 4 and up without a rational root has no formula here
    assert_eq!(solved("(x - 1)*(x^4 - x - 1) = 0, x"), "x = 1; not solved exactly: x^4 - x - 1 = 0");
    assert_eq!(solved("x^5 - x - 1 = 0, x"), "not solved exactly: x^5 - x - 1 = 0");
}

#[test]
fn no_real_roots() {
    assert_eq!(solved("x = x + 1, x"), "no solutions");
}

/// C4b, decision 6: the unknown ranges over ℝ, and the non-real roots are noted after the
/// real ones, exact (each checked to make the equation exactly 0 by `solved`).
#[test]
fn complex_roots_are_noted() {
    assert_eq!(solved("x^2 + 1 = 0, x"), "no real solutions; in ℂ: x = -i or x = i");
    assert_eq!(solved("x^3 = 1, x"), "x = 1; in ℂ also: x = (-1 - sqrt(3)*i)/2 or x = (-1 + sqrt(3)*i)/2");
    assert_eq!(solved("(x^2 + 1)*(x - 2) = 0, x"), "x = 2; in ℂ also: x = -i or x = i");
    assert_eq!(solved("x^2 + 2x + 5 = 0, x"), "no real solutions; in ℂ: x = -1 - 2*i or x = -1 + 2*i");
    assert_eq!(solved("x^2 = -2, x"), "no real solutions; in ℂ: x = -sqrt(2)*i or x = sqrt(2)*i");
    assert_eq!(solved("4x^2 + 1 = 0, x"), "no real solutions; in ℂ: x = -i/2 or x = i/2");
    assert_eq!(solved("x^2 + 8 = 0, x"), "no real solutions; in ℂ: x = -2*sqrt(2)*i or x = 2*sqrt(2)*i");
    assert_eq!(solved("2x^2 - 2x + 1 = 0, x"), "no real solutions; in ℂ: x = (1 - i)/2 or x = (1 + i)/2");
    // two pairs, by real part, then imaginary part
    assert_eq!(
        solved("(x^2 + 4)*(x^2 - 2x + 2) = 0, x"),
        "no real solutions; in ℂ: x = -2*i or x = 2*i or x = 1 - i or x = 1 + i"
    );
    // an unsolved factor may have real roots: no "no real solutions"
    assert_eq!(
        solved("(x^2 + 1)*(x^5 - x - 1) = 0, x"),
        "in ℂ: x = -i or x = i; not solved exactly: x^5 - x - 1 = 0"
    );
}

#[test]
fn conditions_are_decided_at_complex_roots() {
    // x ≠ 0 holds at ±i: a + b·i with b ≠ 0 isn't 0
    assert_eq!(solved("(x^2 + 1)/x = 0, x"), "no real solutions; in ℂ: x = -i or x = i");
    assert_eq!(
        solved("(x^2 + x + 1)/(x - 1) = 0, x"),
        "no real solutions; in ℂ: x = (-1 - sqrt(3)*i)/2 or x = (-1 + sqrt(3)*i)/2"
    );
    // ln(x) needs x > 0, which no non-real number is
    assert_eq!(solved("ln(x) + x^2 + 1 = ln(x), x"), "no solutions");
}

#[test]
fn i_is_not_an_unknown() {
    assert!(refused("i^2 = 1, i").contains("variable name"), "{}", refused("i^2 = 1, i"));
    // a quadratic or a power with complex numbers has its roots listed in ℂ; a ninth
    // power's aren't
    assert_eq!(solved("x^9 = i, x"), "no real solutions");
}

#[test]
fn the_domain_holds() {
    // x^2/x isn't defined at 0, its only root
    assert_eq!(solved("x^2/x = 0, x"), "no solutions");
    assert_eq!(solved("x/x = 1, x"), "every x {x ≠ 0}");
    assert_eq!(solved("x = x, x"), "every x");
    assert_eq!(solved("1/x = 2, x"), "x = 0.5");
    assert_eq!(solved("(x^2 - 1)/(x - 1) = 0, x"), "x = -1");
}

#[test]
fn what_it_refuses() {
    assert!(refused("x^2 = 2").contains("solve(x^2 = 2, x)"), "{}", refused("x^2 = 2"));
    // parameters are coefficients (C4f); but x must occur (degree 3 and up is C4h, parameters.rs)
    assert!(refused("a = b, x").contains("x doesn't occur"), "{}", refused("a = b, x"));
    assert!(refused("floor(x) = 2, x").contains("exactly"), "{}", refused("floor(x) = 2, x"));
    assert!(refused("x = 1 = 2, x").contains("one '='"));
    assert!(refused("x^2 = 2, 3").contains("unknown"));
    // approximate numbers are for Step 7c's numeric roots (decision 1)
    assert!(refused("x^2 = approx(2), x").contains("exact"), "{}", refused("x^2 = approx(2), x"));
}

#[test]
fn definitions_are_inlined() {
    let defs = Definitions::new(&[parse_definition("f(t) = t^2 - 4").unwrap()]).unwrap();
    let found = solve_with("solve(f(x) = 0, x)", &defs).unwrap();
    assert_eq!(found.to_string(), "x = -2 or x = 2");
    let defs = Definitions::new(&[parse_definition("a = 2").unwrap()]).unwrap();
    assert!(solve_with("solve(a^2 = 4, a)", &defs).is_err());
}

#[test]
fn conditions_are_decided_at_irrational_roots() {
    // x - 2 ≠ 0 at (3 ± √5)/2, decided exactly (Canon knows the sign of a + b√m)
    assert_eq!(solved("(x^2 - 3x + 1)/(x - 2) = 0, x"), "x = (3 - sqrt(5))/2 or x = (3 + sqrt(5))/2");
    // ln(x) needs x > 0: only one of ±√2 is a root
    assert_eq!(solved("ln(x) + x^2 - 2 = ln(x), x"), "x = sqrt(2)");
}

/// `solve(args)` by undoing (C4d), printed. Also checks that each root, each family at
/// n = -2..=2, makes the equation hold numerically (Canon doesn't cancel e^ln(5) or
/// sin(asin(1/3)), so exactly isn't always possible).
fn undone(args: &str) -> String {
    let found = solve(args).unwrap_or_else(|e| panic!("solve({args}): {e}"));
    let equation = args.rsplit_once(',').expect("an unknown").0;
    let (lhs, rhs) = equation.split_once('=').unwrap_or((equation, "0"));
    let difference = p(&format!("({lhs}) - ({rhs})"));
    if let Err(e) = roots_hold(&found, &difference) {
        panic!("solve({args}) = {found}: {e}");
    }
    found.to_string()
}

#[test]
fn one_step_at_a_time() {
    assert_eq!(undone("e^(2x+1) = 5, x"), "x = (ln(5) - 1)/2");
    assert_eq!(undone("5 = e^x, x"), "x = ln(5)");
    assert_eq!(undone("exp(x) = 3, x"), "x = ln(3)");
    assert_eq!(undone("-e^x = -2, x"), "x = ln(2)");
    assert_eq!(undone("ln(x) = 2, x"), "x = e^2");
    assert_eq!(undone("ln(x) = ln(5), x"), "x = 5");
    assert_eq!(undone("ln(2x - 1) = 0, x"), "x = 1");
    assert_eq!(undone("ln(x)^2 = 1, x"), "x = 1/e or x = e");
    assert_eq!(undone("sqrt(x) = 3, x"), "x = 9");
    assert_eq!(undone("sqrt(x + 1) = 2, x"), "x = 3");
    assert_eq!(undone("1 - sqrt(x) = -2, x"), "x = 9");
    assert_eq!(undone("x^(1/3) = 2, x"), "x = 8");
    assert_eq!(undone("x^(-1/2) = 2, x"), "x = 0.25");
    assert_eq!(undone("cbrt(x) = -2, x"), "x = -8");
    assert_eq!(undone("abs(x) = 2, x"), "x = -2 or x = 2");
    assert_eq!(undone("abs(x - 1) = 3, x"), "x = -2 or x = 4");
}

#[test]
fn exponentials_in_any_base() {
    // a whole power of the base is found exactly, not as ln(8)/ln(2)
    assert_eq!(undone("2^x = 8, x"), "x = 3");
    assert_eq!(undone("2^x = 1/8, x"), "x = -3");
    assert_eq!(undone("10^x = 1000, x"), "x = 3");
    assert_eq!(undone("2^x = 5, x"), "x = ln(5)/ln(2)");
    // a log of a number below 1 is minus the log of its reciprocal, one sign for a quotient
    assert_eq!(undone("e^x = 1/3, x"), "x = -ln(3)");
    assert_eq!(undone("e^(-x) = 0.2, x"), "x = ln(5)");
    assert_eq!(undone("e^(2x) = 1/4, x"), "x = -ln(4)/2");
    assert_eq!(undone("2^x = 1/3, x"), "x = -ln(3)/ln(2)");
    assert_eq!(undone("(1/2)^x = 3, x"), "x = -ln(3)/ln(2)");
    assert_eq!(undone("(1/2)^x = 1/3, x"), "x = ln(3)/ln(2)");
    assert_eq!(solve("(1/2)^x = a, x").unwrap().to_string(), "x = -ln(a)/ln(2) {a > 0}");
    // and back
    assert_eq!(undone("ln(x) = ln(1/3), x"), "x = 1/3");
    assert_eq!(undone("ln(x) = -ln(3), x"), "x = 1/3");
    assert_eq!(undone("ln(x) + ln(2) = 0, x"), "x = 0.5");
    assert_eq!(undone("2^(x + 1) = 1, x"), "x = -1");
}

#[test]
fn a_factor_that_is_never_zero_drops_out() {
    assert_eq!(solved("x/e^x = 0, x"), "x = 0");
    assert_eq!(solved("x*e^(-x) = 0, x"), "x = 0");
    assert_eq!(solved("(1 - x)*e^(-x) = 0, x"), "x = 1");
    assert_eq!(solved("x*e^x + e^x = 0, x"), "x = -1");
    assert_eq!(solved("2^x*(x^2 - 2) = 0, x"), "x = -sqrt(2) or x = sqrt(2)");
    assert_eq!(solved("5*x^2/3^(x/2) = 0, x"), "x = 0");
    assert_eq!(solved("x*pi^x/(2*pi)^(x^2) = 0, x"), "x = 0");
    assert_eq!(solved("(x^2 + 1)/2^x = 0, x"), "no real solutions; in ℂ: x = -i or x = i");
    assert_eq!(solved("e^(-x)/(2*e^x + 1) = 0, x"), "no solutions");
    // where it's defined still counts, and a base that may be 0 stays
    assert_eq!(solved("x*e^(1/x) = 0, x"), "no solutions");
    assert_eq!(refused("x*a^x = 0, x"), "solve can't solve x*a^x = 0 exactly yet");
}

#[test]
fn no_real_value() {
    // sqrt and |u| are never negative, in ℂ too
    assert_eq!(undone("sqrt(x) = -1, x"), "no solutions");
    assert_eq!(undone("abs(x) = -1, x"), "no solutions");
    // e^u = −1 and sin(u) = 2 have roots in ℂ, not looked for
    assert_eq!(undone("e^x = -1, x"), "no real solutions");
    assert_eq!(undone("sin(x) = 2, x"), "no real solutions");
    assert_eq!(undone("csc(x) = 1/2, x"), "no real solutions");
    assert_eq!(undone("cosh(x) = 1/2, x"), "no real solutions");
    assert_eq!(undone("sin(x)^2 = -1, x"), "no real solutions");
    // a constant that's defined nowhere
    assert_eq!(undone("sqrt(x) = ln(-1), x"), "no solutions");
}

/// sin, cos and tan give families in n ∈ ℤ (decision 4), printed with one `{n in Z}`.
#[test]
fn periodic_families() {
    assert_eq!(undone("sin(x) = 1/2, x"), "x = pi/6 + 2*pi*n or x = 5*pi/6 + 2*pi*n {n in Z}");
    assert_eq!(undone("sin(x) = -1/2, x"), "x = -pi/6 + 2*pi*n or x = 7*pi/6 + 2*pi*n {n in Z}");
    assert_eq!(undone("sin(x) = 1/3, x"), "x = asin(1/3) + 2*pi*n or x = pi - asin(1/3) + 2*pi*n {n in Z}");
    // at ±1 and 0 the two families are one
    assert_eq!(undone("sin(x) = 1, x"), "x = pi/2 + 2*pi*n {n in Z}");
    assert_eq!(undone("sin(x) = 0, x"), "x = pi*n {n in Z}");
    assert_eq!(undone("cos(x) = 0, x"), "x = pi/2 + pi*n {n in Z}");
    assert_eq!(undone("cos(x) = -1, x"), "x = pi + 2*pi*n {n in Z}");
    assert_eq!(undone("cos(x) = 1/2, x"), "x = -pi/3 + 2*pi*n or x = pi/3 + 2*pi*n {n in Z}");
    assert_eq!(undone("tan(x) = 1, x"), "x = pi/4 + pi*n {n in Z}");
    assert_eq!(undone("tan(x) = -sqrt(3), x"), "x = -pi/3 + pi*n {n in Z}");
    assert_eq!(undone("cot(x) = 0, x"), "x = pi/2 + pi*n {n in Z}");
    assert_eq!(undone("sec(x) = 2, x"), "x = -pi/3 + 2*pi*n or x = pi/3 + 2*pi*n {n in Z}");
    assert_eq!(undone("1/sin(x) = 2, x"), "x = pi/6 + 2*pi*n or x = 5*pi/6 + 2*pi*n {n in Z}");
    // steps after the periodic one: the period shrinks, and −n is n
    assert_eq!(undone("sin(2x) = 1/2, x"), "x = pi/12 + pi*n or x = 5*pi/12 + pi*n {n in Z}");
    assert_eq!(undone("sin(-x) = 1/2, x"), "x = -5*pi/6 + 2*pi*n or x = -pi/6 + 2*pi*n {n in Z}");
    assert_eq!(undone("2sin(x) + 1 = 0, x"), "x = -pi/6 + 2*pi*n or x = 7*pi/6 + 2*pi*n {n in Z}");
    assert_eq!(undone("sin(x)^2 = 1, x"), "x = -pi/2 + 2*pi*n or x = pi/2 + 2*pi*n {n in Z}");
    // n is the unknown: the whole number is k
    assert_eq!(undone("sin(n) = 1/2, n"), "n = pi/6 + 2*pi*k or n = 5*pi/6 + 2*pi*k {k in Z}");
}

/// What can't be decided stays on the root in braces, as the polynomial path does.
#[test]
fn open_conditions_stay() {
    // after the periodic step a condition has n in it
    assert_eq!(
        undone("sin(e^x) = 1/2, x"),
        "x = ln(2*pi*n + pi/6) {2*pi*n + pi/6 > 0} or x = ln(2*pi*n + 5*pi/6) {2*pi*n + 5*pi/6 > 0} {n in Z}"
    );
    // π − 4 < 0, decided by an interval (Canon doesn't know the sign of a + b·π): the root
    // fails its guard, so there are none
    assert_eq!(solved_text("sqrt(x) = pi - 4, x"), "no solutions");
    assert_eq!(solved_text("sqrt(x) = pi - 3, x"), "x = (pi - 3)^2");
    // -π/2 ≤ 0.5 ≤ π/2 is decided by the intervals, so no guard is left
    assert_eq!(solved_text("asin(x) = 1/2, x"), "x = sin(0.5)");
}

#[test]
fn inverse_functions() {
    assert_eq!(undone("asin(x) = pi/6, x"), "x = 0.5");
    assert_eq!(undone("acos(x) = pi/3, x"), "x = 0.5");
    assert_eq!(undone("atan(x) = pi/4, x"), "x = 1");
    assert_eq!(undone("acot(x) = pi/4, x"), "x = 1");
    assert_eq!(undone("asinh(x) = 1, x"), "x = sinh(1)");
    assert_eq!(undone("cosh(x) = 2, x"), "x = -acosh(2) or x = acosh(2)");
    // out of the range, decided: asin's values are at most π/2
    assert_eq!(undone("asin(x) = 2*pi, x"), "no solutions");
    assert_eq!(undone("acos(x) = -pi/2, x"), "no solutions");
}

/// Each inverse's range (Stewart §1.5 and §3.6): asec in [0, π] without π/2, acsc in
/// [-π/2, π/2] without 0, acot in (0, π), acosh at least 0, tanh between -1 and 1.
#[test]
fn inverse_functions_by_their_ranges() {
    assert_eq!(undone("asec(x) = pi/3, x"), "x = 2"); // sec(π/3) = 2
    assert_eq!(undone("acsc(x) = pi/6, x"), "x = 2"); // csc(π/6) = 2
    assert_eq!(undone("acot(x) = pi/2, x"), "x = 0");
    assert_eq!(undone("asec(x) = 2*pi, x"), "no solutions");
    assert_eq!(undone("asec(x) = pi/2, x"), "no solutions"); // sec(π/2) is undefined
    assert_eq!(undone("acsc(x) = 0, x"), "no solutions");
    assert_eq!(undone("acosh(x) = -1, x"), "no solutions");
    assert_eq!(undone("acosh(x) = 1, x"), "x = cosh(1)");
    assert_eq!(undone("sinh(x) = 1, x"), "x = asinh(1)");
    assert_eq!(undone("tanh(x) = 1/2, x"), "x = atanh(0.5)");
    assert_eq!(undone("tanh(x) = 2, x"), "no real solutions");
    assert_eq!(undone("atanh(x) = 1, x"), "x = tanh(1)");
    assert_eq!(undone("cosh(x) = 1, x"), "x = 0");
    // with a parameter the range stays as a condition
    assert_eq!(solved_text("asinh(x) = a, x"), "x = sinh(a)");
    assert_eq!(solved_text("atanh(x) = a, x"), "x = tanh(a)");
    assert_eq!(solved_text("acosh(x) = a, x"), "x = cosh(a) {a ≥ 0}");
    assert_eq!(solved_text("tanh(x) = a, x"), "x = atanh(a) {-1 < a < 1}");
    assert_eq!(solved_text("acot(x) = a, x"), "x = cot(a) {0 < a < pi}");
    assert_eq!(
        solved_text("asec(x) = a, x"),
        "x = sec(a) {0 ≤ a ≤ pi}{-pi/2 + a ≠ 0}; for a = pi/2: no solutions"
    );
    assert_eq!(
        solved_text("acsc(x) = a, x"),
        "x = csc(a) {-pi/2 ≤ a ≤ pi/2}{a ≠ 0}; for a = 0: no solutions"
    );
    assert_eq!(solved_text("cosh(x) = a, x"), "x = -acosh(a) {a ≥ 1} or x = acosh(a) {a ≥ 1}");
}

#[test]
fn a_constant_that_is_defined_nowhere_leaves_no_solutions() {
    assert_eq!(solved_text("x + ln(-1) = 0, x"), "no solutions");
    assert_eq!(solved_text("x*sqrt(-1) = 0, x"), "no solutions");
    assert_eq!(solved_text("x^2 - 4 + ln(0) = 0, x"), "no solutions");
    // with a parameter the same constant is a condition on it
    assert_eq!(solved_text("x + ln(a) = 0, x"), "x = -ln(a) {a > 0}");
}

#[test]
fn quadratics_with_parameters_follow_the_formula() {
    // x = (-b ± √(b² - 4ac))/(2a), a ≠ 0 and the discriminant ≥ 0
    assert_eq!(
        solved_text("a*x^2 + b*x + c = 0, x"),
        "x = (-b - sqrt(b^2 - 4*a*c))/(2*a) {a ≠ 0}{b^2 - 4*a*c ≥ 0} or x = (-b + sqrt(b^2 - 4*a*c))/(2*a) {a ≠ 0}{b^2 - 4*a*c ≥ 0}; for a = 0: (x = -c/b {b ≠ 0}; for b = 0: (no solutions; for c = 0: every x))"
    );
    // (x + 1)² = a: x = -1 ± √a, written as (-2 ± √(4a))/2
    assert_eq!(
        solved_text("x^2 + 2x + 1 = a, x"),
        "x = -(sqrt(4*a) + 2)/2 {4*a ≥ 0} or x = (sqrt(4*a) - 2)/2 {4*a ≥ 0}"
    );
    assert_eq!(solved_text("x^2 + a = 0, x"), "x = -sqrt(-a) {-a ≥ 0} or x = sqrt(-a) {-a ≥ 0}");
}

#[test]
fn tan_and_cot_families() {
    // cot(x) = c is tan(x) = 1/c, c ≠ 0
    assert_eq!(undone("cot(x) = 2, x"), "x = atan(0.5) + pi*n {n in Z}");
    assert_eq!(undone("tan(x) = 2, x"), "x = atan(2) + pi*n {n in Z}");
    assert_eq!(solved_text("cot(x) = a, x"), "x = atan(1/a) + pi*n {a ≠ 0} {n in Z}");
    assert_eq!(solved_text("tan(x) = a, x"), "x = atan(a) + pi*n {n in Z}");
    assert_eq!(undone("csc(x) = 2, x"), "x = pi/6 + 2*pi*n or x = 5*pi/6 + 2*pi*n {n in Z}");
    assert_eq!(undone("sec(x) = 1/2, x"), "no real solutions"); // |sec| ≥ 1
}

#[test]
fn negative_powers_are_undone_through_the_reciprocal() {
    assert_eq!(undone("x^-2 = 4, x"), "x = -0.5 or x = 0.5");
    assert_eq!(undone("x^-1 = 0, x"), "no solutions");
    assert_eq!(
        solved_text("x^-2 = a, x"),
        "x = -sqrt(1/a) {a ≠ 0}{1/a ≥ 0} or x = sqrt(1/a) {a ≠ 0}{1/a ≥ 0}; for a = 0: no solutions"
    );
    assert_eq!(
        solved_text("x^3 = a, x"),
        "x = -(-a)^(1/3) {a < 0} or x = a^(1/3) {a ≥ 0}; in ℂ also: x = (-a)^(1/3)*(1 + sqrt(3)*i)/2 {a < 0} or x = -(-a)^(1/3)*(-1 + sqrt(3)*i)/2 {a < 0} or x = a^(1/3)*(-1 - sqrt(3)*i)/2 {a ≥ 0} or x = a^(1/3)*(-1 + sqrt(3)*i)/2 {a ≥ 0}"
    );
    assert_eq!(solved_text("sqrt(x) = a, x"), "x = a^2 {a ≥ 0}");
}

#[test]
fn bases_that_cant_be_undone() {
    // a^x = b needs a > 0 and a ≠ 1
    for args in ["0^x = 3, x", "x^x = 4, x"] {
        assert!(refused(args).contains("exactly yet"), "{args}: {}", refused(args));
    }
    // 1^x is 1
    assert_eq!(solved_text("1^x = 3, x"), "no solutions");
    assert_eq!(undone("(1/2)^x = 8, x"), "x = -3");
    // a base below 0 has a real power at whole exponents only: (-2)^x is that power or none
    assert_eq!(undone("(-2)^x = -8, x"), "x = 3");
    assert_eq!(undone("(-2)^(x^2) = 16, x"), "x = -2 or x = 2");
    for args in ["(-2)^x = 3, x", "(-2)^x = 8, x"] {
        assert_eq!(undone(args), "no real solutions");
    }
    // a parameter divided by keeps its zero case
    assert_eq!(solve("a*2^x = 0, x").unwrap().to_string(), "no real solutions {a ≠ 0}; for a = 0: every x");
    assert_eq!(undone("3^x = 1/9, x"), "x = -2");
}

#[test]
fn powers_without_a_formula() {
    // the polynomial path finds no root of x³ − 2; undoing gives its real one
    // (a cube has three roots in ℂ: the answer says the other two exist, not listed)
    assert_eq!(
        undone("x^3 = 2, x"),
        "x = 2^(1/3); in ℂ also: x = 2^(1/3)*(-1 - sqrt(3)*i)/2 or x = 2^(1/3)*(-1 + sqrt(3)*i)/2"
    );
    // an exact fractional exponent prints as a fraction, 2^(1/4), not 2^0.25
    assert_eq!(undone("x^4 = 2, x"), "x = -2^(1/4) or x = 2^(1/4); more roots in ℂ, not listed");
    assert_eq!(
        undone("(2x + 1)^3 = 5, x"),
        "x = (5^(1/3) - 1)/2; in ℂ also: x = -(5^(1/3)*(1 + sqrt(3)*i) + 2)/4 or x = (5^(1/3)*(-1 + sqrt(3)*i) - 2)/4"
    );
}

/// Undoing a power u^k = t (|k| ≥ 3) finds its real roots; the other roots are in ℂ. The
/// answer said nothing of them (`solve(x^3 = 2)` was `x = 2^(1/3)`, as if it were the only
/// root, against decision 4): the cause was that the undoing path knew only what it found.
/// Any power it undoes now says so, whatever the equation around it, and where it lists
/// every root, or none is real, it doesn't repeat itself. A cube lists its pair (below).
#[test]
fn undoing_a_power_says_the_other_roots_exist() {
    let note = "more roots in ℂ, not listed";
    for args in ["x^5 = 7, x", "x^4 = 3, x", "x^-5 = 2, x", "(x + 1)^5 = 2, x", "2*x^5 - 1 = 0, x"] {
        assert!(solved_text(args).contains(note), "{args}: {}", solved_text(args));
    }
    // a cube with a step after it that isn't plain algebra (the pair would need a function of
    // a non-real number), or before it that has a family or a guard: some roots are listed
    // (or none), so the answer says it left the rest out
    for args in ["(x^3 + 1)^3 = 2, x", "sin(x)^3 = 1/2, x", "sin(x^3) = 1/2, x"] {
        assert!(solved_text(args).contains(note), "{args}: {}", solved_text(args));
    }
    // the squares, whose two roots are both listed (or both non-real), the cubes, which list
    // the pair, and the rest that list every root in ℂ by factoring, say nothing more
    for args in [
        "x^2 = 2, x",
        "x^3 = 8, x",
        "x^3 = 1, x",
        "x^4 = 16, x",
        "x^2 = -1, x",
        "x^4 = -16, x",
        "x^3 = 2, x",
        "x^-3 = 2, x",
        "(x + 1)^3 = 2, x",
        "2*x^3 - 1 = 0, x",
    ] {
        assert!(!solved_text(args).contains(note), "{args}: {}", solved_text(args));
    }
    // a power of 0 has only 0
    assert!(!solved_text("x^3 = 0, x").contains(note));
}

/// The cube roots of an undone cube are listed, r·(−1 ± √3·i)/2 for the real root r
/// ("listed for k = 3, as built").
#[test]
fn a_cube_lists_its_two_roots_in_complex_numbers() {
    // each is the real root times a cube root of 1 (the real root's cube is the radical the
    // rest of the algebra can't reduce, so it's the pair's factors that are checked)
    for sign in ["-", "+"] {
        let omega = p(&format!("((-1 {sign} sqrt(3)*i)/2)^3"));
        assert_eq!(simplify(&expand(&omega).unwrap()).expr, Expr::int(1), "{sign}");
    }
    assert_eq!(
        solved_text("x^3 = 2, x"),
        "x = 2^(1/3); in ℂ also: x = 2^(1/3)*(-1 - sqrt(3)*i)/2 or x = 2^(1/3)*(-1 + sqrt(3)*i)/2"
    );
    // a negative number: its real root is negative, and the pair is ordered by imaginary part
    assert_eq!(
        solved_text("x^3 = -2, x"),
        "x = -2^(1/3); in ℂ also: x = -2^(1/3)*(-1 + sqrt(3)*i)/2 or x = 2^(1/3)*(1 + sqrt(3)*i)/2"
    );
    // plain steps on either side of the power carry the pair along
    assert_eq!(
        solved_text("5 - x^3 = 2, x"),
        "x = 3^(1/3); in ℂ also: x = 3^(1/3)*(-1 - sqrt(3)*i)/2 or x = 3^(1/3)*(-1 + sqrt(3)*i)/2"
    );
    assert_eq!(
        solved_text("(2x + 1)^3 = 5, x"),
        "x = (5^(1/3) - 1)/2; in ℂ also: x = -(5^(1/3)*(1 + sqrt(3)*i) + 2)/4 or x = (5^(1/3)*(-1 + sqrt(3)*i) - 2)/4"
    );
    // a parameter: each root keeps the conditions of its real root
    assert_eq!(
        solved_text("x^3 = a, x"),
        "x = -(-a)^(1/3) {a < 0} or x = a^(1/3) {a ≥ 0}; in ℂ also: x = (-a)^(1/3)*(1 + sqrt(3)*i)/2 {a < 0} or x = -(-a)^(1/3)*(-1 + sqrt(3)*i)/2 {a < 0} or x = a^(1/3)*(-1 - sqrt(3)*i)/2 {a ≥ 0} or x = a^(1/3)*(-1 + sqrt(3)*i)/2 {a ≥ 0}"
    );
    // 0 is its own cube root
    assert_eq!(solved_text("x^3 = 0, x"), "x = 0");
}

/// Todos' "possible bug" (2026-12-05): with a parameter the polynomial path is not taken, so
/// the roots came from undoing, `t^(1/k)`, which nothing reduced: `1^0.25`, `16^0.25`.
#[test]
fn an_exact_root_of_a_perfect_power_is_reduced() {
    assert_eq!(
        solved_text("a*x^4 - a = 0, x"),
        "x = -1 {a ≠ 0} or x = 1 {a ≠ 0}; more roots in ℂ, not listed; for a = 0: every x"
    );
    assert_eq!(
        solved_text("a*x^4 - 16*a = 0, x"),
        "x = -2 {a ≠ 0} or x = 2 {a ≠ 0}; more roots in ℂ, not listed; for a = 0: every x"
    );
    assert_eq!(
        solved_text("a*x^3 - 8*a = 0, x"),
        "x = 2 {a ≠ 0}; in ℂ also: x = -1 - sqrt(3)*i {a ≠ 0} or x = -1 + sqrt(3)*i {a ≠ 0}; for a = 0: every x"
    );
    assert_eq!(
        solved_text("a*x^6 = 64*a, x"),
        "x = -2 {a ≠ 0} or x = 2 {a ≠ 0}; more roots in ℂ, not listed; for a = 0: every x"
    );
    // a root that isn't exact stays, as a fraction power, and with a symbol too
    assert_eq!(
        solved_text("a*x^4 = 2*a, x"),
        "x = -2^(1/4) {a ≠ 0} or x = 2^(1/4) {a ≠ 0}; more roots in ℂ, not listed; for a = 0: every x"
    );
}

#[test]
fn guards_on_the_way() {
    assert_eq!(undone("(x {x > 3})^(1/2) = 1, x"), "no solutions");
    assert_eq!(undone("(x {x > 3})^(1/2) = 2, x"), "x = 4");
    // x occurs three times as written, once simplified
    assert_eq!(undone("sin(x) + x - x = 1/2, x"), "x = pi/6 + 2*pi*n or x = 5*pi/6 + 2*pi*n {n in Z}");
}

#[test]
fn what_undoing_refuses() {
    for args in ["floor(x) = 2, x", "sin(x) + cos(x^2) = 1, x", "sin(sin(x)) = 0, x", "e^x = x, x"] {
        assert!(refused(args).contains("exactly yet"), "{args}: {}", refused(args));
    }
}

/// `solve(args)` printed, with no check (its roots carry a condition that fails numerically
/// or can't be evaluated).
fn solved_text(args: &str) -> String {
    solve(args).unwrap_or_else(|e| panic!("solve({args}): {e}")).to_string()
}

/// `solve(args)`, printed, for roots the cubic formula writes (C4m): each real root, and the
/// printed text read back, makes the equation hold numerically.
fn cubic(args: &str) -> String {
    let found = solve(args).unwrap_or_else(|e| panic!("solve({args}): {e}"));
    let equation = args.rsplit_once(',').expect("an unknown").0;
    let (lhs, rhs) = equation.split_once('=').unwrap_or((equation, "0"));
    roots_hold(&found, &p(&format!("({lhs}) - ({rhs})"))).unwrap_or_else(|e| panic!("solve({args}): {e}"));
    for root in found.roots.iter().chain(&found.non_real) {
        assert_eq!(p(&root.to_string()).to_string(), root.to_string(), "solve({args})");
    }
    found.to_string()
}

#[test]
fn three_real_roots_of_a_cubic_are_cosines() {
    assert_eq!(
        cubic("x^3 - 3*x + 1 = 0, x"),
        "x = 2*cos(8*pi/9) ≈ -1.87939 or x = 2*cos(4*pi/9) ≈ 0.347296 or x = 2*cos(2*pi/9) ≈ 1.53209"
    );
    assert_eq!(
        cubic("x^3 + 3*x^2 - 1 = 0, x"),
        "x = -1 + 2*cos(8*pi/9) ≈ -2.87939 or x = -1 + 2*cos(4*pi/9) ≈ -0.652704 or \
         x = -1 + 2*cos(2*pi/9) ≈ 0.532089"
    );
    assert_eq!(
        cubic("x^3 - 7*x^2 + 14*x - 7 = 0, x"),
        "x = 7/3 + 2*sqrt(7)/3*cos(acos(-(sqrt(7)/14))/3 - 4*pi/3) ≈ 0.75302 or \
         x = 7/3 + 2*sqrt(7)/3*cos(acos(-(sqrt(7)/14))/3 - 2*pi/3) ≈ 2.44504 or \
         x = 7/3 + 2*sqrt(7)/3*cos(acos(-(sqrt(7)/14))/3) ≈ 3.80194"
    );
    // among the other factors' roots, smallest first; guards on a cubic's root are decided
    assert_eq!(
        cubic("(x^3 - 3*x + 1)*(x - 1)*(x^2 - 2) = 0, x"),
        "x = 2*cos(8*pi/9) ≈ -1.87939 or x = -sqrt(2) ≈ -1.41421 or x = 2*cos(4*pi/9) ≈ 0.347296 or \
         x = 1 or x = sqrt(2) ≈ 1.41421 or x = 2*cos(2*pi/9) ≈ 1.53209"
    );
    assert_eq!(cubic("(x^3 - 3*x + 1)/(x - 2) = 0, x"), cubic("x^3 - 3*x + 1 = 0, x"));
    assert_eq!(
        cubic("(x^3 - 3*x + 1) {x > 0} = 0, x"),
        "x = 2*cos(4*pi/9) ≈ 0.347296 or x = 2*cos(2*pi/9) ≈ 1.53209"
    );
    assert_eq!(
        solve("x^3*a - 3*x*a + a = 0, x").unwrap().to_string(),
        "x = 2*cos(8*pi/9) ≈ -1.87939 {a ≠ 0} or x = 2*cos(4*pi/9) ≈ 0.347296 {a ≠ 0} or \
         x = 2*cos(2*pi/9) ≈ 1.53209 {a ≠ 0}; for a = 0: every x"
    );
}

#[test]
fn one_real_root_of_a_cubic_is_cardanos() {
    let u = "((9 + sqrt(93))/18)^(1/3)";
    let found = solve("x^3 + x + 1 = 0, x").unwrap();
    assert_eq!(found.roots.len(), 1);
    assert_eq!(found.roots[0].to_string(), format!("-{u} + 1/(3*{u})"));
    assert_eq!(found.non_real.len(), 2);
    cubic("x^3 + x + 1 = 0, x");
    let u = "((3 + sqrt(13))/2)^(1/3)";
    assert_eq!(
        solve("x^3 - 3*x^2 + 6*x - 7 = 0, x").unwrap().roots[0].to_string(),
        format!("1 + {u} - 1/{u}")
    );
    // a root much smaller than the terms it is made of still comes out to full accuracy
    for (args, expected) in
        [("x^3 + x - 1/1000000000 = 0, x", 1e-9), ("x^3 + x^2 + x - 1/1000000000000 = 0, x", 1e-12)]
    {
        let found = solve(args).unwrap();
        let value = mathcore::compile(&found.roots[0], &[]).unwrap().eval(&[]);
        assert!(((value - expected) / expected).abs() < 1e-8, "{args}: {value}");
    }
    let found = solve("x^3 - x + 1/1000000000 = 0, x").unwrap();
    let small = mathcore::compile(&found.roots[1], &[]).unwrap().eval(&[]);
    assert!(((small - 1e-9) / 1e-9).abs() < 1e-12, "{small}");
    // a pure cube stays as undoing writes it
    assert_eq!(
        cubic("(x^3 - 2)*(x - 1) = 0, x"),
        "x = 1 or x = 2^(1/3); in ℂ also: x = 2^(1/3)*(-1 - sqrt(3)*i)/2 or x = 2^(1/3)*(-1 + sqrt(3)*i)/2"
    );
}

/// Which roots have a decimal beside them (decimals.rs), and that a root that isn't real has
/// both its parts.
#[test]
fn long_roots_have_decimals_beside_them() {
    let decimals = |args: &str| -> Vec<String> {
        solve(args).unwrap().decimals.into_iter().map(|(_, decimal)| decimal).collect()
    };
    // short ones have none: a quadratic's, a root, a logarithm
    for args in [
        "x^2 - x - 1 = 0, x",
        "123*x^2 - 4567*x + 891 = 0, x",
        "x^2 + x + 5 = 0, x",
        "x^3 = 2, x",
        "2^x = 5, x",
        "2*x = 1, x",
    ] {
        assert_eq!(decimals(args), [""; 0], "{args}");
    }
    assert_eq!(decimals("x^3 + x + 1 = 0, x"), ["-0.682328", "0.341164 - 1.16154i", "0.341164 + 1.16154i"]);
    // beside a long one the others have theirs too, but not a fraction or ±i
    assert_eq!(decimals("(x^2 + 1)*(x^3 - 3*x + 1)*(x^2 - 2)*(2*x - 1) = 0, x").len(), 5);
    assert_eq!(decimals("(x^2 + 1)*(x^3 + x + 1) = 0, x").len(), 3);
    // tiny beside the terms it is made of: the digits are still right
    assert_eq!(decimals("x^3 + x - 1/1000000000 = 0, x")[0], "1e-9");
    // a condition doesn't take them away, nor make a short root long; a parameter in the
    // root does
    assert_eq!(decimals("(x^3 - 3*x + 1)*a = 0, x"), ["-1.87939", "0.347296", "1.53209"]);
    assert_eq!(decimals("(x^2 - 2)*a = 0, x"), [""; 0]);
    assert_eq!(decimals("x^3 = a, x"), [""; 0]);
}

/// A cubic's root put back into the equation isn't seen to make it 0, so it is no special
/// case of a parameter: the guard stays alone.
#[test]
fn a_cubic_in_a_parameter_is_no_special_case() {
    assert_eq!(cubic_in_a("(a^3 - 3*a + 1)*x = 1, x"), "x = 1/(a^3 - 3*a + 1) {a^3 - 3*a + 1 ≠ 0}");
}

fn cubic_in_a(args: &str) -> String {
    solve(args).unwrap_or_else(|e| panic!("solve({args}): {e}")).to_string()
}

/// `eigen` takes the cubic formula's roots: it finds the vectors modulo the cubic, so none
/// comes out as a zero vector, which putting a root into A − λI gave for this block matrix.
#[test]
fn eigen_takes_a_cubics_roots_with_their_vectors() {
    let block = "eigen([[2,1,0,0],[1,2,1,0],[0,1,3,0],[0,0,0,5]])";
    let answer = mathcore::eigen_call(block, &Definitions::default()).unwrap().unwrap();
    let found = answer.into_found().unwrap();
    assert_eq!(found.pairs.len(), 4, "{found}");
    for line in found.lines().unwrap() {
        assert!(line.directions.iter().all(|v| v.iter().any(|x| x.abs() > 0.1)), "{found}");
    }
}

/// C4n: a polynomial in one function of x is solved for that function first. Each root,
/// and each family at n = -2..=2, makes the equation hold numerically.
fn in_one_function(args: &str) -> String {
    let found = solve(args).unwrap_or_else(|e| panic!("solve({args}): {e}"));
    let equation = args.rsplit_once(',').expect("an unknown").0;
    let (lhs, rhs) = equation.split_once('=').unwrap_or((equation, "0"));
    if found.everything.is_none() && found.intervals.is_empty() {
        roots_hold(&found, &p(&format!("({lhs}) - ({rhs})")))
            .unwrap_or_else(|e| panic!("solve({args}): {e}"));
    }
    found.to_string()
}

#[test]
fn a_polynomial_in_a_power() {
    assert_eq!(in_one_function("e^(2*x) - 3*e^x + 2 = 0, x"), "x = 0 or x = ln(2)");
    assert_eq!(in_one_function("e^x - e^(-x) = 2, x"), "x = ln(sqrt(2) + 1)");
    assert_eq!(in_one_function("2^(2x) - 6*2^x + 8 = 0, x"), "x = 1 or x = 2");
    assert_eq!(in_one_function("e^(2x+1) = e^x, x"), "x = -1");
    assert_eq!(in_one_function("e^(1-x) + e^x = 3, x"), "no real solutions");
    assert_eq!(in_one_function("e^x + e^(-x) = 1, x"), "no real solutions");
    assert_eq!(in_one_function("(e^(2x) - 1)/(e^x - 1) = 0, x"), "no real solutions");
    // lost while 1/e^x stood as e^(-x) (2026-12-25)
    assert_eq!(in_one_function("e^(-x)/(e^(-x) + 5) = 2, x"), "no real solutions");
    assert_eq!(in_one_function("2/(5 + 1/e^x)/e^x = 1, x"), "x = -ln(5)");
    // the shared power is behind different constants
    assert_eq!(in_one_function("(e - x)/e^x = 0, x"), "x = e");
    assert_eq!(in_one_function("(x + 2^(1/3))/2^(x+1) = 0, x"), "x = -2^(1/3)");
    assert_eq!(
        solve("(a - 2^(4/3)*2^(x+1))/2^(x+1) = 0, x").unwrap().to_string(),
        "x = ln(a*2^(2/3)/8)/ln(2) {a*2^(2/3)/8 > 0}"
    );
    assert_eq!(solve("e^(2x) = a*e^x, x").unwrap().to_string(), "x = ln(a) {a > 0}");
    // a t with no formula is left, written in x
    assert_eq!(in_one_function("e^(5x) - e^x - 1 = 0, x"), "not solved exactly: (e^x)^5 - e^x - 1 = 0");
}

#[test]
fn a_polynomial_in_a_sine_or_cosine() {
    assert_eq!(
        in_one_function("2*sin(x)^2 - 3*sin(x) + 1 = 0, x"),
        "x = pi/6 + 2*pi*n or x = 5*pi/6 + 2*pi*n or x = pi/2 + 2*pi*n {n in Z}"
    );
    assert_eq!(in_one_function("cos(x)^2 = sin(x) + 1, x"), "x = -pi/2 + 2*pi*n or x = pi*n {n in Z}");
    assert_eq!(in_one_function("sin(x) = cos(x), x"), "x = pi/4 + pi*n {n in Z}");
    assert_eq!(in_one_function("sin(x) + 2*cos(x) = 0, x"), "x = atan(-2) + pi*n {n in Z}");
    assert_eq!(in_one_function("sin(x)^2 + cos(x)^2 = 1, x"), "every x");
    assert_eq!(in_one_function("e^x*sin(x) = 0, x"), "x = pi*n {n in Z}");
    assert_eq!(
        in_one_function("sin(x)^3 - 3*sin(x) + 1 = 0, x"),
        "x = asin(2*cos(4*pi/9)) + 2*pi*n or x = pi - asin(2*cos(4*pi/9)) + 2*pi*n {n in Z}"
    );
    assert_eq!(
        in_one_function("sin(x)^5 - sin(x) - 1 = 0, x"),
        "not solved exactly: sin(x)^5 - sin(x) - 1 = 0"
    );
}

#[test]
fn a_polynomial_in_a_square_root() {
    assert_eq!(in_one_function("sqrt(x+1) = x, x"), "x = sqrt(5)/2 + 0.5");
    assert_eq!(in_one_function("sqrt(x) + x = 6, x"), "x = 4");
    assert_eq!(in_one_function("sqrt(2x+3) + x = 0, x"), "x = -1");
    assert_eq!(in_one_function("sqrt(x+1)/x = 2, x"), "x = sqrt(17)/8 + 0.125");
    assert_eq!(in_one_function("x + sqrt(x) + 1 = 0, x"), "no real solutions");
    in_one_function("sqrt(x+1)*x = 2, x");
}

#[test]
fn not_a_polynomial_in_one_function() {
    for equation in
        ["e^x = x", "4^x + 9^x = 3", "cos(x^2) = sin(x)", "sin(x) + cos(2x^2) = 1", "x*sin(x) = 1"]
    {
        assert!(refused(&format!("{equation}, x")).starts_with("solve can't solve"), "{equation}");
    }
}

// ---- What C4n left (c4-solving.md, "What C4n left") ----

/// `solve(args)`, printed; every root, and every family at n = −2..=2, makes the equation
/// hold numerically (Canon can't cancel e^ln(5)).
fn held(args: &str) -> String {
    let found = solve(args).unwrap_or_else(|e| panic!("solve({args}): {e}"));
    let equation = args.rsplit_once(',').expect("an unknown").0;
    let (lhs, rhs) = equation.split_once('=').expect("an equation");
    let difference = p(&format!("({lhs}) - ({rhs})"));
    roots_hold(&found, &difference).unwrap_or_else(|e| panic!("solve({args}): {e}"));
    found.to_string()
}

fn each(cases: &[(&str, &str)]) {
    for (equation, answer) in cases {
        assert_eq!(held(&format!("{equation}, x")), *answer, "{equation}");
    }
}

#[test]
fn bases_that_are_powers_of_one_number() {
    each(&[
        ("4^x - 6*2^x + 8 = 0", "x = 1 or x = 2"),
        ("9^x - 4*3^(x+1) + 27 = 0", "x = 1 or x = 2"),
        ("8^x = 2^x + 6", "x = 1"),
        ("(1/2)^x + 4^x = 2", "x = ln((sqrt(5) - 1)/2)/ln(2) ≈ -0.694242 or x = 0"),
        ("(4/9)^x - (2/3)^x = 2", "x = -ln(2)/ln(3/2)"),
    ]);
    // 2 and 3 are powers of no one number
    // no formula, and 1 isn't the root: a search has to find it
    assert!(refused("2^x + 3^x = 6, x").contains("exactly yet"));
}

#[test]
fn polynomials_in_tan_and_ln() {
    each(&[
        ("tan(x)^2 = tan(x)", "x = pi*n or x = pi/4 + pi*n {n in Z}"),
        ("ln(x)^2 = ln(x) + 2", "x = 1/e or x = e^2"),
        ("ln(x - 1)^2 = 4", "x = e^(-2) + 1 or x = e^2 + 1"),
        // falling in x: smallest first all the same
        ("ln(1 - x)^2 = ln(1 - x) + 2", "x = -e^2 + 1 or x = -1/e + 1"),
        ("ln(x)^2 + ln(x) + 1 = 0", "no real solutions"),
        ("1/tan(x) = tan(x)", "x = -pi/4 + pi*n or x = pi/4 + pi*n {n in Z}"),
    ]);
}

#[test]
fn multiples_of_one_angle() {
    each(&[
        ("cos(2x) = sin(x)", "x = -pi/2 + 2*pi*n or x = pi/6 + 2*pi*n or x = 5*pi/6 + 2*pi*n {n in Z}"),
        ("sin(2x) = cos(x)", "x = pi/2 + pi*n or x = pi/6 + 2*pi*n or x = 5*pi/6 + 2*pi*n {n in Z}"),
        ("sin(x) = sin(2x)", "x = pi*n or x = -pi/3 + 2*pi*n or x = pi/3 + 2*pi*n {n in Z}"),
        ("cos(3x) = cos(x)", "x = pi + 2*pi*n or x = pi/2 + pi*n or x = 2*pi*n {n in Z}"),
        ("cos(x/2) = sin(x)", "x = pi + 2*pi*n or x = pi/3 + 4*pi*n or x = 5*pi/3 + 4*pi*n {n in Z}"),
        ("sin(2x) = sin(x)^2", "x = pi*n or x = atan(2) + pi*n {n in Z}"),
        ("sin(x)*cos(x) = 0", "x = pi/2 + pi*n or x = pi*n {n in Z}"),
        ("sin(2x) = 2*sin(x)*cos(x)", "every x"),
    ]);
}

#[test]
fn a_sin_and_a_cos() {
    each(&[
        ("sin(x) + cos(x) = 1", "x = 2*pi*n or x = pi/2 + 2*pi*n {n in Z}"),
        ("3*sin(x) + 4*cos(x) = 5", "x = pi/2 - atan(4/3) + 2*pi*n {n in Z}"),
        ("3*sin(x) + 4*cos(x) = 3", "x = pi/2 + 2*pi*n or x = pi/2 - 2*atan(4/3) + 2*pi*n {n in Z}"),
        ("sqrt(3)*sin(x) - cos(x) = 1", "x = pi + 2*pi*n or x = pi/3 + 2*pi*n {n in Z}"),
        ("sin(x) - sqrt(3)*cos(x) = -1", "x = -pi/2 + 2*pi*n or x = pi/6 + 2*pi*n {n in Z}"),
        ("sin(x) + cos(x) = sqrt(2)", "x = pi/4 + 2*pi*n {n in Z}"),
        ("sin(x) + cos(x) = -sqrt(2)", "x = -3*pi/4 + 2*pi*n {n in Z}"),
        ("sin(x) - cos(x) = 2", "no real solutions"),
        ("sin(x) + cos(x) = pi", "no real solutions"),
        ("sin(x + 1) + cos(x + 1) = 1", "x = -1 + 2*pi*n or x = pi/2 - 1 + 2*pi*n {n in Z}"),
    ]);
}

#[test]
fn a_product_is_0_where_a_factor_is() {
    each(&[
        ("x*ln(x) = 0", "x = 1"),
        ("x*ln(x) = x", "x = e"),
        ("(ln(x) - 1)*(x - e) = 0", "x = e"),
        ("(e^x - e^2)*(x - 2)*(x + 1) = 0", "x = -1 or x = 2"),
        ("x*sin(x) = 0", "x = pi*n {n in Z}"),
        ("x*sin(x)^2 = x", "x = 0 or x = -pi/2 + 2*pi*n or x = pi/2 + 2*pi*n {n in Z}"),
        ("x*(sin(x) + cos(x) - 1) = 0", "x = 2*pi*n or x = pi/2 + 2*pi*n {n in Z}"),
        ("x*e^x*ln(x - 2) = 0", "x = 3"),
    ]);
    // a factor with no method is said, and the answer doesn't claim to be all
    assert_eq!(solved("(x - 1)*(ln(x) - cos(x)) = 0, x"), "x = 1; not solved exactly: cos(x) - ln(x) = 0");
    // a factor that is 0 nowhere for most a, but not all: nothing is claimed
    assert!(refused("x*a^x = 0, x").contains("exactly yet"));
}

#[test]
fn polynomials_in_a_power_of_x() {
    each(&[
        (
            "x^4 - 5x^2 + 3 = 0",
            "x = -sqrt((5 + sqrt(13))/2) ≈ -2.07431 or x = -sqrt((5 - sqrt(13))/2) ≈ -0.835 or \
             x = sqrt((5 - sqrt(13))/2) ≈ 0.835 or x = sqrt((5 + sqrt(13))/2) ≈ 2.07431",
        ),
        (
            "x^6 - 3x^3 + 1 = 0",
            "x = ((3 - sqrt(5))/2)^(1/3) ≈ 0.725563 or x = ((3 + sqrt(5))/2)^(1/3) ≈ 1.37824; \
             more roots in ℂ, not listed",
        ),
        (
            "x^6 + 3x^3 + 1 = 0",
            "x = -((3 + sqrt(5))/2)^(1/3) ≈ -1.37824 or x = -((3 - sqrt(5))/2)^(1/3) ≈ -0.725563; \
             more roots in ℂ, not listed",
        ),
        ("x^4 + x^2 + 5 = 0", "no real solutions"),
        ("(x - 1)*(x^5 - 2) = 0", "x = 1 or x = 2^(1/5); more roots in ℂ, not listed"),
        ("x^6 = -1", "no real solutions; in ℂ: x = -i or x = i; more roots in ℂ, not listed"),
    ]);
    assert_eq!(
        solved_text("x^4 + x^2 - 1 = 0, x"),
        "x = -sqrt((-1 + sqrt(5))/2) ≈ -0.786151 or x = sqrt((-1 + sqrt(5))/2) ≈ 0.786151; \
         in ℂ also: x = -sqrt((1 + sqrt(5))/2)*i or x = sqrt((1 + sqrt(5))/2)*i"
    );
    // no quartic formula
    assert_eq!(solved_text("x^4 - x - 1 = 0, x"), "not solved exactly: x^4 - x - 1 = 0");
}

#[test]
fn a_range_written_in_the_call_cuts_an_exact_answer() {
    let said =
        |args: &str| solve_with(&format!("solve({args})"), &Definitions::default()).expect(args).to_string();
    for (args, answer) in [
        ("x^3 - 3*x + 1 = 0, x, 0, 1", "x = 2*cos(4*pi/9) ≈ 0.347296"),
        ("x^3 - 3*x + 1 = 0, x, 5, 6", "no roots in 5 ≤ x ≤ 6"),
        // an end counts, at either side
        ("x^2 = 2, x, 0, sqrt(2)", "x = sqrt(2)"),
        ("x^2 = 2, x, -sqrt(2), 0", "x = -sqrt(2)"),
        // roots in ℂ aren't in a real range
        ("x^2 = -1, x, -5, 5", "no roots in -5 ≤ x ≤ 5"),
        ("x^3 = 2, x, -5, 5", "x = 2^(1/3)"),
        // families give their members
        ("sin(x) = 0, x, -pi, pi", "x = -pi or x = 0 or x = pi"),
        ("sin(x) = 1/2, x, 0, 10", "x = pi/6 or x = 5*pi/6 or x = 13*pi/6 or x = 17*pi/6"),
        ("tan(x) = 1, x, -4, 4", "x = -3*pi/4 or x = pi/4 or x = 5*pi/4"),
        ("cos(x) = 1, x, 1, 2", "no roots in 1 ≤ x ≤ 2"),
        // too many to list, or n not linear: the family under the range
        ("sin(x) = 0, x, 0, 1000000", "x = pi*n {0 ≤ pi*n ≤ 1000000} {n in Z}"),
        // what can't be decided says so
        ("a*x = 1, x, 0, 1", "x = 1/a {a ≠ 0}{0 ≤ 1/a ≤ 1}; for a = 0: no solutions"),
        ("x*a = a, x, 2, 3", "no roots in 2 ≤ x ≤ 3; for a = 0: 2 ≤ x ≤ 3"),
        ("x = x, x, 0, 1", "0 ≤ x ≤ 1"),
    ] {
        assert_eq!(said(args), answer, "solve({args})");
    }
}

#[test]
fn a_quadratic_with_complex_numbers_lists_its_roots_in_complex_numbers() {
    let defs = Definitions::new(&[parse_definition("c = -0.8 + 0.156i").unwrap()]).unwrap();
    assert_eq!(
        solve_with("solve(x^2 = c, x)", &defs).unwrap().to_string(),
        "no real solutions; in ℂ: x = -sqrt((sqrt(41521) - 200)/500) - sqrt((sqrt(41521) + 200)/500)*i \
         ≈ -0.0867989 - 0.898629i or x = sqrt((sqrt(41521) - 200)/500) + sqrt((sqrt(41521) + 200)/500)*i \
         ≈ 0.0867989 + 0.898629i"
    );
    let said =
        |args: &str| solve_with(&format!("solve({args})"), &Definitions::default()).expect(args).to_string();
    for (args, roots) in [
        ("x^2 = i, x", "-sqrt(2)/2 - sqrt(2)/2*i or x = sqrt(2)/2 + sqrt(2)/2*i"),
        ("x^2 = -4i, x", "-sqrt(2) + sqrt(2)*i or x = sqrt(2) - sqrt(2)*i"),
        ("x^2 = -3 - 4i, x", "-1 + 2*i or x = 1 - 2*i"),
        ("x^2 = (1 + i)^2, x", "-1 - i or x = 1 + i"),
        ("x^2 - 2i*x - 1 = 0, x", "i"),
    ] {
        assert_eq!(said(args), format!("no real solutions; in ℂ: x = {roots}"), "solve({args})");
    }
    // a real root among them is listed as one
    assert_eq!(said("x^2 = i*x, x"), "x = 0; in ℂ also: x = i");
    assert_eq!(said("i*x^2 = i, x"), "x = -1 or x = 1");
    // none of them lies in a real range
    assert_eq!(said("x^2 = i, x, -5, 5"), "no roots in -5 ≤ x ≤ 5");
    // the roots put back make the equation hold: x² and the linear term, as numbers
    for args in ["x^2 = i", "x^2 + x = i", "x^2 - 2x + i = 0", "2x^2 + 2i*x = 3", "(x + 1)^2 = i"] {
        let found = solve(&format!("{args}, x")).unwrap();
        let (lhs, rhs) = args.split_once('=').unwrap();
        let difference = p(&format!("({lhs}) - ({rhs})"));
        assert_eq!(found.roots.len() + found.non_real.len(), 2, "{args}");
        for root in &found.non_real {
            let at_root = substitute(&difference, "x", root).unwrap();
            let value = mathcore::compile_complex(&at_root, &[]).unwrap().eval(&[]);
            assert!(value.re.hypot(value.im) < 1e-12, "{args}: {root} gives {value:?}");
        }
    }
}

#[test]
fn logs_gathered_and_absolute_values_split_by_sign() {
    let said =
        |args: &str| solve_with(&format!("solve({args})"), &Definitions::default()).expect(args).to_string();
    for (args, answer) in [
        ("ln(x) + ln(x + 1) = 0, x", "x = (-1 + sqrt(5))/2"),
        ("ln(x) + ln(x + 1) = 1, x", "x = (sqrt(4*e + 1) - 1)/2 ≈ 1.22287"),
        ("ln(x) + ln(x - 1) = ln(2), x", "x = 2"),
        ("ln(x) - ln(x + 1) = ln(1/2), x", "x = 1"),
        ("2*ln(x) - ln(x + 2) = 0, x", "x = 2"),
        ("ln(x - 1) - ln(x) = 0, x", "no solutions"),
        ("abs(x) = x^2, x", "x = -1 or x = 0 or x = 1"),
        ("x*abs(x) = 4, x", "x = 2"),
        ("abs(x - 1) = 2x, x", "x = 1/3"),
        ("abs(x) = abs(x - 2), x", "x = 1"),
        ("abs(x^2 - 1) = x + 1, x", "x = -1 or x = 0 or x = 2"),
        ("x^2 + abs(x) + 1 = 0, x", "no real solutions"),
        ("abs(x) = x, x", "x ≥ 0"),
        ("abs(x)^2 = x^2, x", "every x"),
        ("abs(x) - x^2 = 0, x, 0.5, 2", "x = 1"),
    ] {
        assert_eq!(said(args), answer, "solve({args})");
    }
    // a special value of a parameter would be lost, or x is: nothing is claimed
    for args in ["ln(x) - ln(a*x) = 0, x", "abs(x) - x = a, x"] {
        assert!(refused(args).contains("exactly yet"), "{args}");
    }
    assert_eq!(said("a*abs(x) = a, x"), "x = -1 {a ≠ 0} or x = 1 {a ≠ 0}; for a = 0: every x");
}

#[test]
fn a_sum_that_only_rises_has_one_root() {
    for (args, answer) in [
        ("2^x + 3^x = 5, x", "x = 1"),
        ("2^x + 3^x = 13, x", "x = 2"),
        ("2^x + x = 3, x", "x = 1"),
        ("e^x + x = 1, x", "x = 0"),
        ("ln(x) + x = 1, x", "x = 1"),
        ("x^3 + 2^x = 3, x", "x = 1"),
        ("(1/2)^x - x = 3, x", "x = -1"),
        ("e^x + sqrt(x) = 1, x", "x = 0"),
    ] {
        assert_eq!(solved_text(args), answer, "solve({args})");
    }
    // one rises and one falls, or the root isn't a simple number: not claimed
    assert!(refused("2^x - 3^x = 0, x").contains("exactly yet"));
    assert!(refused("sqrt(x) + sqrt(x + 1) = 2, x").contains("exactly yet"));
}

#[test]
fn guards_that_always_hold_go_and_a_zero_base_is_a_case() {
    let said =
        |args: &str| solve_with(&format!("solve({args})"), &Definitions::default()).expect(args).to_string();
    for (args, answer) in [
        // tan and cot have their poles on the real line only
        ("tan(x)*(x^2 + 1) = 0, x", "x = pi*n {n in Z}; in ℂ also: x = -i or x = i"),
        ("cot(x)*(x^2 + 4) = 0, x", "x = pi/2 + pi*n {n in Z}; in ℂ also: x = -2*i or x = 2*i"),
        // 0^x is 0 for every x > 0
        ("a^x = 0, x", "no real solutions {a ≠ 0}; for a = 0: x > 0"),
        ("0^x = 0, x", "x > 0"),
        ("0^(x - 2) = 0, x", "x > 2"),
        ("3*(a - 1)^x = 0, x", "no real solutions {a - 1 ≠ 0}; for a = 1: x > 0"),
        ("0^x = 0, x, -1, 1", "0 < x ≤ 1"),
        ("2^x = 0, x", "no solutions"),
    ] {
        assert_eq!(said(args), answer, "solve({args})");
    }
    assert!(said("b*a^x = 0, x").starts_with("no real solutions {a ≠ 0}{b ≠ 0}; for "));
}

/// What `solve(args)` says, whatever it is.
fn said(args: &str) -> String {
    solve_with(&format!("solve({args})"), &Definitions::default()).expect(args).to_string()
}

#[test]
fn a_range_lists_the_members_of_a_family_that_isnt_linear() {
    for (args, answer) in [
        (
            "sin(x^2) = 0, x, 0, 4",
            "x = 0 or x = sqrt(pi) or x = sqrt(2*pi) or x = sqrt(3*pi) or x = sqrt(4*pi) or x = sqrt(5*pi)",
        ),
        ("sin(x^2) = 0, x, -2, 2", "x = -sqrt(pi) or x = 0 or x = sqrt(pi)"),
        ("cos(sqrt(x)) = 0, x, 0, 100", "x = pi^2/4 or x = 9*pi^2/4 or x = 25*pi^2/4"),
        ("sin(1/x) = 0, x, 0.1, 1", "x = 1/(3*pi) or x = 1/(2*pi) or x = 1/pi"),
        ("sin(ln(x)) = 0, x, 1, 1000", "x = 1 or x = e^pi or x = e^(2*pi)"),
        ("sin(x^2 + 1) = 0, x, 0, 3", "x = sqrt(pi - 1) or x = sqrt(2*pi - 1) or x = sqrt(3*pi - 1)"),
        ("tan(cbrt(x)) = 1, x, -100, 100", "x = -27*pi^3/64 or x = pi^3/64 or x = 125*pi^3/64"),
        ("sin(sqrt(x) + 1) = 0, x, 0, 100", "x = (pi - 1)^2 or x = (2*pi - 1)^2 or x = (3*pi - 1)^2"),
        ("cos(3/(x^2 + 1)) = 0, x, -5, 5", "x = -sqrt(6/pi - 1) or x = sqrt(6/pi - 1)"),
    ] {
        assert_eq!(said(args), answer, "solve({args})");
    }
    // infinitely many, and more than are listed: they stay families under the range
    for args in ["sin(1/x) = 0, x, -1, 1", "sin(x^2) = 0, x, 0, 1000"] {
        assert!(said(args).contains("{n in Z}"), "{args}: {}", said(args));
    }
    // two families that share 0: both are listed or neither is, so 0 isn't said twice
    assert!(!said("sin(x^2) = 0, x, -2, 1000").starts_with("x = -sqrt(pi) or"));
}

#[test]
fn a_power_of_x_that_is_a_complex_number_has_all_its_roots() {
    assert_eq!(
        said("x^3 = i, x"),
        "no real solutions; in ℂ: x = i/2 - sqrt(3)/2 or x = -i or x = sqrt(3)/2 + i/2"
    );
    assert!(said("x^3 = 2 + 2i, x").starts_with("no real solutions; in ℂ: x = -1 + i or x = "));
    for (equation, k) in [
        ("x^3 = i", 3),
        ("x^3 = -i", 3),
        ("x^3 = 2 + 2i", 3),
        ("x^3 = -1 - i", 3),
        ("x^3 = 1 + 2i", 3),
        ("x^3 = -3 - 4i", 3),
        ("x^3 = sqrt(3) + i", 3),
        ("x^3 = pi*i", 3),
        ("x^-3 = i", 3),
        ("-x^3 = i", 3),
        ("2x^3 - 2i = 0", 3),
        ("(x - 1)^3 = i", 3),
        ("x^4 = i", 4),
        ("x^5 = -3 + 4i", 5),
        ("x^6 = 1 - i", 6),
        ("x^8 = i", 8),
    ] {
        let found = solve(&format!("{equation}, x")).unwrap();
        assert!(found.roots.is_empty() && found.non_real.len() == k, "{equation}: {found}");
        // each put back in, and no two the same
        let (lhs, rhs) = equation.split_once('=').unwrap();
        let difference = p(&format!("({lhs}) - ({rhs})"));
        let value = |e: &Expr| compile_complex(e, &[]).unwrap().eval(&[]);
        let values: Vec<_> = found.non_real.iter().map(value).collect();
        for (i, root) in found.non_real.iter().enumerate() {
            let left = value(&substitute(&difference, "x", root).unwrap());
            assert!(left.re.hypot(left.im) < 1e-9, "{equation}: {root} leaves {} + {}i", left.re, left.im);
            for other in &values[..i] {
                assert!(
                    (values[i].re - other.re).hypot(values[i].im - other.im) > 1e-3,
                    "{equation}: {found}"
                );
            }
        }
        assert!(values.windows(2).all(|pair| pair[0].re <= pair[1].re + 1e-12), "{equation}: {found}");
    }
}

#[test]
fn a_negative_base_is_never_zero() {
    for args in ["(-2)^x = 0, x", "(-2)^x = 0, x, -5, 5", "3*(-1/2)^(x^2) = 0, x", "(1 - pi)^x = 0, x"] {
        assert_eq!(said(args), "no solutions", "solve({args})");
    }
}

#[test]
fn a_parameter_as_a_factor_is_a_condition_and_a_case() {
    assert_eq!(said("a*x*ln(x) = 0, x"), "x = 1 {a ≠ 0}; for a = 0: x > 0");
    let two = said("a*b*x*ln(x) = 0, x");
    assert!(two.starts_with("x = 1 {a ≠ 0}{b ≠ 0}; for a = 0:"), "{two}");
    // with nothing listed, what must not be 0 is still said
    let none = said("a*sqrt(x)*(ln(x)^2 + 1) = 0, x");
    assert!(none.contains("{a ≠ 0}") && none.contains("for a = 0"), "{none}");
}

/// A constant is written as it's worked out or not: the same answer.
#[test]
fn a_constant_that_simplifies_is_the_number_it_is() {
    for (written, plain) in [
        ("asin(-1)^2 = atan(9*x), x", "pi^2/4 = atan(9*x), x"),
        ("asin(1)^2 = asin(x), x", "pi^2/4 = asin(x), x"),
        ("e^x = asin(-1), x", "e^x = -pi/2, x"),
        ("sqrt(x) = asin(-1), x", "sqrt(x) = -pi/2, x"),
        ("sin(x) = acos(-1), x", "sin(x) = pi, x"),
        ("atan(x) = asin(1)/2, x", "atan(x) = pi/4, x"),
    ] {
        assert_eq!(solve(written).unwrap().to_string(), solve(plain).unwrap().to_string(), "{written}");
    }
    // both of a pair are simplified
    assert_eq!(undone("ln(x^2) = -4, x"), "x = -1/e^2 or x = 1/e^2");
    assert_eq!(solve("asin(-1)^2 = atan(9*x), x").unwrap().to_string(), "no solutions");
}

/// The first three are kept as families on purpose in round 35: solve can't solve the forms
/// simplify now writes their left sides in (docs/design/round-35.md, C1).
#[test]
fn trig_of_inverse_trig_in_an_equation() {
    for (written, answer) in [
        (
            "sin(atan(x)) = 1/2, x",
            "x = tan(2*pi*n + pi/6) {-pi/2 < 2*pi*n + pi/6 < pi/2} or x = tan(2*pi*n + 5*pi/6) {-pi/2 < 2*pi*n + 5*pi/6 < pi/2} {n in Z}",
        ),
        (
            "cos(asin(x)) = 1/2, x",
            "x = sin(2*pi*n - pi/3) {-pi/2 ≤ 2*pi*n - pi/3 ≤ pi/2} or x = sin(2*pi*n + pi/3) {-pi/2 ≤ 2*pi*n + pi/3 ≤ pi/2} {n in Z}",
        ),
        ("tan(acos(x)) = 1, x", "x = cos(pi*n + pi/4) {0 ≤ pi*n + pi/4 ≤ pi} {n in Z}"),
        ("x*sin(atan(x)) = 0, x", "x = 0"),
        ("sin(atan(x)) + x = 0, x", "x = 0"),
    ] {
        assert_eq!(solve(written).unwrap().to_string(), answer, "{written}");
    }
}

/// Simplifying joins `x + x` and drops `x - x`, but writes sin(atan(u)) as a root, which
/// undoing can't read: the inverse is held while the rest is simplified.
#[test]
fn an_inverse_is_held_while_the_rest_is_simplified() {
    for (written, plain) in [
        ("sin(atan(x + x)) = 1/2, x", "sin(atan(2*x)) = 1/2, x"),
        ("sin(atan(x*x)) = 1/2, x", "sin(atan(x^2)) = 1/2, x"),
        ("sin(atan(x) + (x - x)) = 1/2, x", "sin(atan(x)) = 1/2, x"),
        ("(1 - (x - x))/sin(atan(x)) = 2, x", "1/sin(atan(x)) = 2, x"),
        ("(x - x) + cos(2) + sin(atan(x)) = 0, x", "cos(2) + sin(atan(x)) = 0, x"),
    ] {
        assert_eq!(solve(written).unwrap().to_string(), solve(plain).unwrap().to_string(), "{written}");
    }
    // the conditions of what cancels are kept: 0 is the root of x/x*sin(atan(x)) = 0 left out
    assert_eq!(solve("sin(atan(x)*x/x) = 0, x").unwrap().to_string(), "no solutions");
    // two inverses that differ aren't one letter
    assert!(solve("sin(atan(x)) + cos(atan(2*x)) = 1/3, x").is_err());
}

#[test]
fn a_root_of_a_root_is_one_root() {
    assert_eq!(solve("(x^3)^3 = 24, x").unwrap().to_string(), solve("x^9 = 24, x").unwrap().to_string());
    assert_eq!(undone("(x^2)^2 = 24, x"), "x = -24^(1/4) or x = 24^(1/4)");
    let shifted = solve("(1 - x)^3 = -24, x").unwrap().to_string();
    assert!(shifted.starts_with("x = 24^(1/3) + 1") || shifted.starts_with("x = 1 + 24^(1/3)"), "{shifted}");
}

// Intervals beside roots (c4-solving.md, "Round 35's solve").

fn answered(args: &str) -> String {
    solve_with(&format!("solve({args})"), &Definitions::default()).expect(args).to_string()
}

#[test]
fn a_set_of_comparisons_is_an_interval() {
    for (args, answer) in [
        ("abs(x) = x, x", "x ≥ 0"),
        ("abs(x) = x, x, -2, 5", "0 ≤ x ≤ 5"),
        ("sqrt(x)^2 = x, x", "x ≥ 0"),
        ("x = x, x, 0, 1", "0 ≤ x ≤ 1"),
        ("x = x, x", "every x"),
        ("x/x = 1, x", "every x {x ≠ 0}"),
        // an end that isn't a fraction comes from a range only
        ("abs(x - pi) = x - pi, x", "every x {-pi + x ≥ 0}"),
        ("abs(x^2 - 1) = x^2 - 1, x", "every x {x^2 - 1 ≥ 0}"),
        ("abs(x) = x, x, -2, pi", "0 ≤ x ≤ pi"),
        ("x = x, x, 0, pi", "0 ≤ x ≤ pi"),
        // cut to one point, and past it
        ("abs(x) = x, x, -2, 0", "x = 0"),
        ("abs(x) = x, x, -2, -1", "no roots in -2 ≤ x ≤ -1"),
    ] {
        assert_eq!(answered(args), answer, "solve({args})");
    }
}

/// A range end that is 0, though that can't be proven.
const HIDDEN_ZERO: &str = "sqrt(2 + sqrt(3)) - (sqrt(6) + sqrt(2))/2";

#[test]
fn a_range_end_that_cant_be_ordered_keeps_the_braces_or_claims_nothing() {
    assert_eq!(
        answered(&format!("abs(x) = x, x, -1, {HIDDEN_ZERO}")),
        format!("every x {{x ≥ 0}}{{-1 ≤ x ≤ {HIDDEN_ZERO}}}")
    );
    assert_eq!(
        answered(&format!("(abs(x) - x)*(x + 2) = 0, x, -3, {HIDDEN_ZERO}")),
        "can't tell: the range's ends aren't numbers that can be proven with"
    );
}

#[test]
fn several_absolute_values_list_intervals_beside_roots() {
    for (args, answer) in [
        ("abs(x) + abs(x - 1) = 1, x", "0 ≤ x ≤ 1"),
        ("abs(x) + abs(x - 2) = 2, x", "0 ≤ x ≤ 2"),
        ("(abs(x) + abs(x - 1) - 1)*(x - 3) = 0, x", "0 ≤ x ≤ 1 or x = 3"),
        ("(abs(x) - x)*(x + 2) = 0, x", "x = -2 or x ≥ 0"),
        // the root closes its end
        ("abs(x - 1) = 1 - x, x", "x ≤ 1"),
        ("(x + 3)*(abs(x) - x) = 0, x", "x = -3 or x ≥ 0"),
        ("(abs(x) - x)*(x - 2) = 0, x", "x ≥ 0"),
        ("abs(x - 1) + abs(x + 1) = 2*abs(x), x", "x ≤ -1 or x ≥ 1"),
        ("(x - abs(x))*(x + abs(x)) = 0, x", "every x"),
        ("abs(x)*(abs(x - 1) - x + 1) = 0, x", "x = 0 or x ≥ 1"),
        ("(abs(x) - x)*(x^2 - 2) = 0, x", "x = -sqrt(2) or x ≥ 0"),
        ("(abs(x) - x)*ln(x + 2) = 0, x", "x = -1 or x ≥ 0"),
        ("(abs(x) - x)*(x^2 + 1) = 0, x", "x ≥ 0"),
        ("(abs(x) + abs(x - 1) - 1)*(x - 3) = 0, x, 1/2, 4", "0.5 ≤ x ≤ 1 or x = 3"),
    ] {
        assert_eq!(answered(args), answer, "solve({args})");
    }
    // with a letter, a family or a hole, no list says it
    for args in
        ["(abs(x) - x)*(x - a) = 0, x", "(abs(x) - x)*sin(x) = 0, x", "(abs(x) - x)*(x + 2)/(x - 5) = 0, x"]
    {
        assert!(answered(args).contains("exactly yet"), "solve({args})");
    }
    // one choice alone under a hole stays "every x" under its conditions
    assert_eq!(answered("(abs(x) - x)/(x - 5) = 0, x"), "every x {x - 5 ≠ 0}{x ≥ 0}");
    let found = solve("(abs(x) + abs(x - 1) - 1)*(x - 3) = 0, x").unwrap();
    let end = |n: i64| Some(mathcore::End { at: Expr::int(n), included: true });
    assert_eq!(found.intervals, [mathcore::Span { lo: end(0), hi: end(1) }]);
    assert_eq!(found.roots, [Expr::int(3)]);
}

#[test]
fn minus_one_to_a_power_is_every_other_whole_number() {
    for (args, answer) in [
        ("(-1)^x = 1, x", "x = 2*n {n in Z}"),
        ("(-1)^x = -1, x", "x = 1 + 2*n {n in Z}"),
        ("(-1)^(2*x) = 1, x", "x = n {n in Z}"),
        ("(-1)^(x + 1) = 1, x", "x = -1 + 2*n {n in Z}"),
        ("(-1)^x = 2, x", "no real solutions"),
        ("(-1)^x = 1/2, x", "no real solutions"),
        ("(-1)^x = 0, x", "no solutions"),
        ("(-1)^x = 1, x, 0, 6", "x = 0 or x = 2 or x = 4 or x = 6"),
        ("(-1)^x = -1, x, 0, 4", "x = 1 or x = 3"),
    ] {
        assert_eq!(answered(args), answer, "solve({args})");
    }
    // a second whole number, or a right side that isn't a fraction
    for args in ["(-1)^sin(x) = 1, x", "(-1)^x = sqrt(2), x", "(-1)^x = a, x"] {
        assert!(refused(args).contains("exactly yet"), "{args}");
    }
}

#[test]
fn a_letter_in_a_range_search_is_said_as_without_the_range() {
    let words = "solve can't solve -a + x^x = 0 exactly yet";
    assert_eq!(answered("x^x = a, x"), words);
    assert_eq!(answered("x^x = a, x, 0, 5"), words);
    let unsolved = "not solved exactly: -a + -1*x + x^5 = 0 (numeric roots need values for the parameters)";
    assert_eq!(answered("x^5 - x - a = 0, x, 0, 5"), unsolved);
}
