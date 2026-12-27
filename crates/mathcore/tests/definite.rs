//! Definite integrals across singularities and jumps, and to ±inf
//! (docs/design/cas/c3-integration.md).

mod common;

use common::p;
use mathcore::{antiderivative, parse};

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
