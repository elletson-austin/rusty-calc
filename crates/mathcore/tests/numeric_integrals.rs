//! Numeric integrals that know their error (analysis.md): `estimate`, and infinite bounds in
//! both rules.
//!
//! |t| is written `sqrt(t^2)` here: the exact step (cas/integrate) splits at `abs` and takes
//! `max` by cases, and the rule under test would never be reached.

use mathcore::{
    Constant, Definitions, Estimate, Expr, IntegralStop, Number, Var, Verdict, compile, estimate, mentions,
    parse, parse_definition,
};

const INF: f64 = f64::INFINITY;

fn found(text: &str) -> Estimate {
    match estimate(&parse(text).unwrap(), false).unwrap().expect("has an integral") {
        Verdict::Found(found) => found.value,
        other => panic!("{text}: {other:?}"),
    }
}

/// Within its error of `exact`, which leaves `digits` digits.
fn right(estimate: Estimate, exact: f64, digits: i32) {
    let off = (estimate.value.re - exact).abs();
    let ulps = 4.0 * f64::EPSILON * exact.abs();
    assert!(off <= estimate.error + ulps, "{estimate:?} is {off} from {exact}");
    assert!(estimate.error <= 10f64.powi(-digits) * exact.abs().max(1.0), "{estimate:?} for {exact}");
}

fn stop(text: &str) -> IntegralStop {
    match estimate(&parse(text).unwrap(), false).unwrap().expect("has an integral") {
        Verdict::CantTell(why) => match why.cause {
            mathcore::Cause::NumericIntegral(stop) => stop,
            other => panic!("{text}: {other}"),
        },
        other => panic!("{text}: {other:?}"),
    }
}

fn number(x: f64) -> Box<Expr> {
    Box::new(Expr::Num(Number::Approx(x)))
}

/// ∫ of `f` (in t) from `lo` to `hi`, which may be infinite.
fn over(f: &str, lo: f64, hi: f64) -> Expr {
    // built, not parsed: parsing gives an integral the CAS can work out its closed form
    Expr::Integrate { f: Box::new(parse(f).unwrap()), var: Var::literal("t"), lo: number(lo), hi: number(hi) }
}

#[test]
fn no_integral_means_no_estimate() {
    assert!(estimate(&parse("sin(1) + 2").unwrap(), false).unwrap().is_none());
    assert!(estimate(&parse("sum(n, n, 1, 3)").unwrap(), false).unwrap().is_none());
}

#[test]
fn the_error_is_carried_through_the_expression() {
    let i = 0.746_824_132_812_427; // ∫₀¹ e^(−t²)
    let base = "integrate(e^(-t^2), t, 0, 1)";
    right(found(base), i, 11);
    right(found(&format!("2*{base} + 1")), 2.0 * i + 1.0, 11);
    right(found(&format!("{base}*{base}")), i * i, 11);
    right(found(&format!("sin({base})")), i.sin(), 11);
    right(found(&format!("1/{base}^2")), 1.0 / (i * i), 11);
    right(found("integrate(t, t, 0, integrate(sqrt(t^2), t, -1, 1))"), 0.5, 11);
    right(found("integrate(integrate(sqrt((s - t)^2), s, 0, 1), t, 0, 1)"), 1.0 / 3.0, 9);
    // 0 everywhere for some of the outer variables' values, which is no failure inside
    right(found("integrate(integrate(integrate(sqrt((s*t*u)^2), s, 0, 1), t, 0, 1), u, 0, 1)"), 0.125, 9);
}

#[test]
fn cancelling_digits_are_lost_and_said_to_be() {
    let base = "integrate(e^(-t^2), t, 0, 1)";
    let big = found(&format!("10^15*{base} - 10^15*{base} + 1"));
    assert!(big.error > 0.1, "{big:?}");
    // cancellation inside the integrand
    let inside = found("integrate(sqrt((t + 10^12)^2) - 10^12, t, 0, 1)");
    assert!(inside.error > 1e-5, "{inside:?}");
    right(inside, 0.5, 2);
}

#[test]
fn a_condition_nearer_than_the_error_is_undecided() {
    // ∫₋₁¹ |t| is 1, to within its error: which side of 1 isn't known
    let base = "integrate(sqrt(t^2), t, -1, 1)";
    assert_eq!(stop(&format!("{{{base} < 1: 2, 3}}")), IntegralStop::Undecided);
    right(found(&format!("{{{base} < 2: 2, 3}}")), 2.0, 12);
}

