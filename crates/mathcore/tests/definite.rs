//! Definite integrals across singularities and jumps, and to ±inf
//! (docs/design/cas/c3-integration.md).

mod common;

use common::{assert_close, p};
use mathcore::{Compiled, Constant, Expr, Proof, Verdict, antiderivative, compile, definite, parse};

#[test]
fn nothing_is_substituted_where_its_derivative_is_zero() {
    // u = floor(t), sign(t), |t| + t or t·floor(t) divided by 0: "0.5*floor(t)^2/0"
    for f in ["floor(t)", "ceil(t)", "sign(t)", "floor(t^2)", "abs(t) + t", "t*floor(t)*cos(t*floor(t))"] {
        if let Ok(found) = antiderivative(&p(f), "t") {
            assert!(!found.result.to_string().contains("/0"), "∫ {f} = {}", found.result);
        }
    }
    let message = parse("integrate(floor(t), t)").unwrap_err().message;
    assert!(message.starts_with("no antiderivative found"), "{message}");
}

#[test]
fn an_antiderivative_with_a_step_is_never_subtracted_at_the_ends() {
    // t·ln(floor t) jumps at 2: F(3) − F(1) would be 3 ln 3 for ln 2
    let found = parse("integrate(ln(floor(t)), t, 1, 3)").unwrap().to_string();
    assert_ne!(found, "3*ln(3)");
}

/// ∫ f dt from a to b by the tanh-sinh rule: for an f smooth between them, however it
/// grows at the ends. Shares no code with the exact integral.
fn tanh_sinh(f: &Compiled, a: f64, b: f64) -> f64 {
    let step = 1.0 / 128.0;
    let mut sum = 0.0;
    for k in -640..=640 {
        let s = f64::from(k) * step;
        let u = std::f64::consts::FRAC_PI_2 * s.sinh();
        let weight = std::f64::consts::FRAC_PI_2 * s.cosh() / u.cosh().powi(2);
        // the point, measured from the end it's near
        let from_end = (b - a) / (1.0 + (2.0 * u.abs()).exp());
        let x = if u < 0.0 { a + from_end } else { b - from_end };
        if x != a && x != b {
            sum += weight * f.eval(&[x]);
        }
    }
    sum * step * (b - a) / 2.0
}

/// The exact value of `integrate(f, t, a, b)`, checked against `tanh_sinh` on each of the
/// pieces between `points` (a, b and every point where f isn't smooth).
fn exact(f: &str, points: &[f64], bounds: (&str, &str)) -> String {
    let found = definite(&p(f), "t", &p(bounds.0), &p(bounds.1));
    let value = found.clone().into_found().unwrap_or_else(|| panic!("∫ {f}: {found:?}"));
    let compiled = compile(&p(f), &["t"]).unwrap();
    let numeric: f64 = points.windows(2).map(|w| tanh_sinh(&compiled, w[0], w[1])).sum();
    assert_close(compile(&value, &[]).unwrap().eval(&[]), numeric, 1e-6, 1e-6);
    value.to_string()
}

fn diverges(f: &str, lo: &str, hi: &str) -> bool {
    matches!(definite(&p(f), "t", &p(lo), &p(hi)), Verdict::None(Proof::Diverges))
}

fn undecided(f: &str, lo: &str, hi: &str) -> bool {
    matches!(definite(&p(f), "t", &p(lo), &p(hi)), Verdict::CantTell(_))
}

