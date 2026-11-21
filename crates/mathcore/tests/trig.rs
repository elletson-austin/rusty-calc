//! The rest of the trig family: asec, acsc, acot, sech, csch, coth, asech, acsch, acoth.
//! (sin … atanh and sec, csc, cot are tested with the other functions.)

mod common;

use std::f64::consts::{FRAC_PI_2, FRAC_PI_3, FRAC_PI_4, FRAC_PI_6, PI};

use common::{assert_close, p};
use mathcore::{compile, diff};
use proptest::prelude::*;

const TOL: f64 = 1e-14;

fn eval(text: &str, x: f64) -> f64 {
    compile(&p(text), &["x"]).unwrap_or_else(|e| panic!("{text}: {e}")).eval(&[x])
}

#[test]
fn known_values() {
    let sqrt2 = 2f64.sqrt();
    let sqrt3 = 3f64.sqrt();
    for (f, x, expected) in [
        ("asec(x)", 2.0, FRAC_PI_3),
        ("asec(x)", -2.0, PI - FRAC_PI_3),
        ("acsc(x)", 2.0, FRAC_PI_6),
        ("acsc(x)", -2.0, -FRAC_PI_6),
        ("acot(x)", 1.0, FRAC_PI_4),
        ("acot(x)", -1.0, 3.0 * FRAC_PI_4),
        ("acot(x)", 0.0, FRAC_PI_2),
        ("sech(x)", 0.0, 1.0),
        ("csch(x)", 1.0, 0.850_918_128_239_321_6),
        ("coth(x)", 1.0, 1.313_035_285_499_331_3),
        ("asech(x)", 0.5, (2.0 + sqrt3).ln()),
        ("asech(x)", 1.0, 0.0),
        ("acsch(x)", 1.0, (1.0 + sqrt2).ln()),
        ("acoth(x)", 2.0, 3f64.ln() / 2.0),
    ] {
        assert_close(eval(f, x), expected, TOL, TOL);
    }
}

#[test]
fn outside_the_domain_is_undefined() {
    for (f, x) in
        [("asec(x)", 0.5), ("acsc(x)", -0.5), ("asech(x)", 2.0), ("asech(x)", -0.5), ("acoth(x)", 0.5)]
    {
        assert!(eval(f, x).is_nan(), "{f} at {x}");
    }
    for (f, x) in [("csch(x)", 0.0), ("coth(x)", 0.0), ("acsch(x)", 0.0)] {
        assert!(eval(f, x).is_infinite(), "{f} at {x}: a pole");
    }
}

#[test]
fn acot_is_continuous_through_zero() {
    // the (0, π) convention: no jump at 0, unlike atan(1/x)
    assert!((eval("acot(x)", 1e-9) - eval("acot(x)", -1e-9)).abs() < 1e-8);
}

#[test]
fn longer_names_win_over_shorter_ones() {
    // asech is not asec*h, coth is not cot*h
    for (text, same_as) in [("asech(x)", "asech(x)"), ("coth(x)", "coth(x)"), ("acot(x)", "acot(x)")] {
        assert_eq!(p(text).to_string(), same_as);
    }
    assert_eq!(p("x*acot(x)").to_string(), "x*acot(x)");
}

#[test]
fn derivatives() {
    let d = |text: &str| diff(&p(text), "x").unwrap().to_string();
    assert_eq!(d("coth(x)"), "-csch(x)^2");
    assert_eq!(d("sech(x)"), "-(sech(x)*tanh(x))");
    assert_eq!(d("acot(x)"), "-(1/(1 + x^2))");
}

/// a number at least `gap` away from [lo, hi], on either side
fn outside(lo: f64, hi: f64, gap: f64) -> impl Strategy<Value = f64> {
    prop_oneof![(hi + gap)..(hi + 50.0), (lo - 50.0)..(lo - gap)]
}

proptest! {
    /// Each inverse undoes its function, where the inverse is defined.
    #[test]
    fn inverses_undo(x in outside(-1.0, 1.0, 1e-3), small in 1e-3f64..0.999) {
        assert_close(eval("sec(asec(x))", x), x, 1e-12, 0.0);
        assert_close(eval("csc(acsc(x))", x), x, 1e-12, 0.0);
        assert_close(eval("cot(acot(x))", x), x, 1e-12, 0.0);
        assert_close(eval("coth(acoth(x))", x), x, 1e-12, 0.0);
        assert_close(eval("csch(acsch(x))", x), x, 1e-12, 0.0);
        assert_close(eval("sech(asech(x))", small), small, 1e-12, 0.0);
    }

    /// The reciprocal hyperbolic identities.
    #[test]
    fn hyperbolic_identities(x in -20.0f64..20.0) {
        prop_assume!(x.abs() > 1e-3);
        assert_close(eval("tanh(x)^2 + sech(x)^2", x), 1.0, 1e-12, 1e-12);
        assert_close(eval("coth(x)^2 - csch(x)^2", x), 1.0, 1e-9, 1e-9);
    }
}
