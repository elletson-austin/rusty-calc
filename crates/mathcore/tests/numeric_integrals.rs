//! Numeric integrals that know their error (analysis.md): `estimate`, and infinite bounds in
//! both rules.

use mathcore::{
    Definitions, Estimate, Expr, IntegralStop, Number, Var, Verdict, compile, estimate, parse,
    parse_definition,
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
    right(found("integrate(t, t, 0, integrate(abs(t), t, -1, 1))"), 0.5, 11);
    right(found("integrate(integrate(abs(s - t), s, 0, 1), t, 0, 1)"), 1.0 / 3.0, 9);
    // 0 everywhere for some of the outer variables' values, which is no failure inside
    right(found("integrate(integrate(integrate(abs(s*t*u), s, 0, 1), t, 0, 1), u, 0, 1)"), 0.125, 9);
}

#[test]
fn cancelling_digits_are_lost_and_said_to_be() {
    let base = "integrate(e^(-t^2), t, 0, 1)";
    let big = found(&format!("10^15*{base} - 10^15*{base} + 1"));
    assert!(big.error > 0.1, "{big:?}");
    // cancellation inside the integrand
    let inside = found("integrate(abs(t + 10^12) - 10^12, t, 0, 1)");
    assert!(inside.error > 1e-5, "{inside:?}");
    right(inside, 0.5, 2);
}

#[test]
fn a_condition_nearer_than_the_error_is_undecided() {
    // ∫₋₁¹ |t| is 1, to within its error: which side of 1 isn't known
    let base = "integrate(abs(t), t, -1, 1)";
    assert_eq!(stop(&format!("{{{base} < 1: 2, 3}}")), IntegralStop::Undecided);
    right(found(&format!("{{{base} < 2: 2, 3}}")), 2.0, 12);
}

#[test]
fn an_integral_that_does_not_settle_stops_the_whole_value() {
    assert!(
        matches!(stop("integrate(abs(1/t), t, -1, 1)"), IntegralStop::NotSettling(at) if at.abs() < 1e-6)
    );
    assert!(matches!(stop("2 + 0*integrate(abs(1/t), t, -1, 1)"), IntegralStop::NotSettling(_)));
    assert!(matches!(
        stop("integrate(integrate(abs(1/s), s, -t, t), t, 1, 2)"),
        IntegralStop::NotSettling(_)
    ));
    assert!(matches!(stop("integrate(sqrt(t)*abs(t), t, -1, 1)"), IntegralStop::Undefined(_)));
    assert_eq!(stop("integrate({t < 2: 0, 1}, t, 0, 1)"), IntegralStop::AllZero);
    assert_eq!(stop("integrate(sin(1000000000*abs(t)), t, 0, 1)"), IntegralStop::TooCostly);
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
    let f = compile(&parse("integrate(e^(-t^2/4), t, a, b)").unwrap(), &["a", "b"]).unwrap();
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
        let f = compile(&parse(&format!("integrate(abs(e^(-t)), t, 0, {bound})")).unwrap(), &["x"]).unwrap();
        assert!(f.eval(&[0.0]).is_nan(), "{bound}: {}", f.eval(&[0.0]));
    }
}

/// What `a = body` is: the constant's value written out, or why its definition is refused.
fn defined(body: &str) -> Result<Vec<f64>, String> {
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
    let root = defined("integrate(1/sqrt(abs(t - 0.3)), t, 0, 1)").unwrap();
    let exact = 2.0 * (0.3f64.sqrt() + 0.7f64.sqrt());
    assert!((root[0] - exact).abs() < 1e-4, "{root:?}");
    assert_eq!(defined("integrate(t*abs(t), t, -1, 1)"), Ok(vec![0.0]));
}

#[test]
fn a_defined_integral_that_cant_tell_stores_nothing() {
    for (body, why) in [
        ("integrate(abs(1/t), t, -1, 2)", "doesn't settle"),
        ("floor(integrate(abs(t), t, -1, 1))", "can't tell: "),
        ("integrate(cos(t^2), t, 0, 1000)", "too much work"),
    ] {
        let problem = defined(body).expect_err(body);
        assert!(problem.contains("can't tell: ") && problem.contains(why), "{body}: {problem}");
    }
}
