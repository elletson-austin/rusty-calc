//! Parametric curves: `is_parametric`, `parse_parametric_with`, `sample_parametric`.

mod common;

use std::f64::consts::{PI, TAU};

use common::{assert_close, assert_points_close};
use mathcore::Axis::{X, Y, Z};
use mathcore::{
    DEFAULT_T_RANGE, Definitions, Parametric, is_parametric, parse_definition, parse_parametric_with,
    sample_parametric,
};

fn curve(text: &str) -> Parametric {
    parse_parametric_with(text, &Definitions::default()).unwrap_or_else(|e| panic!("{text}: {e}"))
}

fn error(text: &str) -> String {
    parse_parametric_with(text, &Definitions::default()).expect_err(text).to_string()
}

fn defs(texts: &[&str]) -> Definitions {
    let list: Vec<_> = texts.iter().map(|t| parse_definition(t).unwrap()).collect();
    Definitions::new(&list).unwrap()
}

#[test]
fn what_counts_as_parametric() {
    for yes in ["(cos(t), sin(t))", "(t, t^2, t^3)", " (1, 2) for t from 0 to 1", "(max(t, 1), t)", "(t,)"] {
        assert!(is_parametric(yes), "{yes}");
    }
    for no in ["(x + 1)*2", "max(x, 1)", "y = x^2", "(t)", "(cos(t), sin(t)", "", "x, y"] {
        assert!(!is_parametric(no), "{no}");
    }
}

#[test]
fn a_helix() {
    let helix = curve("(cos(t), sin(t), t/4)");
    assert_eq!(helix.components.len(), 3);
    assert_eq!(helix.t_range, DEFAULT_T_RANGE);
    assert_points_close(&[helix.point(PI / 2.0)], &[[0.0, 1.0, PI / 8.0]], 1e-12);
}

#[test]
fn two_components_lie_in_the_xy_plane() {
    let circle = curve("(cos(t), sin(t))");
    assert_points_close(&[circle.point(PI)], &[[-1.0, 0.0, 0.0]], 1e-12);
    assert!(circle.is_flat_along(Z));
    assert!(!circle.is_flat_along(X) && !circle.is_flat_along(Y));
}

#[test]
fn a_zero_component_is_flat() {
    assert!(curve("(cos(t), 0, sin(t))").is_flat_along(Y));
    assert!(curve("(cos(t), sin(t), 0*t)").is_flat_along(Z)); // simplified first
    assert!(!curve("(cos(t), sin(t), 1)").is_flat_along(Z));
    let zero = parse_parametric_with("(cos(t), sin(t), a)", &defs(&["a = 0"])).unwrap();
    assert!(zero.is_flat_along(Z));
}

#[test]
fn t_ranges() {
    assert_eq!(curve("(t, t) for t from -1 to 3").t_range, (-1.0, 3.0));
    let (lo, hi) = curve("(t, t)  FOR t FROM -pi TO 2 * pi").t_range;
    assert_close(lo, -PI, 0.0, 1e-15);
    assert_close(hi, TAU, 0.0, 1e-15);
    let with_k = parse_parametric_with("(t, t) for t from 0 to k", &defs(&["k = 5"])).unwrap();
    assert_eq!(with_k.t_range, (0.0, 5.0));
}

#[test]
fn definitions_inline() {
    let d = defs(&["r = 2", "f(s) = s^2"]);
    let p = parse_parametric_with("(r*cos(t), f(t))", &d).unwrap();
    assert_points_close(&[p.point(3.0)], &[[2.0 * 3f64.cos(), 9.0, 0.0]], 1e-12);
}

#[test]
fn sampling_covers_the_range() {
    let points = sample_parametric(&curve("(t, 2t) for t from 1 to 3"), 5);
    let expected: Vec<[f64; 3]> = [1.0, 1.5, 2.0, 2.5, 3.0].map(|t| [t, 2.0 * t, 0.0]).to_vec();
    assert_points_close(&points, &expected, 1e-12);
}

#[test]
fn undefined_points_are_nan() {
    let p = curve("(t, sqrt(t)) for t from -1 to 1");
    assert!(p.point(-0.5)[1].is_nan());
}

#[test]
fn bad_curves() {
    for (bad, message) in [
        ("(t,)", "In the y component: Empty expression"),
        ("(t)", "2 or 3 components (x, y, and maybe z), not 1"),
        ("t, t", "is written (x(t), y(t))"),
        ("(t, t, t, t)", "2 or 3 components"),
        ("(x, t)", "only variable is t; the x component uses x"),
        ("(t, cos(s))", "the y component uses s"),
        ("(t, t) for s from 0 to 1", "variable is t, not 's'"),
        ("(t, t) for t from 0", "for t from 0 to 2*pi"),
        ("(t, t) from 0 to 1", "for t from 0 to 2*pi"),
        ("(t, t) for t from to 1", "for t from 0 to 2*pi"),
        ("(t, t) for t from 1 to 0", "smaller number to a larger one"),
        ("(t, t) for t from 0 to 0", "smaller number to a larger one"),
        ("(t, t) for t from 0 to x", "has to be numbers, not x"),
        ("(t, t) for t from 0 to 1/0", "finite"),
        ("(t, t) for t from 0 to (", "In t's range"),
    ] {
        let err = error(bad);
        assert!(err.contains(message), "{bad}: {err}");
    }
}

#[test]
fn a_second_to_is_a_usage_error() {
    let err = error("(t, t) for t from 0 to 1 to 2");
    assert!(err.contains("for t from 0 to 2*pi"), "{err}");
}

#[test]
fn a_list_without_t_is_a_point() {
    assert_eq!(curve("(1, 2, 3)").fixed_point(), Some([1.0, 2.0, 3.0]));
    assert_eq!(curve("(1, 2)").fixed_point(), Some([1.0, 2.0, 0.0]), "z = 0");
    let with_a = parse_parametric_with("(a, 2a)", &defs(&["a = 1.5"])).unwrap();
    assert_eq!(with_a.fixed_point(), Some([1.5, 3.0, 0.0]));
    assert_eq!(curve("(cos(t), sin(t))").fixed_point(), None, "a curve");
    assert_eq!(curve("(1, 2) for t from 0 to 1").fixed_point(), None, "a range makes it a curve, as written");
}