#[test]
fn an_integral_that_does_not_settle_stops_the_whole_value() {
    assert!(
        matches!(stop("integrate(1/sqrt(t^2 + t - t), t, -1, 1)"), IntegralStop::NotSettling(at) if at.abs() < 1e-6)
    );
    assert!(matches!(stop("2 + 0*integrate(1/sqrt(t^2 + t - t), t, -1, 1)"), IntegralStop::NotSettling(_)));
    assert!(matches!(
        stop("integrate(integrate(1/sqrt(s^2 + s - s), s, -t, t), t, 1, 2)"),
        IntegralStop::NotSettling(_)
    ));
    assert!(matches!(stop("integrate(sqrt(t)*sqrt(t^2), t, -1, 1)"), IntegralStop::Undefined(_)));
    assert_eq!(stop("integrate({max(t, 0) + floor(t - t + 0.5) < 2: 0, 1}, t, 0, 1)"), IntegralStop::AllZero);
    assert_eq!(stop("integrate(sin(1000000000*sqrt(t^2)), t, 0, 1)"), IntegralStop::TooCostly);
}

#[test]
fn infinite_bounds_in_the_adaptive_rule() {
    let pi = std::f64::consts::PI;
    let at = |e: &Expr| match estimate(e, false).unwrap().unwrap() {
        Verdict::Found(found) => found.value,
        other => panic!("{e}: {other:?}"),
    };
    right(at(&over("e^(-t^2)", -INF, INF)), pi.sqrt(), 11);
    right(at(&over("e^(-t^2)", 0.0, INF)), 0.5 * pi.sqrt(), 11);
    right(at(&over("e^(-t^2)", -INF, 0.0)), 0.5 * pi.sqrt(), 11);
    right(at(&over("e^(-t^2)", INF, 0.0)), -0.5 * pi.sqrt(), 11);
    right(at(&over("e^(-(t - 700)^2)", -INF, INF)), pi.sqrt(), 11);
    right(at(&over("1/(1 + t^2)", -INF, INF)), pi, 11);
    right(at(&over("t^(-1.5)", 1.0, INF)), 2.0, 7);
    right(at(&over("e^(-t)/sqrt(t)", 0.0, INF)), pi.sqrt(), 8);
    for diverges in [over("1/t", 1.0, INF), over("1", 0.0, INF), over("sin(t)", 0.0, INF)] {
        let answer = estimate(&diverges, false).unwrap().unwrap();
        assert!(matches!(answer, Verdict::CantTell(_)), "{diverges}: {answer:?}");
    }
}

#[test]
fn infinite_bounds_in_the_fixed_rule() {
    let pi = std::f64::consts::PI;
    let e = parse("integrate(e^(-t^2/4), t, a, b)").unwrap();
    assert!(matches!(e, Expr::Integrate { .. }), "no longer the fixed rule's: {e}");
    let f = compile(&e, &["a", "b"]).unwrap();
    for (a, b, exact) in [
        (0.0, INF, pi.sqrt()),
        (-INF, 0.0, pi.sqrt()),
        (-INF, INF, 2.0 * pi.sqrt()),
        (INF, -INF, -2.0 * pi.sqrt()),
    ] {
        let value = f.eval(&[a, b]);
        assert!((value - exact).abs() < 1e-7, "[{a}, {b}]: {value} for {exact}");
    }
    assert!(f.eval(&[INF, INF]).is_nan());
    assert!(f.eval(&[f64::NAN, INF]).is_nan());
    // a moving finite end keeps Leibniz's rule: d/da ∫ₐ^∞ = −f(a)
    let (_, slope) = f.eval_jvp(&[1.0, INF], &[1.0, 0.0]);
    assert!((slope + (-0.25f64).exp()).abs() < 1e-6, "{slope}");
}

#[test]
fn a_pole_as_a_bound_is_not_infinity() {
    for bound in ["1/0", "-ln(0)", "1/x"] {
        let e = parse(&format!("integrate(e^(-sqrt(t^2)), t, 0, {bound})")).unwrap();
        assert!(matches!(e, Expr::Integrate { .. }), "no longer the fixed rule's: {e}");
        let f = compile(&e, &["x"]).unwrap();
        assert!(f.eval(&[0.0]).is_nan(), "{bound}: {}", f.eval(&[0.0]));
    }
}

