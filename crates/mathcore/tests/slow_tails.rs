//! A slow oscillating integral to ±inf has a value only when it is proven to converge
//! (analysis.md, "Slow tails").

use mathcore::{Expr, Number, Var, Verdict, estimate, parse};
use proptest::prelude::*;

const INF: f64 = f64::INFINITY;

fn over(f: &str, lo: f64, hi: f64) -> Expr {
    // built, not parsed: parsing gives an integral the CAS can work out its closed form
    let bound = |x: f64| Box::new(Expr::Num(Number::Approx(x)));
    Expr::Integrate { f: Box::new(parse(f).unwrap()), var: Var::literal("t"), lo: bound(lo), hi: bound(hi) }
}

/// The value and error, `None` for "can't tell".
fn at(f: &str, lo: f64, hi: f64) -> Option<(f64, f64)> {
    match estimate(&over(f, lo, hi), false).unwrap().expect("has an integral") {
        Verdict::Found(found) => Some((found.value.value.re, found.value.error)),
        Verdict::CantTell(_) => None,
        Verdict::None(proof) => panic!("{f}: {proof}"),
    }
}

fn close(f: &str, lo: f64, hi: f64, exact: f64) {
    let (value, error) = at(f, lo, hi).unwrap_or_else(|| panic!("no value for {f} [{lo}, {hi}]"));
    let off = (value - exact).abs();
    assert!(off <= error + 1e-9, "{f} [{lo}, {hi}]: {value} ± {error}, not {exact}");
    assert!(error < 1e-5, "{f}: {error}");
}

/// The same integral from −inf: t turned round.
fn turned(f: &str) -> String {
    f.replace('t', "(-t)").replace("sqr(-t)", "sqrt").replace("a(-t)an", "atan").replace("cbr(-t)", "cbrt")
}

fn refused(f: &str) {
    for lo in [0.0, 1.0] {
        assert_eq!(at(f, lo, INF), None, "{f} from {lo}");
    }
}

#[test]
fn what_diverges_has_no_value() {
    for f in [
        // the level is not 0
        "sin(t)*(1e-9 + 1/t)",
        "sin(t)*(0.001 + 1/t)",
        "sin(t)*(1/1000000 - 1/t)",
        "sin(t)*(1 + 1/(1 + t))",
        "sin(t)*(sqrt(2)^2 - 1 + 1/t)",
        // g → 0 but isn't monotone, and the integral diverges
        "sin(t)*(1 + sin(t))/t",
        "sin(t)*(1 + sin(t)/2)/sqrt(t)",
        "sin(t)/(sqrt(t) + sin(t))",
        // a pole on the way: the test says nothing of it
        "sin(t)/(t - 100)",
        "sin(t)/(t - 10000)",
        // no falling lobes
        "sin(t)",
        "max(sin(t), -sin(t))/(1 + t)",
        "sin(pi*ln(t + 1))/(t + 1)",
    ] {
        refused(f);
    }
    for f in [
        "sin(t)*(1e-9 - 1/t)",
        "sin(t)*(1 - sin(t))/t",
        "sin(t)*(1 - sin(t)/2)/sqrt(-t)",
        "sin(t)/(sqrt(-t) - sin(t))",
        "sin(t)/(t + 100)",
    ] {
        assert_eq!(at(f, -INF, -1.0), None, "{f} from -inf");
        assert_eq!(at(f, -INF, 0.0), None, "{f} from -inf to 0");
    }
    assert_eq!(at("sin(t)*(1e-9 + 1/(t^2 + 1))", -INF, INF), None);
}

/// Leading terms that cancel leave no coefficient, so no sign: nothing is proven from what
/// is left over.
#[test]
fn a_cancelled_leading_term_gives_no_sign() {
    for f in [
        // g = sin(t)/t² + …, which isn't monotone
        "sin(t)*(1/t - 1/(t + sin(t)))",
        // h′'s two largest terms cancel, and what is left swings
        "cos(t)*(1/(t + 1) - 1/(t + 1) + sin(t)/t)",
    ] {
        refused(f);
    }
}

/// The sign of h′ by its leading term, where `inside` can't enclose it near infinity.
#[test]
fn a_derivative_read_by_its_leading_term() {
    for f in [
        "sin(t)*erf(t)/t",
        "sin(t)*(1 - exp(-t))/t",
        "sin(t)/(t*(1 + exp(-t)))",
        "sin(t)/t*cos(1/(t + 1))",
        "cos(t)*atan(t)/sqrt(t + 1)",
        "sin(t)*cbrt(t)/(t + 1)",
    ] {
        for lo in [0.0, 1.0] {
            assert!(at(f, lo, INF).is_some(), "{f} from {lo}");
        }
        let (there, back) = (at(f, 1.0, INF).unwrap(), at(&turned(f), -INF, -1.0));
        let back = back.unwrap_or_else(|| panic!("{f} from -inf"));
        assert!((there.0 - back.0).abs() <= there.1 + back.1, "{f}: {there:?}, {back:?}");
    }
}