#[test]
fn split_where_the_integrand_is_singular() {
    for (f, lo, hi) in [
        ("1/t", "-1", "1"),
        ("1/t^2", "-1", "1"),
        ("1/(t - 1)^2", "0", "2"),
        ("1/(t^2 - 2)", "0", "2"),
        ("tan(t)", "0", "2"),
        ("1/t", "1", "-2"),
        ("1/(e^t - 1)", "-1", "1"),
    ] {
        assert!(diverges(f, lo, hi), "∫ {f} from {lo} to {hi}");
    }
    assert_eq!(exact("1/sqrt(abs(t))", &[-1.0, 0.0, 1.0], ("-1", "1")), "4");
    assert_eq!(exact("1/sqrt(abs(t))", &[1.0, 0.0, -1.0], ("1", "-1")), "-4");
    let _ = exact("1/cbrt(t)", &[-1.0, 0.0, 8.0], ("-1", "8"));
    assert_eq!(exact("ln(abs(t))", &[-1.0, 0.0, 1.0], ("-1", "1")), "-2");
    let root = std::f64::consts::PI;
    let _ = exact("1/sqrt(abs(t - pi))", &[0.0, root, 4.0], ("0", "4"));
}

#[test]
fn an_antiderivative_that_jumps_is_read_on_each_side() {
    // atan(tan(t/2)·…) jumps at π and 3π where f is continuous
    let pi = std::f64::consts::PI;
    let _ = exact("1/(2 + cos(t))", &[0.0, 7.0], ("0", "7"));
    let _ = exact("1/(2 + cos(t))", &[0.0, 12.0], ("0", "12"));
    let _ = exact("1/(5 + 4*sin(t))", &[0.0, 7.0], ("0", "7"));
    assert_eq!(exact("1/(2 + cos(t))", &[0.0, 2.0 * pi], ("0", "2pi")), "2*pi*sqrt(3)/3");
}

#[test]
fn split_where_a_step_or_an_absolute_value_changes() {
    assert_eq!(exact("abs(t)", &[-1.0, 0.0, 2.0], ("-1", "2")), "2.5");
    assert_eq!(exact("floor(t)", &[0.0, 1.0, 2.0], ("0", "2")), "1");
    assert_eq!(exact("ceil(t)", &[0.0, 1.0, 2.0], ("0", "2")), "3");
    assert_eq!(exact("sign(t)", &[-1.0, 0.0, 2.0], ("-1", "2")), "1");
    assert_eq!(exact("t*floor(t)", &[-2.0, -1.0, 0.0, 1.0, 1.5], ("-2", "1.5")), "4.125");
    assert_eq!(exact("abs(t^2 - 1)", &[0.0, 1.0, 2.0], ("0", "2")), "2");
    let pi = std::f64::consts::PI;
    assert_eq!(exact("abs(sin(t))", &[0.0, pi, 2.0 * pi], ("0", "2pi")), "4");
    let roots = [0.0, 1.0, 2.0_f64.sqrt(), 3.0_f64.sqrt(), 2.0];
    let _ = exact("floor(t^2)", &roots, ("0", "2"));
    let _ = exact("ln(floor(t))", &[1.0, 2.0, 3.0], ("1", "3"));
    let _ = exact("abs(floor(t) - 1)", &[0.0, 1.0, 2.0, 3.0], ("0", "3"));
}

#[test]
fn what_is_not_shown_stays_undecided() {
    for (f, lo, hi) in [
        // no value left of 0: not an integral, so not a divergent one
        ("ln(t)", "-1", "1"),
        ("1/(t*sqrt(t))", "-1", "1"),
        // more jumps than are listed, and points that depend on a letter
        ("floor(t)", "0", "1000"),
        ("1/(t - a)", "0", "1"),
        // two letters: F(b) − F(a) by cases is a difference of two
        ("abs(t)", "b", "a"),
        // a pole at a root of a quintic isn't found, and nothing is claimed
        ("1/(t^5 + t - 1)", "0", "1"),
    ] {
        assert!(undecided(f, lo, hi), "∫ {f} from {lo} to {hi}");
    }
}

#[test]
fn a_guard_of_the_integrand_is_not_put_into_an_end() {
    // t/t is 1 where t ≠ 0: F's guard can't be read at 0, F can
    assert_eq!(exact("t/t", &[0.0, 1.0], ("0", "1")), "1");
    assert_eq!(exact("t/abs(t)", &[-1.0, 0.0, 5.0], ("-1", "5")), "4");
}

// ---- infinite bounds ---------------------------------------------------------------

