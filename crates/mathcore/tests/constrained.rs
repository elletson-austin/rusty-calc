//! Lagrange multipliers, numerically (docs/design/constrained-extrema.md):
//! `ConstrainedSurface`, the search over a range and the second-order condition.

use mathcore::{ConstrainedExtrema, ConstrainedSurface, CurveExtremum, Definitions, parse_equation};

const RANGE: (f64, f64) = (-10.0, 10.0);

fn find(f: &str, constraint: &str) -> ConstrainedExtrema {
    let surface = parse_equation(f).unwrap();
    ConstrainedSurface::new(&surface, constraint, &Definitions::default())
        .unwrap()
        .find(RANGE, RANGE)
        .unwrap()
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-8
}

fn has(found: &ConstrainedExtrema, at: [f64; 2], verdict: CurveExtremum) -> bool {
    found
        .points
        .iter()
        .any(|p| close(p.at[0], at[0]) && close(p.at[1], at[1]) && p.verdict.found() == Some(&verdict))
}

#[test]
fn a_line_on_the_unit_circle() {
    let found = find("z = x + y", "x^2 + y^2 = 1");
    let h = std::f64::consts::FRAC_1_SQRT_2;
    assert_eq!(found.points.len(), 2, "{found:?}");
    assert!(has(&found, [h, h], CurveExtremum::Max));
    assert!(has(&found, [-h, -h], CurveExtremum::Min));
    let max = found.points.iter().find(|p| p.verdict.found() == Some(&CurveExtremum::Max)).unwrap();
    assert!(close(max.value, 2.0f64.sqrt()));
    assert!(close(max.lambda, 2.0f64.sqrt() / 2.0));
    assert!(found.singular.is_empty());
}

#[test]
fn a_product_on_a_circle() {
    let found = find("z = x*y", "x^2 + y^2 = 2");
    assert_eq!(found.points.len(), 4, "{found:?}");
    assert!(has(&found, [1.0, 1.0], CurveExtremum::Max));
    assert!(has(&found, [-1.0, -1.0], CurveExtremum::Max));
    assert!(has(&found, [1.0, -1.0], CurveExtremum::Min));
    assert!(has(&found, [-1.0, 1.0], CurveExtremum::Min));
    for p in &found.points {
        // ∇f = λ∇g with g = x² + y²: (y, x) = λ(2x, 2y), so λ = xy/2·... = ±1/2
        assert!(close(p.lambda, 0.5 * p.value.signum()), "{p:?}");
    }
}

#[test]
fn a_bowl_on_a_line() {
    let found = find("z = x^2 + y^2", "x + y = 1");
    assert_eq!(found.points.len(), 1, "{found:?}");
    assert!(has(&found, [0.5, 0.5], CurveExtremum::Min));
    assert!(close(found.points[0].value, 0.5));
    assert!(close(found.points[0].lambda, 1.0));
}

#[test]
fn a_cusp_is_reported_apart() {
    let found = find("z = x + y", "y^2 = x^3");
    assert_eq!(found.singular.len(), 1, "{found:?}");
    assert!(close(found.singular[0].at[0], 0.0) && close(found.singular[0].at[1], 0.0));
    assert!(found.points.iter().all(|p| p.at[0].abs() > 1e-3));
}

#[test]
fn a_crossing_is_singular() {
    let found = find("z = x + 2*y", "x*y = 0");
    assert_eq!(found.singular.len(), 1, "{found:?}");
}

#[test]
fn an_empty_constraint_has_no_points() {
    let found = find("z = x + y", "x^2 + y^2 = -1");
    assert!(found.points.is_empty() && found.singular.is_empty());
}

#[test]
fn a_flat_inflection_is_neither() {
    // on y = 0, f = x^3 + y has ∇f = (3x², 1), ∇g = (0, 1): h = 3x² = 0 at x = 0, an inflection
    let found = find("z = x^3 + y", "y = 0");
    assert_eq!(found.points.len(), 1, "{found:?}");
    assert_eq!(found.points[0].verdict.found(), Some(&CurveExtremum::Neither));
}

