//! Constrained extrema in three variables (docs/design/constrained-extrema.md, "Three
//! variables"): Lagrange multipliers on a surface g = c, checked against Stewart §14.8.

use mathcore::{
    ConstrainedKind, ConstrainedVolume, CurveExtremum, Definitions, ExactConstrainedSpace, Verdict,
};

fn volume(f: &str, g: &str) -> ConstrainedVolume {
    ConstrainedVolume::read(f, g, &Definitions::default()).unwrap().expect("three variables")
}

fn found(f: &str, g: &str) -> ExactConstrainedSpace {
    match volume(f, g).exact().unwrap() {
        Verdict::Found(found) => found.value,
        other => panic!("{f} on {g}: {other:?}"),
    }
}

/// Each point as `(x, y, z) value λ verdict`.
fn points(f: &str, g: &str) -> Vec<String> {
    found(f, g)
        .points
        .iter()
        .map(|p| {
            let words: Vec<String> = p
                .outcomes
                .iter()
                .map(|o| match &o.kind {
                    ConstrainedKind::Regular { lambda, verdict } => {
                        let word = verdict.found().map_or("Fails".to_string(), |v| format!("{v:?}"));
                        format!("{} {lambda} {word}", o.value)
                    }
                    ConstrainedKind::Singular => format!("{} singular", o.value),
                })
                .collect();
            format!("({}, {}, {}) {}", p.at[0], p.at[1], p.at[2], words.join("/"))
        })
        .collect()
}

#[test]
fn a_linear_function_on_the_sphere() {
    let found = points("x + y + z", "x^2 + y^2 + z^2 = 1");
    assert_eq!(
        found,
        [
            "(-sqrt(3)/3, -sqrt(3)/3, -sqrt(3)/3) -sqrt(3) -sqrt(3)/2 Min",
            "(sqrt(3)/3, sqrt(3)/3, sqrt(3)/3) sqrt(3) sqrt(3)/2 Max",
        ]
    );
}

#[test]
fn a_product_on_the_sphere_has_saddle_points_at_the_axes() {
    // Stewart's xyz on the unit sphere: 8 extrema at (±1, ±1, ±1)/√3, 6 points on the axes
    // where f = 0 and f changes sign around them
    let found = found("x*y*z", "x^2 + y^2 + z^2 = 3");
    let verdicts: Vec<Option<CurveExtremum>> = found
        .points
        .iter()
        .map(|p| match &p.outcomes[0].kind {
            ConstrainedKind::Regular { verdict, .. } => verdict.found().copied(),
            ConstrainedKind::Singular => None,
        })
        .collect();
    let count = |v| verdicts.iter().filter(|&&w| w == v).count();
    assert_eq!(found.points.len(), 14);
    assert_eq!(count(Some(CurveExtremum::Max)), 4);
    assert_eq!(count(Some(CurveExtremum::Min)), 4);
    assert_eq!(count(Some(CurveExtremum::Neither)), 6);
}

#[test]
fn the_distance_to_a_plane_and_a_cone_tip() {
    // nearest point of x + 2y + 2z = 9 to the origin: (1, 2, 2)
    assert_eq!(points("x^2 + y^2 + z^2", "x + 2y + 2z = 9"), ["(1, 2, 2) 9 2 Min"]);
    let tip = points("z", "x^2 + y^2 - z^2 = 0");
    assert_eq!(tip, ["(0, 0, 0) 0 singular"]);
}

#[test]
fn a_curve_of_extrema_cannot_be_told_and_none_is_proven() {
    // x² + y² on the sphere: the whole equator
    assert!(matches!(volume("x^2 + y^2", "x^2 + y^2 + z^2 = 1").exact().unwrap(), Verdict::CantTell(_)));
    assert!(matches!(volume("x + y + z", "x^2 + y^2 + z^2 = -1").exact().unwrap(), Verdict::None(_)));
}

#[test]
fn the_numeric_search_agrees() {
    let search = volume("x + y + z", "x^2 + y^2 + z^2 = 1");
    let found = search.find([(-3.0, 3.0); 3]).unwrap();
    assert_eq!(found.points.len(), 2, "{found:?}");
    assert_eq!(found.points[0].verdict.found(), Some(&CurveExtremum::Min));
    assert_eq!(found.points[1].verdict.found(), Some(&CurveExtremum::Max));
    assert!((found.points[1].lambda - 3f64.sqrt() / 2.0).abs() < 1e-9);
    let tip = volume("z", "x^2 + y^2 - z^2 = 0").find([(-3.0, 3.0); 3]).unwrap();
    assert_eq!(tip.singular.len(), 1, "{tip:?}");
    assert!(tip.points.is_empty(), "{tip:?}");
    // the same 14 points as the exact answer
    let product = volume("x*y*z", "x^2 + y^2 + z^2 = 3").find([(-3.0, 3.0); 3]).unwrap();
    assert_eq!(product.points.len(), 14, "{product:?}");
}

#[test]
fn what_is_and_is_not_three_variables() {
    let defs = Definitions::default();
    let read = |f, g| ConstrainedVolume::read(f, g, &defs).unwrap().is_some();
    assert!(read("x + y", "x^2 + y^2 + z^2 = 1"));
    assert!(read("x*y*z", "x = 1"));
    assert!(!read("x + y", "x^2 + y^2 = 1"));
    assert!(!read("x + y", "x^2"));
    assert!(!read("x + y", "z = 1"));
    assert!(!read("z = x*y", "x + y + z = 1"));
}
