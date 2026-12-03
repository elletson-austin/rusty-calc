mod common;

use common::{assert_close, p};
use mathcore::{Compiled, compile, linspace};

fn f(text: &str, inputs: &[&str]) -> Compiled {
    compile(&p(text), inputs).unwrap()
}

#[test]
fn evaluates_at_points() {
    let g = f("x^2 + 1", &["x"]);
    let values: Vec<f64> = [0.0, 1.0, 2.0].iter().map(|x| g.eval(&[*x])).collect();
    assert_eq!(values, [1.0, 2.0, 5.0]);
}

#[test]
fn constants_ignore_their_inputs() {
    assert_eq!(f("5", &["x"]).eval(&[123.0]), 5.0);
}

#[test]
fn argument_order_follows_inputs() {
    assert_eq!(f("x - y", &["x", "y"]).eval(&[5.0, 3.0]), 2.0);
    assert_eq!(f("x - y", &["y", "x"]).eval(&[5.0, 3.0]), -2.0);
}

#[test]
fn undefined_points_are_nan_not_errors() {
    let g = f("sqrt(x)", &["x"]);
    assert!(g.eval(&[-1.0]).is_nan());
    assert_eq!(g.eval(&[4.0]), 2.0);
    assert_eq!(f("1/x", &["x"]).eval(&[0.0]), f64::INFINITY);
}

#[test]
fn functions_behave_like_numpy() {
    let sign = f("sign(x)", &["x"]);
    assert_eq!([sign.eval(&[-2.0]), sign.eval(&[0.0]), sign.eval(&[3.0])], [-1.0, 0.0, 1.0]);
    assert!(f("max(x, 1)", &["x"]).eval(&[f64::NAN]).is_nan());
    assert!(f("x^(1/3)", &["x"]).eval(&[-8.0]).is_nan());
    assert_close(f("cbrt(x)", &["x"]).eval(&[-8.0]), -2.0, 1e-15, 0.0);
}

#[test]
fn unknown_variable() {
    let err = compile(&p("x + q"), &["x"]).unwrap_err();
    assert!(err.message.contains("Unknown variable"), "{err}");
}

#[test]
#[should_panic(expected = "expected 2 argument(s)")]
fn wrong_number_of_arguments_is_a_bug() {
    // The call panics; its value never exists.
    let _ = f("x*y", &["x", "y"]).eval(&[1.0]);
}

#[test]
fn definite_integral() {
    assert_close(f("integrate(t^2, t, 0, 3)", &[]).eval(&[]), 9.0, 1e-12, 0.0);
}

#[test]
fn integral_with_variable_bound_is_an_antiderivative() {
    let g = f("integrate(cos(t), t, 0, x)", &["x"]);
    for x in linspace(-2.0, 2.0, 9) {
        assert_close(g.eval(&[x]), x.sin(), 0.0, 1e-12);
    }
}

#[test]
fn integrand_can_use_other_variables() {
    // ∫_0^1 x*t dt = x/2
    let g = f("integrate(x*t, t, 0, 1)", &["x"]);
    assert_close(g.eval(&[2.0]), 1.0, 1e-12, 0.0);
    assert_close(g.eval(&[4.0]), 2.0, 1e-12, 0.0);
}

#[test]
fn double_integral() {
    // ∫_0^1 ∫_0^2 (s*t) ds dt = 1/2 * 2 = 1
    assert_close(f("integrate(integrate(s*t, s, 0, 2), t, 0, 1)", &[]).eval(&[]), 1.0, 1e-12, 0.0);
}

#[test]
fn inner_integral_variable_shadows_the_outer_one() {
    // ∫_0^1 (∫_0^t t dt) dt: the inner t is its own variable. Inner = t²/2, outer = 1/6
    let g = f("integrate(integrate(t, t, 0, t), t, 0, 1)", &[]);
    assert_close(g.eval(&[]), 1.0 / 6.0, 1e-12, 0.0);
}

#[test]
fn integration_variable_can_shadow_an_input() {
    // ∫_0^x x dx: the integrand's x is the integration variable, so this is x²/2
    let g = f("integrate(x, x, 0, x)", &["x"]);
    assert_close(g.eval(&[3.0]), 4.5, 1e-12, 0.0);
}

#[test]
fn integrate_needs_its_variable_when_it_has_several() {
    // integrate(x) is the antiderivative x²/2 now (C3), as diff(x) is 1
    assert!(mathcore::parse("integrate(x*y)").unwrap_err().message.contains("write integrate(f, x)"));
    assert!(mathcore::parse("integrate(x, 1)").unwrap_err().message.contains("integrate(f, x)"));
    assert!(mathcore::parse("integrate(x, t, 0)").unwrap_err().message.contains("integrate(f, t, a, b)"));
}