#[test]
fn a_degenerate_minimum_is_still_a_minimum() {
    let found = find("z = x^4 + y", "y = 0");
    assert_eq!(found.points.len(), 1, "{found:?}");
    assert_eq!(found.points[0].verdict.found(), Some(&CurveExtremum::Min));
}

#[test]
fn bad_input_is_an_error() {
    let surface = parse_equation("z = x + y").unwrap();
    let new = |c: &str| ConstrainedSurface::new(&surface, c, &Definitions::default());
    assert!(new("x^2 + y^2").is_err());
    assert!(new("x = y = 1").is_err());
    assert!(new("x^2 + w^2 = 1").is_err());
    assert!(new("x^2 + y^2 = ").is_err());
    assert!(
        ConstrainedSurface::new(&parse_equation("y = x").unwrap(), "x = 1", &Definitions::default()).is_err()
    );
    let c = new("x^2 + y^2 = 1").unwrap();
    assert!(c.find((1.0, 1.0), RANGE).is_err());
}

#[test]
fn the_curve_is_drawn() {
    let surface = parse_equation("z = x + y").unwrap();
    let c = ConstrainedSurface::new(&surface, "x^2 + y^2 = 1", &Definitions::default()).unwrap();
    let segments = c.curve(RANGE, RANGE);
    assert!(!segments.is_empty());
    for [p, q] in segments {
        for v in [p, q] {
            assert!((v[0].hypot(v[1]) - 1.0).abs() < 0.05);
        }
    }
}

#[test]
fn f_and_g_are_evaluated_at_a_point() {
    let surface = parse_equation("z = x*y + 1").unwrap();
    let c = ConstrainedSurface::new(&surface, "x^2 + y = 3", &Definitions::default()).unwrap();
    assert_eq!(c.value([2.0, 5.0]), 11.0);
    // g = lhs − rhs
    assert_eq!(c.constraint_value([2.0, 5.0]), 6.0);
    assert_eq!(c.constraint_value([1.0, 2.0]), 0.0);
}

/// The neighbours along the curve are a step of the larger side away: a narrow range in
/// one input doesn't shrink it (a step too small to see x⁴ grow gives "test fails").
#[test]
fn the_neighbour_step_follows_the_larger_side() {
    let search = |f: &str, constraint: &str, x, y| {
        let surface = parse_equation(f).unwrap();
        ConstrainedSurface::new(&surface, constraint, &Definitions::default()).unwrap().find(x, y).unwrap()
    };
    let wide_x = search("z = x^4 + y", "y = 0", (-10.0, 10.0), (-0.01, 0.01));
    assert_eq!(wide_x.points.len(), 1, "{wide_x:?}");
    assert_eq!(wide_x.points[0].verdict.found(), Some(&CurveExtremum::Min));
    let wide_y = search("z = y^4 + x", "x = 0", (-0.01, 0.01), (-10.0, 10.0));
    assert_eq!(wide_y.points.len(), 1, "{wide_y:?}");
    assert_eq!(wide_y.points[0].verdict.found(), Some(&CurveExtremum::Min));
}

/// λ is read from the larger component of ∇g: the other may be 0, and 0/0 is no λ.
#[test]
fn lambda_comes_from_the_larger_component_of_the_constraints_gradient() {
    // ∇g = (0, 2), ∇f = (0, 1) at the origin: λ = 1/2
    let found = find("z = x^4 + y", "2*y = 0");
    assert_eq!(found.points.len(), 1, "{found:?}");
    assert!(close(found.points[0].lambda, 0.5), "{found:?}");
    // ∇g = (3, 0), ∇f = (1, 0): λ = 1/3
    let found = find("z = x + y^4", "3*x = 0");
    assert_eq!(found.points.len(), 1, "{found:?}");
    assert!(close(found.points[0].lambda, 1.0 / 3.0), "{found:?}");
}