/// ∫ f from a to ∞ by `tanh_sinh`'s points, the range mapped onto (0, 1) by t = a +
/// w/(1 − w). Where f has decayed to 0 the term is 0 whatever the map's slope.
fn to_infinity(f: &dyn Fn(f64) -> f64, a: f64) -> f64 {
    let step = 1.0 / 128.0;
    let mut sum = 0.0;
    for k in -640..=640 {
        let s = f64::from(k) * step;
        let v = std::f64::consts::FRAC_PI_2 * s.sinh();
        let weight = std::f64::consts::FRAC_PI_2 * s.cosh() / v.cosh().powi(2);
        // w, and 1 − w kept to full precision
        let short = 1.0 / (1.0 + (2.0 * v.abs()).exp());
        let (w, left) = if v < 0.0 { (short, 1.0 - short) } else { (1.0 - short, short) };
        let term = weight * 0.5 / (left * left) * f(a + w / left);
        if term.is_finite() {
            sum += term;
        }
    }
    sum * step
}

/// The exact value of an integral to ±inf, checked against `to_infinity`.
fn to_inf(f: &str, lo: &str, hi: &str) -> String {
    let found = definite(&p(f), "t", &bound(lo), &bound(hi));
    let value = found.clone().into_found().unwrap_or_else(|| panic!("∫ {f}: {found:?}"));
    let compiled = compile(&p(f), &["t"]).unwrap();
    let at = |b: &str| compile(&p(b), &[]).unwrap().eval(&[]);
    let forward = |t: f64| compiled.eval(&[t]);
    let mirrored = |t: f64| compiled.eval(&[-t]);
    let numeric = match (lo, hi) {
        // split at 0, where e^(−|t|) has its kink
        ("-inf", "inf") => to_infinity(&forward, 0.0) + to_infinity(&mirrored, 0.0),
        (a, "inf") => to_infinity(&forward, at(a)),
        ("-inf", b) => to_infinity(&mirrored, -at(b)),
        _ => panic!("no infinite bound"),
    };
    assert_close(compile(&value, &[]).unwrap().eval(&[]), numeric, 1e-7, 1e-7);
    value.to_string()
}

/// A bound as `integrate` reads it: `inf` is read nowhere else.
fn bound(text: &str) -> Expr {
    match text {
        "inf" => Expr::Const(Constant::Inf),
        "-inf" => Expr::negate(Expr::Const(Constant::Inf)),
        number => p(number),
    }
}

#[test]
fn integrals_to_infinity() {
    for (f, lo, hi, value) in [
        ("1/t^2", "1", "inf", "1"),
        ("e^(-t)", "0", "inf", "1"),
        ("1/(1 + t^2)", "-inf", "inf", "pi"),
        ("e^(-t^2)", "0", "inf", "sqrt(pi)/2"),
        ("e^(-t^2)", "-inf", "inf", "sqrt(pi)"),
        ("t*e^(-t)", "0", "inf", "1"),
        ("t^2*e^(-t)", "0", "inf", "2"),
        ("e^(-t)*sin(t)", "0", "inf", "0.5"),
        ("2^(-t)", "0", "inf", "1/ln(2)"),
        ("e^t", "-inf", "0", "1"),
        ("e^(-abs(t))", "-inf", "inf", "2"),
        ("1/(t*(t + 1))", "1", "inf", "ln(2)"),
        ("1/(e^t + 1)", "0", "inf", "ln(2)"),
        ("1/(1 + t^3)", "0", "inf", "2*pi*sqrt(3)/9"),
        ("ln(t)/t^2", "1", "inf", "1"),
        ("sech(t)^2", "-inf", "inf", "2"),
        ("1/t^2", "-inf", "-1", "1"),
    ] {
        assert_eq!(to_inf(f, lo, hi), value, "∫ {f} from {lo} to {hi}");
    }
    for (f, lo, hi) in [
        ("1/(t^2 + 3t + 1)", "0", "inf"),
        ("e^(-(t - 1)^2/2)", "-inf", "inf"),
        ("3e^(-2t^2 + t)", "-inf", "inf"),
        ("e^(-t^2 + 2t)", "1", "inf"),
        ("atan(t)/t^2", "1", "inf"),
        ("cos(t)*e^(-t)", "-1", "inf"),
        ("1/(1 + t^2)^2", "-inf", "inf"),
    ] {
        let _ = to_inf(f, lo, hi);
    }
    // the ends the other way round, and an end improper on both counts
    assert_eq!(definite(&p("1/t^2"), "t", &bound("inf"), &p("1")).into_found(), Some(p("-1")));
    let root = parse("integrate(1/(sqrt(t)*(1 + t)), t, 0, inf)").unwrap();
    assert_eq!(root.to_string(), "pi");
}

