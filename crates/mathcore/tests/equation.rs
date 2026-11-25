mod common;

use common::assert_points_close;
use mathcore::Axis::{X, Y, Z};
use mathcore::{Axis, parse_equation, sample_curve, sample_surface};

#[test]
fn output_and_inputs() {
    let cases: [(&str, Axis, &[Axis]); 8] = [
        ("x^2", Y, &[X]),
        ("y = x^2", Y, &[X]),
        ("y^2", X, &[Y]),
        ("z = sin(x)", Z, &[X]),
        ("x*y", Z, &[X, Y]),
        ("x = y*z", X, &[Y, Z]),
        ("3", Y, &[]),
        ("y = integrate(t^2, t, 0, x)", Y, &[X]),
    ];
    for (text, output, inputs) in cases {
        let eq = parse_equation(text).unwrap();
        assert_eq!((eq.output, eq.inputs.as_slice()), (output, inputs), "{text}");
    }
}

#[test]
fn invalid_equations() {
    for (bad, message) in [
        ("y = a*x", "Unknown variable"),
        ("x*y*z", "at most 2"),
        ("y = y + x", "both sides"),
        ("q = x", "Left side"),
        ("y = x = 2", "at most one"),
        ("y = ", "Empty expression"),
    ] {
        let err = parse_equation(bad).unwrap_err();
        assert!(err.message.contains(message), "{bad}: {err}");
    }
}

#[test]
fn sample_curve_places_points_on_the_right_axes() {
    let pts = sample_curve(&parse_equation("z = 2x").unwrap(), (0.0, 1.0), 3, None).unwrap();
    assert_points_close(&pts, &[[0.0, 0.0, 0.0], [0.5, 0.0, 1.0], [1.0, 0.0, 2.0]], 1e-12);
}

#[test]
fn sample_constant() {
    let pts = sample_curve(&parse_equation("y = 3").unwrap(), (-1.0, 1.0), 2, None).unwrap();
    assert_points_close(&pts, &[[-1.0, 3.0, 0.0], [1.0, 3.0, 0.0]], 1e-12);
}

#[test]
fn sample_constant_along_another_axis() {
    let pts = sample_curve(&parse_equation("y = 3").unwrap(), (-1.0, 1.0), 2, Some(Z)).unwrap();
    assert_points_close(&pts, &[[0.0, 3.0, -1.0], [0.0, 3.0, 1.0]], 1e-12);
}

#[test]
fn sample_curve_refuses_surfaces_and_the_wrong_axis() {
    assert!(sample_curve(&parse_equation("x*y").unwrap(), (0.0, 1.0), 3, None).is_err());
    assert!(sample_curve(&parse_equation("y = x").unwrap(), (0.0, 1.0), 3, Some(Z)).is_err());
}

#[test]
fn sample_surface_shape_and_values() {
    let grid = sample_surface(&parse_equation("x*y").unwrap(), (0.0, 1.0), (0.0, 2.0), 3).unwrap();
    assert_eq!((grid.rows(), grid.cols()), (3, 3));
    for [x, y, z] in grid.values() {
        assert!((z - x * y).abs() < 1e-12);
    }
    assert_eq!(*grid.get(2, 1), [0.5, 2.0, 1.0]); // row follows y, column follows x
}

#[test]
fn sampling_is_deterministic() {
    let eq = parse_equation("sin(x)").unwrap();
    assert_eq!(
        sample_curve(&eq, (0.0, 1.0), 500, None).unwrap(),
        sample_curve(&eq, (0.0, 1.0), 500, None).unwrap()
    );
}

#[test]
fn the_gradient_of_an_equation() {
    // ∇ = (2xy, x² + 3) at (2, 5), by dual numbers (D1)
    let eq = parse_equation("z = x^2*y + 3y").unwrap();
    assert_eq!(eq.gradient_at(&[2.0, 5.0]), [20.0, 7.0]);
    // in the equation's own inputs: x = g(y, z) has ∇ = (∂/∂y, ∂/∂z)
    assert_eq!(parse_equation("x = y*z^2").unwrap().gradient_at(&[3.0, 2.0]), [4.0, 12.0]);
    // where diff refuses (min), duals still answer: the side min picks
    let eq = parse_equation("z = min(x, y)").unwrap();
    assert_eq!(eq.gradient_at(&[1.0, 2.0]), [1.0, 0.0]);
    // no gradient at a kink: |x| at x = 0 has no ∂/∂x, but ∂/∂y is there
    let grad = parse_equation("z = abs(x) + y").unwrap().gradient_at(&[0.0, 2.0]);
    assert!(grad[0].is_nan() && grad[1] == 1.0, "{grad:?}");
}
