//! Parametric curves: `is_parametric`, `parse_parametric_with`, `sample_parametric`.

mod common;

use std::f64::consts::{PI, TAU};

use common::{assert_close, assert_points_close};
use mathcore::Axis::{X, Y, Z};
use mathcore::{
    Definitions, Parametric, is_parametric, parse_definition, parse_parametric_with, sample_parametric,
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
    assert_eq!(helix.t_range, (0.0, std::f64::consts::TAU));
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

// ---- parametric surfaces (R3f, decision 6) ----

fn tuple(text: &str, defs: &Definitions) -> mathcore::Tuple {
    mathcore::parse_tuple_with(text, defs).unwrap_or_else(|e| panic!("{text}: {e}"))
}

fn surface(text: &str) -> mathcore::ParametricSurface {
    match tuple(text, &Definitions::default()) {
        mathcore::Tuple::Surface(surface) => surface,
        mathcore::Tuple::Curve(curve) => panic!("{text} read as a curve: {curve:?}"),
    }
}

fn tuple_error(text: &str) -> String {
    mathcore::parse_tuple_with(text, &Definitions::default()).expect_err(text).to_string()
}

#[test]
fn a_list_in_u_and_v_is_a_surface_over_its_square() {
    let sphere = surface("(cos(u)*sin(v), sin(u)*sin(v), cos(v))");
    assert_eq!((sphere.u_range, sphere.v_range), ((0.0, TAU), (0.0, TAU)), "each 0 to 2π by default");
    let p = sphere.point(PI / 2.0, PI / 2.0);
    assert_points_close(&[p], &[[0.0, 1.0, 0.0]], 1e-12);
    // a range for each, either alone, constants and expressions in them
    let ranged = surface("(u, v, u*v) for u from -1 to 1, v from 0 to pi");
    assert_eq!((ranged.u_range, ranged.v_range), ((-1.0, 1.0), (0.0, PI)));
    let only_v = surface("(u, v, 0) for v from 0 to 1");
    assert_eq!((only_v.u_range, only_v.v_range), ((0.0, TAU), (0.0, 1.0)));
    let defined = mathcore::parse_tuple_with("(u, v, r) for u from 0 to r", &defs(&["r = 2"])).unwrap();
    let mathcore::Tuple::Surface(defined) = defined else { panic!("a surface") };
    assert_eq!(defined.u_range, (0.0, 2.0));
    assert_close(defined.point(1.0, 1.0)[2], 2.0, 0.0, 1e-12);
    // one parameter is enough: a cylinder's side, in u alone, is still a surface
    assert!(matches!(tuple("(cos(u), sin(u), 1)", &Definitions::default()), mathcore::Tuple::Surface(_)));
}

#[test]
fn a_list_in_t_alone_stays_a_curve_and_a_list_of_numbers_a_point() {
    let curve = tuple("(cos(t), sin(t), t)", &Definitions::default());
    assert!(matches!(curve, mathcore::Tuple::Curve(ref c) if c.fixed_point().is_none()));
    let point = tuple("(1, 2, 3)", &Definitions::default());
    assert!(matches!(point, mathcore::Tuple::Curve(ref c) if c.fixed_point().is_some()));
    // u defined as a constant is a number, as any constant: (u, 1) is then a point
    let point = mathcore::parse_tuple_with("(u, 1)", &defs(&["u = 3"])).unwrap();
    assert!(matches!(point, mathcore::Tuple::Curve(ref c) if c.fixed_point() == Some([3.0, 1.0, 0.0])));
}

#[test]
fn a_surface_says_what_is_wrong_with_it() {
    assert_eq!(tuple_error("(u, v)"), "A parametric surface in u and v has 3 components (x, y and z), not 2");
    assert_eq!(tuple_error("(t, 1) for w from 0 to 1"), "A parametric curve's variable is t, not 'w'");
    assert_eq!(
        tuple_error("(u, v, t)"),
        "A parametric surface's variables are u and v; the z component uses t"
    );
    assert_eq!(
        tuple_error("(u, v, 0) for w from 0 to 1"),
        "A parametric surface's variables are u and v, not 'w'",
        "components in u and v make it a surface"
    );
    assert_eq!(
        tuple_error("(u, v, 0) for u from 0 to 1, w from 0 to 1"),
        "A parametric surface's variables are u and v, not 'w'"
    );
    assert_eq!(tuple_error("(u, v, 0) for u from 0 to 1, u from 0 to 2"), "u's range is written twice");
    assert_eq!(
        tuple_error("(u, v, 0) for v from 1 to 0"),
        "v has to go from a smaller number to a larger one"
    );
    assert_eq!(tuple_error("(u, v, 0) for u from 0"), "Write the range as: for u from 0 to 2*pi");
    assert!(tuple_error("(u, v, 0) for u from 0 to x").contains("u's range has to be numbers"));
}

#[test]
fn a_surface_is_sampled_over_its_uv_square() {
    let flat = surface("(u, v, u + v) for u from 0 to 1, v from 0 to 2");
    let grid = mathcore::sample_parametric_surface(&flat, 3);
    // u along the columns, v along the rows
    assert_points_close(
        &[*grid.get(0, 0), *grid.get(0, 2), *grid.get(2, 0)],
        &[[0.0, 0.0, 0.0], [1.0, 0.0, 1.0], [0.0, 2.0, 2.0]],
        1e-12,
    );
}