/// What `a = body` is: the constant's value written out, or why its definition is refused.
fn defined(body: &str) -> Result<Vec<f64>, String> {
    let written = parse(body).unwrap();
    let reached = estimate(&written, mentions(&written, Constant::I)).unwrap();
    assert!(reached.is_some(), "{body} never reaches the rule: {written}");
    let defs = [parse_definition(&format!("a = {body}")).unwrap()];
    let (defs, problems) = Definitions::resolve_each(&defs);
    if let Some(problem) = &problems[0] {
        return Err(format!("{problem:?}"));
    }
    if let Some([re, im]) = defs.complex_value("a") {
        return Ok(vec![re.to_f64(), im.to_f64()]);
    }
    match defs.constant("a") {
        Some(Expr::Num(n)) => Ok(vec![n.to_f64()]),
        other => panic!("{body}: {other:?}"),
    }
}

#[test]
fn a_defined_integral_stores_the_adaptive_value() {
    let half_root_pi = std::f64::consts::PI.sqrt() / 2.0;
    let real = defined("integrate(e^(-t^2), t, 0, 1000)").unwrap();
    assert!((real[0] - half_root_pi).abs() < 1e-12, "{real:?}");
    let complex = defined("integrate(e^(-t^2), t, 0, 1000) + i").unwrap();
    assert!((complex[0] - half_root_pi).abs() < 1e-12 && complex[1] == 1.0, "{complex:?}");
    // about five digits known: the best value is kept
    let root = defined("integrate(1/sqrt(sqrt((t - 0.3)^2)), t, 0, 1)").unwrap();
    let exact = 2.0 * (0.3f64.sqrt() + 0.7f64.sqrt());
    assert!((root[0] - exact).abs() < 1e-4, "{root:?}");
    assert_eq!(defined("integrate(t*max(t, -t + floor(t - t + 0.5)), t, -1, 1)"), Ok(vec![0.0]));
}

#[test]
fn a_defined_integral_that_cant_tell_stores_nothing() {
    for (body, why) in [
        ("integrate(1/sqrt(t^2 + t - t), t, -1, 2)", "doesn't settle"),
        ("floor(integrate(sqrt(t^2), t, -1, 1))", "can't tell: "),
        ("integrate(cos(t^2), t, 0, 1000)", "too much work"),
    ] {
        let problem = defined(body).expect_err(body);
        assert!(problem.contains("can't tell: ") && problem.contains(why), "{body}: {problem}");
    }
}

#[test]
fn slow_tails_are_summed_between_their_zeros() {
    let pi = std::f64::consts::PI;
    let at = |f: &str, lo: f64, hi: f64| match estimate(&over(f, lo, hi), false).unwrap().unwrap() {
        Verdict::Found(found) => found.value,
        other => panic!("{f}: {other:?}"),
    };
    // the Fresnel integral's tail, ∫₀^∞ sin t/√t = √(π/2)
    right(at("sin(t)/sqrt(t)", 0.0, INF), (pi / 2.0).sqrt(), 8);
    right(at("sin(-t)/sqrt(-t)", -INF, 0.0), (pi / 2.0).sqrt(), 8);
    // (the integrand is even: the whole line is twice the half)
    right(at("t*sin(t)/(1 + t^2)", -INF, INF), pi / std::f64::consts::E, 8);
    // no closed form to compare: two starts of one tail differ by what lies between
    for f in ["sin(t)/(t + sqrt(t))", "cos(t)/ln(t + 2)"] {
        let (whole, rest) = (at(f, 0.0, INF), at(f, 10.0, INF));
        let between = at(f, 0.0, 10.0);
        let off = (whole.value.re - rest.value.re - between.value.re).abs();
        assert!(off <= whole.error + rest.error + between.error, "{f}: {off}, {whole:?}, {rest:?}");
        assert!(whole.error < 1e-6, "{f}: {whole:?}");
    }
    // what doesn't fall to 0 has no value
    for f in ["sin(t)*(1 + 1/(1 + t))", "sin(t)*(0.001 + 1/(1 + t))", "sqrt(sin(t)^2)/(1 + t)"] {
        let answer = estimate(&over(f, 0.0, INF), false).unwrap().unwrap();
        assert!(matches!(answer, Verdict::CantTell(_)), "{f}: {answer:?}");
    }
}

#[test]
fn a_constant_has_work_left_for_its_slow_tail() {
    // the rule alone uses up a constant's work before it can fail
    let found = defined("integrate(cos(t)/ln(t + 1 + 1), t, 0, inf)").unwrap();
    assert!((found[0] - 0.375_192_687_848).abs() < 1e-9, "{found:?}");
}