#[test]
fn divergent_to_infinity() {
    for (f, lo, hi) in [
        ("1/t", "1", "inf"),
        ("cos(t)", "0", "inf"),
        ("sin(t)", "-inf", "0"),
        ("sin(t)^2", "0", "inf"),
        ("t*sin(t)", "0", "inf"),
        ("e^t", "0", "inf"),
        ("t/(1 + t^2)", "-inf", "inf"),
        ("1/sqrt(t)", "0", "inf"),
        ("1/t^2", "-inf", "inf"),
        ("1/(t^2 - 1)", "0", "inf"),
        ("1/(t*ln(t))", "2", "inf"),
        ("1/sqrt(1 + t^2)", "0", "inf"),
    ] {
        let found = definite(&p(f), "t", &bound(lo), &bound(hi));
        assert!(matches!(found, Verdict::None(Proof::Diverges)), "∫ {f} from {lo} to {hi}: {found:?}");
    }
}

#[test]
fn what_is_not_known_to_infinity_stays_the_integral() {
    for text in [
        "integrate(sin(t)/t, t, 1, inf)",
        "integrate(ln(t)*e^(-t), t, 0, inf)",
        "integrate(floor(t), t, 0, inf)",
        "integrate(e^(-a*t), t, 0, inf)",
        "integrate(e^(-t^3), t, -inf, inf)",
        "integrate(1/t^2, t, inf, inf)",
    ] {
        let found = parse(text).unwrap();
        assert!(matches!(found, Expr::Integrate { .. }), "{text} = {found}");
        // printed, it reads back
        assert_eq!(parse(&found.to_string()).unwrap(), found, "{text}");
    }
}

#[test]
fn inf_is_only_a_bound() {
    for text in [
        "inf",
        "-inf",
        "inf + 1",
        "x*inf",
        "sin(inf)",
        "integrate(inf, t, 0, 1)",
        "integrate(inf*t, t)",
        "integrate(t, inf, 0, 1)",
        "integrate(t, t, 0, inf + 1)",
        "integrate(t, t, 0, 2inf)",
        "infinity",
    ] {
        let message = parse(text).expect_err(text).message;
        assert!(message.starts_with("inf is only a bound"), "{text}: {message}");
    }
    assert!(parse("∞").is_err());
    // the boundary term of d/dx ∫ₓ^∞ never puts inf into f
    let found = parse("diff(integrate(e^(-t^3), t, x, inf), x)").unwrap();
    let derivative = compile(&found, &["x"]);
    assert!(derivative.is_ok(), "{found}: {derivative:?}");
}

#[test]
fn a_guard_without_the_variable_stays() {
    // F = e^(at)/a holds only where a ≠ 0, so at a = 0 it says nothing: the integral stays
    let found = parse("integrate(e^(a*t), t, 0, 1)").unwrap();
    assert!(matches!(found, Expr::Integrate { .. }), "{found}");
}

#[test]
fn a_pole_of_a_periodic_family_far_from_zero_is_found() {
    // 32π = 100.53…: the members are sifted in blocks of n
    for line in ["integrate(1/sin(t), t, 100, 101)", "integrate(1/sin(t), t, -101, -100)"] {
        assert_eq!(parse(line).unwrap_err().message, "the integral diverges", "{line}");
    }
    let found = parse("integrate(1/sin(t), t, 101, 102)").unwrap();
    assert!(!matches!(found, Expr::Integrate { .. }), "{found}");
}

