//! Critical points of a surface (docs/design/critical-points.md): `CriticalSurface`, the
//! search over a range and the second derivative test.

use mathcore::{
    CriticalPoints, CriticalSurface, Extremum, MAX_CRITICAL_POINTS, Verdict, parse_equation, test_fails,
    verdict_word,
};

const RANGE: (f64, f64) = (-10.0, 10.0);

fn find(text: &str) -> CriticalPoints {
    find_in(text, RANGE, RANGE)
}

fn find_in(text: &str, x: (f64, f64), y: (f64, f64)) -> CriticalPoints {
    CriticalSurface::new(&parse_equation(text).unwrap()).unwrap().find(x, y).unwrap()
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-8
}

#[test]
fn a_bowl_has_one_minimum() {
    let found = find("z = x^2 + y^2");
    assert_eq!(found.points.len(), 1);
    let p = &found.points[0];
    assert_eq!((p.at, p.value, p.verdict.found()), ([0.0, 0.0], 0.0, Some(&Extremum::Min)));
    assert!(!found.truncated);
}

#[test]
fn a_dome_has_one_maximum() {
    let found = find("z = 1 - x^2 - y^2");
    assert_eq!(found.points.len(), 1);
    assert_eq!((found.points[0].at, found.points[0].value), ([0.0, 0.0], 1.0));
    assert_eq!(found.points[0].verdict.found(), Some(&Extremum::Max));
}

#[test]
fn a_saddle_is_a_saddle() {
    let found = find("z = x^2 - y^2");
    assert_eq!(found.points.len(), 1);
    assert_eq!(found.points[0].verdict.found(), Some(&Extremum::Saddle));
    assert_eq!(verdict_word(&Verdict::approximate(Extremum::Saddle)), "saddle");
}

#[test]
fn x4_plus_y4_has_a_critical_point_the_test_cannot_classify() {
    let found = find("z = x^4 + y^4");
    assert_eq!(found.points.len(), 1);
    assert_eq!(found.points[0].at, [0.0, 0.0]);
    assert_eq!(found.points[0].verdict.found(), None);
    assert_eq!(verdict_word(&test_fails()), "test fails");
}

#[test]
fn a_cubic_in_x_has_a_minimum_and_a_saddle() {
    let found = find("z = x^3 - 3x + y^2");
    assert_eq!(found.points.len(), 2);
    let (saddle, min) = (&found.points[0], &found.points[1]);
    assert!(close(saddle.at[0], -1.0) && close(saddle.at[1], 0.0), "{saddle:?}");
    assert_eq!(saddle.verdict.found(), Some(&Extremum::Saddle));
    assert!(close(saddle.value, 2.0));
    assert!(close(min.at[0], 1.0) && close(min.at[1], 0.0), "{min:?}");
    assert_eq!(min.verdict.found(), Some(&Extremum::Min));
    assert!(close(min.value, -2.0));
}

#[test]
fn only_points_in_the_range_are_reported() {
    // the saddle at x = -1 is left of this range
    let found = find_in("z = x^3 - 3x + y^2", (0.0, 5.0), RANGE);
    assert_eq!(found.points.len(), 1);
    assert_eq!(found.points[0].verdict.found(), Some(&Extremum::Min));
    // a range with nothing in it
    assert!(find_in("z = x^2 + y^2", (1.0, 2.0), (1.0, 2.0)).points.is_empty());
}

#[test]
fn a_surface_with_no_critical_points_has_none() {
    assert!(find("z = x + y").points.is_empty());
    assert!(find("z = exp(x) + y").points.is_empty());
}

#[test]
fn a_periodic_surface_has_a_grid_of_them_and_says_when_it_stops() {
    let found = find("z = sin(x)*sin(y)");
    assert!(found.points.len() > 20);
    assert!(found.points.len() <= MAX_CRITICAL_POINTS);
    // mixed: maxima, minima and saddles all show up
    for want in [Extremum::Max, Extremum::Min, Extremum::Saddle] {
        assert!(found.points.iter().any(|p| p.verdict.found() == Some(&want)), "no {want:?}");
    }
    let many = find_in("z = sin(x)*sin(y)", (-100.0, 100.0), (-100.0, 100.0));
    assert!(many.points.len() <= MAX_CRITICAL_POINTS);
}

#[test]
fn a_surface_on_other_axes_is_searched_over_its_own() {
    let found = find_in("y = (x - 1)^2 + (z + 2)^2", (0.0, 3.0), (-4.0, 0.0));
    assert_eq!(found.points.len(), 1);
    assert!(close(found.points[0].at[0], 1.0) && close(found.points[0].at[1], -2.0));
}

#[test]
fn a_bad_range_or_a_wrong_surface_is_an_error_not_a_panic() {
    let surface = CriticalSurface::new(&parse_equation("z = x^2 + y^2").unwrap()).unwrap();
    assert!(surface.find((1.0, 1.0), RANGE).is_err());
    assert!(surface.find((f64::NAN, 1.0), RANGE).is_err());
    assert!(surface.find(RANGE, (0.0, f64::INFINITY)).is_err());
    assert!(CriticalSurface::new(&parse_equation("y = x^2").unwrap()).is_err());
}

#[test]
fn a_line_of_critical_points_is_not_found() {
    // f = x^2 has f_y = 0 everywhere: the Hessian is singular, the search gives up (unless a
    // seed lands exactly on the line, where the gradient is exactly 0: that is a point found)
    assert!(find_in("z = x^2 + 0*y", (-3.3, 5.0), RANGE).points.is_empty());
}

/// (−1, 0) is a triple root of ∇f = 0 here, which floating point can only place to about
/// 1e-5: runs still moving when their steps ran out were kept for a small gradient (next to
/// their seed's), and the one point came out as a spray of saddles along the flat direction,
/// some 3e-3 away with a gradient of 3e-5 (round 25's 20k run).
#[test]
fn a_triple_critical_point_is_one_point() {
    let text = "z = x^3 + 2y^3 + x^2*y + 2x*y^2 + 2x^2 + y^2 + x - y";
    let search = mathcore::CriticalSurface::new(&mathcore::parse_equation(text).unwrap()).unwrap();
    for (lo, hi) in [(-5.85, 1.19), (-5.8, 1.2), (-6.0, 1.0), (-5.0, 5.0), (-2.0, 1.0)] {
        let found = search.find((lo, hi), (lo, hi)).unwrap();
        let at: Vec<[f64; 2]> = found.points.iter().map(|p| p.at).collect();
        assert_eq!(at.len(), 2, "{lo}..{hi}: {at:?}");
        assert!((at[0][0] + 1.0).abs() < 1e-4 && at[0][1].abs() < 1e-4, "{lo}..{hi}: {at:?}");
        assert!(
            (at[1][0] + 1.0 / 3.0).abs() < 1e-9 && (at[1][1] - 1.0 / 3.0).abs() < 1e-9,
            "{lo}..{hi}: {at:?}"
        );
    }
}
