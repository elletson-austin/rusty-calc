//! Exact Lagrange multipliers (docs/design/constrained-extrema.md, "Exact extrema"):
//! `ConstrainedSurface::exact`, h = f_x·g_y − f_y·g_x = 0 with g = 0 solved by isolation and
//! resultants, λ and the second-order test with exact numbers.

use mathcore::{
    ConstrainedKind, ConstrainedSurface, CurveExtremum, Definitions, ExactConstrained, Verdict,
    parse_equation,
};

fn exact(f: &str, constraint: &str) -> Verdict<ExactConstrained> {
    let surface = parse_equation(f).unwrap();
    ConstrainedSurface::new(&surface, constraint, &Definitions::default()).unwrap().exact().unwrap()
}

/// The points found, every one (a found answer).
fn found(f: &str, constraint: &str) -> ExactConstrained {
    match exact(f, constraint) {
        Verdict::Found(found) => found.value,
        other => panic!("{f} on {constraint}: {other:?}"),
    }
}

/// One string per outcome: `(x, y) z=… λ=… Verdict` or `… singular`, in order.
fn lines(f: &str, constraint: &str) -> Vec<String> {
    let found = found(f, constraint);
    let mut out = Vec::new();
    for p in &found.points {
        for o in &p.outcomes {
            let kind = match &o.kind {
                ConstrainedKind::Regular { lambda, verdict } => format!(
                    "λ={lambda} {}",
                    verdict.found().map_or("Fails".to_string(), |v| format!("{v:?}"))
                ),
                ConstrainedKind::Singular => "singular".to_string(),
            };
            out.push(format!("({}, {}) z={} {kind}", p.at[0], p.at[1], o.value));
        }
    }
    out
}

#[test]
fn a_line_on_the_unit_circle_is_exact_with_surds() {
    assert_eq!(
        lines("z = x + y", "x^2 + y^2 = 1"),
        [
            "(-sqrt(2)/2, -sqrt(2)/2) z=-sqrt(2) λ=-sqrt(2)/2 Min",
            "(sqrt(2)/2, sqrt(2)/2) z=sqrt(2) λ=sqrt(2)/2 Max",
        ]
    );
}

#[test]
fn a_product_on_a_circle_has_four_points_and_lambda_one_half() {
    assert_eq!(
        lines("z = x*y", "x^2 + y^2 = 2"),
        [
            "(-1, -1) z=1 λ=0.5 Max",
            "(-1, 1) z=-1 λ=-0.5 Min",
            "(1, -1) z=-1 λ=-0.5 Min",
            "(1, 1) z=1 λ=0.5 Max",
        ]
    );
}

#[test]
fn a_bowl_on_a_line() {
    assert_eq!(lines("z = x^2 + y^2", "x + y = 1"), ["(0.5, 0.5) z=0.5 λ=1 Min"]);
}

#[test]
fn the_textbook_x_squared_y_on_a_circle() {
    // max 2 at (±√2, 1), min −2 at (±√2, −1), and (0, ±√3) with z = 0 (on the
    // curve: f = x²·√(3 − x²) ≥ 0 there is a minimum, below a maximum)
    let found = lines("z = x^2*y", "x^2 + y^2 = 3");
    assert_eq!(found.len(), 6, "{found:?}");
    for want in [
        "(-sqrt(2), -1) z=-2 λ=-1 Min",
        "(-sqrt(2), 1) z=2 λ=1 Max",
        "(sqrt(2), -1) z=-2 λ=-1 Min",
        "(sqrt(2), 1) z=2 λ=1 Max",
    ] {
        assert!(found.iter().any(|l| l == want), "{want} not in {found:?}");
    }
    assert!(found.iter().any(|l| l.starts_with("(0, sqrt(3)) z=0")), "{found:?}");
    assert!(found.iter().any(|l| l.starts_with("(0, -sqrt(3)) z=0")), "{found:?}");
}