#[test]
fn no_value_on_a_whole_part_is_no_integral() {
    // floor(t) = 0 on [0, 1) and it divides: no integral, whatever 1/cos(3t)'s poles do
    let cases = [
        ("1/(cos(3*t)*floor(t))", "-2", "2"),
        ("1/floor(t)", "-1", "2"),
        ("floor(t)^(-2)/(t - 3)", "0", "4"),
        ("ln(t)", "-1", "1"),
        ("sqrt(t)", "-2", "-1"),
    ];
    for (f, lo, hi) in cases {
        let found = definite(&p(f), "t", &p(lo), &p(hi));
        let Verdict::CantTell(why) = &found else { panic!("∫ {f}: {found:?}") };
        assert!(why.to_string().starts_with("the integrand has no value on a whole part"), "∫ {f}: {why}");
    }
    // a pole beside a value everywhere else still diverges
    assert!(diverges("1/floor(t)^2 + 1/(t - 2)", "1", "3"));
}

#[test]
fn dirichlet_and_fresnel_integrals() {
    let said = |text: &str| parse(text).unwrap().to_string();
    for (text, value) in [
        ("integrate(sin(t)/t, t, 0, inf)", "pi/2"),
        ("integrate(sin(3t)/t, t, -inf, inf)", "pi"),
        ("integrate(sin(-t/2)/t, t, 0, inf)", "-pi/2"),
        ("integrate(sin(pi*t)/t, t, inf, 0)", "-pi/2"),
        ("integrate(b*sin(t)/t, t, 0, inf)", "pi*b/2"),
        ("integrate(sin(t^2), t, 0, inf)", "sqrt(pi/8)"),
        ("integrate(sin(-2t^2), t, -inf, 0)", "-sqrt(pi/16)"),
        ("integrate(cos(-pi*t^2/2), t, 0, inf)", "0.5"),
        ("integrate(sin(t)/t + cos(t^2), t, 0, inf)", "pi/2 + sqrt(pi/8)"),
    ] {
        assert_eq!(said(text), value, "{text}");
    }
    // the sign of a letter, a start away from 0, a shift, and what's asked of a letter or t
    for text in [
        "integrate(sin(a*t)/t, t, 0, inf)",
        "integrate(sin(t)/t, t, 1, inf)",
        "integrate(cos(t)/t, t, 0, inf)",
        "integrate(sin(t^2 + 1), t, 0, inf)",
        "integrate(sin(t)/t^2, t, 0, inf)",
        "integrate((b*sin(t))/(b*t), t, 0, inf)",
        "integrate(sin(t)/t + ln(t) - ln(t), t, -inf, inf)",
    ] {
        assert!(matches!(parse(text).unwrap(), Expr::Integrate { .. }), "{text} = {}", said(text));
    }
    // against a quadrature of the start and the tail's first terms by parts
    let near = |f: &str, x: f64| tanh_sinh(&compile(&p(f), &["t"]).unwrap(), 0.0, x);
    let x: f64 = 40.0;
    let dirichlet = near("sin(2t)/t", x) + (2.0 * x).cos() / (2.0 * x) + (2.0 * x).sin() / (4.0 * x * x);
    assert_close(dirichlet, std::f64::consts::FRAC_PI_2, 1e-4, 1e-4);
    let fresnel = near("sin(t^2)", 12.0) + (144.0_f64).cos() / 24.0 + (144.0_f64).sin() / (4.0 * 1728.0);
    assert_close(fresnel, (std::f64::consts::PI / 8.0).sqrt(), 1e-4, 1e-4);
}