#[test]
fn proven_tails_keep_their_values() {
    for f in [
        "sin(t)/(t + sqrt(t))",
        "cos(t)/ln(t + 2)",
        "sin(t^2)/(t + 1)",
        "sin(t)/sqrt(t)",
        "t*sin(t)/(1 + t^2)",
        "sin(t)/(t + cos(t)/9 + 1)",
        "sin(t)/(t^2 + 1)^(1/4)",
        "sin(t)*exp(-t/1000)",
        "(sin(t) + cos(t))/(t + 1)",
    ] {
        for lo in [0.0, 1.0] {
            assert!(at(f, lo, INF).is_some(), "{f} from {lo}");
        }
    }
    // from 0 the rule runs out of work at the endless swings near 0, proof or none
    assert!(at("sin(t + 1/t)/(t + 1)", 1.0, INF).is_some());
}

/// Values the proof gives that weren't had before, against independent ones: the Fresnel
/// integral √(π/8), Γ(4/3)·cos(π/6), and for 1/ln(ln(t + 9)) the same integral turned onto
/// the imaginary axis, where it decays like e^(−y) (worked out apart, by Simpson's rule).
#[test]
fn newly_proven_values() {
    let fresnel = (std::f64::consts::PI / 8.0).sqrt();
    close("sin(t^2)", 1.0, INF, fresnel - 0.310_268_301_723_381_1);
    let cubic = 0.892_979_511_569_249_2 * (std::f64::consts::PI / 6.0).cos();
    close("cos(t^3)", 0.0, INF, cubic);
    close("cos(t^3)", 1.0, INF, cubic - 0.931_704_440_591_544_4);
    close("sin(t)/ln(ln(t + 9))", 0.0, INF, LN_LN);
}

const LN_LN: f64 = 1.251_009_852_5;

/// Each case works out integrals to their failure: fewer than usual, unless asked for.
fn cases() -> u32 {
    let asked = ProptestConfig::default().cases;
    if asked == 256 { 32 } else { asked }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(cases()))]

    /// ∫₀^∞ sin(kt)/(t + a)ᵖ converges for p > 0 and not with a level c ≠ 0 added.
    #[test]
    fn a_level_above_0_is_never_summed(k in 1..4_i32, a in 1..9_i32, p in 1..5_i32, c in 1..1000_i32) {
        let fading = format!("sin({k}*t)/(t + {a})^({p}/4)");
        prop_assert!(at(&fading, 0.0, INF).is_some(), "{fading}");
        for sign in ["+", "-"] {
            let level = format!("sin({k}*t)*(1/(t + {a})^({p}/4) {sign} 1/{c})");
            prop_assert_eq!(at(&level, 0.0, INF), None, "{}", level);
        }
    }

    /// g = 1/(t^(p/4) + b·sin t) swings on the way down: with the sine that carries it, the
    /// lobes don't cancel, and nothing is proven.
    #[test]
    fn a_g_that_swings_is_never_summed(b in 1..5_i32, p in 1..3_i32) {
        let f = format!("sin(t)/(t^({p}/4) + sin(t)/{b} + 2)");
        prop_assert_eq!(at(&f, 0.0, INF), None, "{}", f);
    }
}

/// The index of a sum around an integral is a number where the proof is made.
#[test]
fn a_sum_of_slow_tails_is_proven_term_by_term() {
    let value = |text: &str| match estimate(&parse(text).unwrap(), false).unwrap().unwrap() {
        Verdict::Found(found) => Some(found.value.value.re),
        Verdict::CantTell(_) => None,
        Verdict::None(proof) => panic!("{text}: {proof}"),
    };
    let terms = |ks: [i32; 3]| {
        ks.map(|k| at(&format!("sin({k}*t)/(t + 1)"), 1.0, INF).unwrap().0).iter().sum::<f64>()
    };
    let sum = value("sum(integrate(sin(n*t)/(t + 1), t, 1, inf), n, 1, 3)").unwrap();
    assert!((sum - terms([1, 2, 3])).abs() < 1e-9, "{sum}");
    // one term of level 1: that one diverges
    assert_eq!(value("sum(integrate(sin(t)*(n - 2 + 1/t), t, 1, inf), n, 2, 3)"), None);
}