#[test]
fn singular_points_of_the_constraint_are_listed_not_classified() {
    let found = lines("z = x + y", "y^2 = x^3");
    assert!(found.contains(&"(0, 0) z=0 singular".to_string()), "{found:?}");
    assert!(found.iter().any(|l| l.starts_with("(4/9, -8/27) z=4/27")), "{found:?}");
    assert_eq!(lines("z = x + y", "x*y = 0"), ["(0, 0) z=0 singular"]);
}

#[test]
fn resultants_answer_when_isolation_cannot() {
    // x + y on the folium x³ − 3xy + y³ = 0: the maximum at (3/2, 3/2), the cusp at the origin
    let found = found("z = x + y", "x^3 - 3*x*y + y^3 = 0");
    assert_eq!(found.method(), "resultants");
    assert_eq!(lines("z = x + y", "x^3 - 3*x*y + y^3 = 0").len(), 2);
}

#[test]
fn a_family_of_extrema_lists_each_height() {
    let found = found("z = y + 0*x", "y + sin(x) = 0");
    assert!(found.infinite());
    let p = &found.points[0];
    assert_eq!(p.indices, ["m"]);
    let verdicts: Vec<_> = p
        .outcomes
        .iter()
        .map(|o| match &o.kind {
            ConstrainedKind::Regular { verdict, .. } => *verdict.found().expect("decided"),
            ConstrainedKind::Singular => panic!("regular"),
        })
        .collect();
    assert_eq!(verdicts, [CurveExtremum::Min, CurveExtremum::Max]);
}

#[test]
fn no_extrema_is_an_exact_answer_too() {
    // h is a nonzero constant: ∇f is never parallel to ∇g
    assert!(matches!(exact("z = x + 0*y", "y = x^2"), Verdict::None(_)));
    assert!(matches!(exact("z = x + y", "x^2 + y^2 = -1"), Verdict::None(_)));
}

#[test]
fn what_has_no_exact_method_is_an_error() {
    // transcendental in both unknowns, and a quintic with no closed-form roots
    assert!(matches!(exact("z = x + y", "sin(x) + sin(y) = 1"), Verdict::CantTell(_)));
    assert!(matches!(exact("z = x + y", "x^5 + y^5 + x*y = 1"), Verdict::CantTell(_)));
    // a constant f: h is 0 everywhere, a curve of solutions
    assert!(matches!(exact("z = 1 + 0*x + 0*y", "x^2 + y^2 = 1"), Verdict::CantTell(_)));
}

#[test]
fn the_window_holds_only_the_points_in_view() {
    let surface = parse_equation("z = x + y").unwrap();
    let search = ConstrainedSurface::new(&surface, "x^2 + y^2 = 1", &Definitions::default()).unwrap();
    let found = search.exact().unwrap().into_found().unwrap();
    let (all, cut) = search.exact_in_window(&found, (-2.0, 2.0), (-2.0, 2.0)).unwrap();
    assert_eq!((all.len(), cut), (2, false));
    let (one, _) = search.exact_in_window(&found, (0.0, 2.0), (-2.0, 2.0)).unwrap();
    assert_eq!(one.len(), 1);
    assert_eq!(one[0].verdict.as_ref().and_then(Verdict::found), Some(&CurveExtremum::Max));
    assert!((one[0].value - 2f64.sqrt()).abs() < 1e-12);
    // a family is enumerated over the window
    let surface = parse_equation("z = y + 0*x").unwrap();
    let search = ConstrainedSurface::new(&surface, "y + sin(x) = 0", &Definitions::default()).unwrap();
    let found = search.exact().unwrap().into_found().unwrap();
    let (points, _) = search.exact_in_window(&found, (-5.0, 5.0), (-2.0, 2.0)).unwrap();
    // π/2 + π·m in [-5, 5]: m = -2 … 1
    assert_eq!(points.len(), 4, "{points:?}");
    for p in &points {
        assert!((p.at[0].sin() + p.at[1]).abs() < 1e-12);
    }
}