#[test]
fn a_constant_with_no_real_value_is_said() {
    for (f, part) in [
        ("ln(cos(4)) + t", "ln(cos(4))"),
        ("t*sqrt(cos(4))", "sqrt(cos(4))"),
        ("t + asin(2)", "asin(2)"),
        ("t*(-8)^(1/3)", "(-8)^(1/3)"),
        ("t + ln(cos(4))^2", "ln(cos(4))"),
        ("t + 1/ln(-2)", "ln(-2)"),
        ("0*ln(-1) + t", "ln(-1)"),
        // simplify makes the argument exactly 0 (round 35, I3)
        ("t + ln(sin(1)^2 + cos(1)^2 - 1)", "ln(sin(1)^2 + cos(1)^2 - 1)"),
    ] {
        let said = format!("the integrand has no real value: {part} has none");
        for line in [format!("integrate({f}, t, 1, 3)"), format!("integrate({f}, t)")] {
            assert_eq!(parse(&line).unwrap_err().message, said, "{line}");
        }
    }
    // an undecided sign is as it was, and cbrt has a value below 0
    for line in ["integrate(t*cbrt(-8), t, 1, 3)", "integrate(t*ln(3 - e^(ln(3))), t, 1, 3)"] {
        assert!(parse(line).is_ok(), "{line}: {:?}", parse(line));
    }
}

#[test]
fn split_points_are_looked_for_only_where_they_can_be() {
    // cos(atan t) is never 0, and both are written out (1/√(t² + 1), t): nothing to undo
    for (f, lo, hi, value) in
        [("abs(cos(atan(t)))", "1", "3", "-asinh(1) + asinh(3)"), ("abs(t)*2*t*tan(atan(t))", "1", "3", "40")]
    {
        assert_eq!(parse(&format!("integrate({f}, t, {lo}, {hi})")).unwrap().to_string(), value, "{f}");
    }
    // families that n moves by whole periods are one point each
    let found = parse("integrate(abs(t - tan(atan(5))), t, 4, 7)").unwrap();
    let value = compile(&found, &[]).unwrap().eval(&[]);
    assert_close(value, 2.5, 1e-9, 1e-9);
}

#[test]
fn textbook_values_to_infinity() {
    let said = |text: &str| parse(text).unwrap().to_string();
    for (text, value) in [
        ("integrate(sin(2t)^2/t^2, t, 0, inf)", "pi"),
        ("integrate(sin(-pi*t)^2/(3t^2), t, -inf, inf)", "pi^2/3"),
        ("integrate(cos(2t)/(t^2 + 4), t, 0, inf)", "pi/(4*e^4)"),
        ("integrate(cos(t)/(2t^2 + 8), t, -inf, inf)", "pi/(4*e^2)"),
        ("integrate(cos(t)/(t^2 + pi^2), t, -inf, inf)", "e^(-pi)"),
        ("integrate(t*sin(-3t)/(t^2 + 1), t, 0, inf)", "-pi/(2*e^3)"),
        ("integrate(sin(t)/(t^2 + 1), t, -inf, inf)", "0"),
        ("integrate(t*cos(t)/(t^2 + 1), t, inf, -inf)", "0"),
        ("integrate(e^(-t^2)*cos(2t), t, 0, inf)", "sqrt(pi)/(2*e)"),
        ("integrate(e^(-3t^2)*sin(t), t, -inf, inf)", "0"),
        ("integrate(sqrt(t)*e^(-t), t, 0, inf)", "gamma(1.5)"),
        ("integrate(e^(-2t)/sqrt(t), t, 0, inf)", "sqrt(2)*gamma(0.5)/2"),
        ("integrate(t^(-1/3)*e^(-pi*t), t, 0, inf)", "gamma(2/3)*pi^(-2/3)"),
        ("integrate(t^2*e^(-t), t, 0, inf)", "2"),
        ("integrate(sin(t^2 + t + 1), t, -inf, inf)", "sin(pi/4 + 0.75)*sqrt(pi)"),
        ("integrate(sin(t)^2/t^2 + cos(t)/(t^2 + 1), t, 0, inf)", "pi/2 + pi/(2*e)"),
        ("integrate(e^(-t)*sin(t)*cos(t), t, 0, inf)", "0.2"),
        ("integrate(e^(-2t)*sin(t)^3*cos(t)^2, t, 0, inf)", "54/1885"),
    ] {
        assert_eq!(said(text), value, "{text}");
    }
    // a letter's sign, an odd one on half the line, a divisor that can be 0, a cancelled part
    for text in [
        "integrate(cos(a*t)/(t^2 + 1), t, 0, inf)",
        "integrate(cos(t)/(t^2 + a^2), t, 0, inf)",
        "integrate(sin(t)/(t^2 + 1), t, 0, inf)",
        "integrate(t*cos(t)/(t^2 + 1), t, 0, inf)",
        "integrate(cos(t)/(t^2 - 1), t, 0, inf)",
        "integrate(sin(t^2 + t), t, 0, inf)",
        "integrate(sqrt(t)*e^(-t), t, -inf, inf)",
        "integrate(cos(t)/(t^2 + 1) + ln(t) - ln(t), t, -inf, inf)",
    ] {
        assert!(matches!(parse(text).unwrap(), Expr::Integrate { .. }), "{text} = {}", said(text));
    }
}

#[test]
fn a_wave_that_grows_has_no_limit() {
    for f in ["e^t*sin(t)*cos(t)", "e^t*(sin(t) + cos(t))", "sin(t) + cos(t)", "t*sin(2t)"] {
        let found = definite(&p(f), "t", &p("0"), &bound("inf"));
        assert!(matches!(found, Verdict::None(Proof::Diverges)), "{f}: {found:?}");
    }
    // two frequencies aren't read
    assert!(matches!(definite(&p("sin(t) + cos(2t)"), "t", &p("0"), &bound("inf")), Verdict::CantTell(_)));
}

/// Round 35, I2: twenty levels of a floor, each a periodic family of asin roots, took 1.3 s
/// to leave unanswered (each block of n enclosed the asin again). With trig of inverse trig
/// written out it has an answer; the number is a midpoint sum's, with 2,000,000 points.
#[test]
fn a_floor_of_many_periodic_levels_is_exact() {
    let f = "floor((sin(t) - atan(pi))*abs(exp(pi)))";
    let Verdict::Found(found) = definite(&p(f), "t", &p("0"), &p("1")) else { panic!("{f}: no answer") };
    let value = compile(&found.value, &[]).unwrap().eval(&[]);
    assert!((value + 19.079438).abs() < 2e-5, "{value}");
}

/// Round 35, I3: a constant with no real value is bad input, not an integral with no answer.
#[test]
fn a_constant_outside_a_functions_domain_is_an_error() {
    for (f, named) in [
        ("atanh(3)", "atanh(3)"),
        ("atanh(1) + x", "atanh(1)"),
        ("atanh(-2)*x", "atanh(-2)"),
        ("acosh(0)*x", "acosh(0)"),
        ("tan(pi/2) + x", "tan(pi/2)"),
        ("x*sec(3*pi/2)", "sec(3*pi/2)"),
        ("cot(pi) + x", "cot(pi)"),
        ("csc(0) + x", "csc(0)"),
        ("ln(sin(1)^2 + cos(1)^2 - 1)", "ln(sin(1)^2 + cos(1)^2 - 1)"),
        ("x + ln(atanh(2) + 1)", "atanh(2)"),
    ] {
        for line in [format!("integrate({f}, x)"), format!("integrate({f}, x, 0, 1)")] {
            let message = parse(&line).unwrap_err().message;
            assert_eq!(message, format!("the integrand has no real value: {named} has none"), "{line}");
        }
    }
    // a value at the edge, or one that isn't decided, stays
    for f in ["atanh(1/2)", "acosh(1)", "sqrt(sin(1)^2 + cos(1)^2 - 1)", "tan(1) + x", "ln(sin(1))"] {
        assert!(parse(&format!("integrate({f}, x)")).is_ok(), "{f}");
    }
}