/// In space: an exact answer's points inside a box, a singular point apart.
#[test]
fn the_exact_points_of_space_extrema_inside_a_box() {
    let defs = mathcore::Definitions::default();
    let search =
        mathcore::ConstrainedVolume::read("x + y + z", "x^2 + y^2 + z^2 = 3", &defs).unwrap().unwrap();
    let mathcore::Verdict::Found(found) = search.exact().unwrap() else { panic!("exact") };
    let all = search.exact_in_box(&found.value, [(-2.0, 2.0); 3]).unwrap();
    let at: Vec<[f64; 3]> = all.points.iter().map(|p| p.at).collect();
    assert_eq!(at, [[-1.0; 3], [1.0; 3]]);
    let half = search.exact_in_box(&found.value, [(0.0, 2.0); 3]).unwrap();
    assert_eq!(half.points.len(), 1);
    assert_eq!((half.points[0].value, half.points[0].lambda), (3.0, 0.5));
    assert!(half.singular.is_empty() && !half.truncated);
}

/// Extrema along a curve are not a list of points: the numeric search takes them off and
/// says f's value on the curve. A degenerate extremum on its own stays a point.
#[test]
fn curves_of_extrema_are_told_from_points() {
    use mathcore::{ConstrainedSurface, parse_equation};
    let defs = mathcore::Definitions::default();
    let plane = |f: &str, g: &str| {
        let surface = parse_equation(&format!("z = {f}")).unwrap();
        ConstrainedSurface::new(&surface, g, &defs).unwrap().find((-10.0, 10.0), (-10.0, 10.0)).unwrap()
    };
    for (f, g, value) in [
        ("x^2 + y^2", "x^2 + y^2 = 1", 1.0),
        ("x^2 + y^2 + (x^2 + y^2 - 1)*x", "x^2 + y^2 = 1", 1.0),
        ("(x^2 + y^2 - 4)^2 + 0*x", "x^2 + y^2 = 4", 0.0),
        ("x + 0*y", "x = 2", 2.0),
    ] {
        let found = plane(f, g);
        assert!(found.points.is_empty(), "{f} on {g}: {:?}", found.points);
        assert_eq!(found.curves.len(), 1, "{f} on {g}: {:?}", found.curves);
        assert!((found.curves[0] - value).abs() < 1e-9, "{f} on {g}: {:?}", found.curves);
    }
    // isolated, degenerate or not
    for (f, g) in [("x^4 + y", "y = 0"), ("x + y", "x^2 + y^2 = 1"), ("x^2*y^2", "x^2 + y^2 = 1")] {
        let found = plane(f, g);
        assert!(found.curves.is_empty() && !found.points.is_empty(), "{f} on {g}: {found:?}");
    }

    let space = |f: &str, g: &str| {
        let search = mathcore::ConstrainedVolume::read(f, g, &defs).unwrap().unwrap();
        search.find([(-10.0, 10.0); 3]).unwrap()
    };
    let sphere = "x^2 + y^2 + z^2 = 1";
    // the equator's maxima form a curve, the poles are minima on their own
    let found = space("x^2 + y^2 + 0*z", sphere);
    assert_eq!(found.curves.len(), 1, "{:?}", found.curves);
    assert!((found.curves[0] - 1.0).abs() < 1e-9);
    assert_eq!(found.points.len(), 2, "{:?}", found.points);
    // a tilted circle: neither the steps nor the projection land on it by symmetry
    let found = space("(x + y + z)^2", sphere);
    assert_eq!(found.curves.len(), 1, "{found:?}");
    assert!(found.curves[0].abs() < 1e-9 && found.points.len() == 2, "{found:?}");
    // f constant on the whole surface
    let found = space("x^2 + y^2 + z^2", sphere);
    assert!(found.points.is_empty() && found.curves.len() == 1, "{found:?}");
    for (f, g) in [("x + y + z", sphere), ("x^4 + y^4 + z", "z = 0")] {
        let found = space(f, g);
        assert!(found.curves.is_empty() && !found.points.is_empty(), "{f} on {g}: {found:?}");
    }
}
