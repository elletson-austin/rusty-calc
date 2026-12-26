//! Equilibria of a system in the plane (docs/design/equilibria.md): exact where
//! `solve_stationary` can, else the numeric search; each classified by J's eigenvalues.

use mathcore::{
    Definitions, Eigenvalues, Equilibria, EquilibriumKind, ExactEquilibria, ExactEquilibriumOutcome, Expr,
    Stability, UnstableDimension, compile, parse_definition, parse_ode_with, system_of,
};

const WINDOW: (f64, f64) = (-10.0, 10.0);

fn system(text: &str) -> Equilibria {
    let ode = parse_ode_with(text, &Definitions::default()).unwrap_or_else(|e| panic!("{text}: {e}"));
    Equilibria::new(&ode).unwrap_or_else(|e| panic!("{text}: {e}"))
}

fn exact(text: &str) -> ExactEquilibria {
    match system(text).exact() {
        Ok(mathcore::Verdict::Found(found)) => found.value,
        other => panic!("{text}: {other:?}"),
    }
}

/// How many of an outcome's eigenvalues, which are exact here, are real, and how many aren't.
fn exact_eigen(outcome: &ExactEquilibriumOutcome) -> (usize, usize) {
    let real = |e: &Expr| compile(e, &[]).is_ok_and(|c| c.eval(&[]).is_finite());
    match &outcome.eigen {
        Eigenvalues::Exact(values) => {
            let found = values.iter().filter(|e| real(e)).count();
            (found, values.len() - found)
        }
        Eigenvalues::Approximate(values) => panic!("not exact: {values:?}"),
    }
}

/// The exact points as text with their kinds: `(0, 0): saddle`.
fn listed(text: &str) -> Vec<String> {
    exact(text)
        .points
        .iter()
        .map(|p| {
            let kinds: Vec<&str> = p.outcomes.iter().map(|o| o.kind.label()).collect();
            format!("({}, {}): {}", p.at[0], p.at[1], kinds.join(" or "))
        })
        .collect()
}

#[test]
fn damped_duffing_has_a_saddle_and_two_stable_spirals() {
    // the mockup's system (equilibria.md, decision 5)
    assert_eq!(
        listed("x' = y, y' = x - x^3 - 0.2y"),
        ["(-1, 0): stable spiral", "(0, 0): saddle", "(1, 0): stable spiral"]
    );
    let found = exact("x' = y, y' = x - x^3 - 0.2y");
    assert_eq!(found.method(), "isolation");
    // the saddle's eigenvalues are real, of opposite signs; the spirals' complex
    assert_eq!(exact_eigen(&found.points[1].outcomes[0]), (2, 0));
    assert_eq!(exact_eigen(&found.points[0].outcomes[0]), (0, 2));
}

#[test]
fn every_kind_is_told_by_its_eigenvalues() {
    let kind = |text: &str| exact(text).points[0].outcomes[0].kind;
    assert_eq!(kind("x' = x, y' = -y"), EquilibriumKind::Saddle);
    assert_eq!(kind("x' = -x, y' = -2y"), EquilibriumKind::Node(Stability::Stable));
    assert_eq!(kind("x' = x, y' = 2y"), EquilibriumKind::Node(Stability::Unstable));
    assert_eq!(kind("x' = -x + y, y' = -x - y"), EquilibriumKind::Spiral(Stability::Stable));
    assert_eq!(kind("x' = x + y, y' = -x + y"), EquilibriumKind::Spiral(Stability::Unstable));
    // a repeated eigenvalue is a node
    assert_eq!(kind("x' = -x + y, y' = -y"), EquilibriumKind::Node(Stability::Stable));
}

#[test]
fn a_linear_center_cannot_be_told() {
    // decision 4: purely imaginary eigenvalues; the label says so, and why
    let found = exact("x' = y, y' = -x");
    let outcome = &found.points[0].outcomes[0];
    assert_eq!(outcome.kind, EquilibriumKind::LinearCenter);
    assert_eq!(outcome.kind.label(), "linear center: can't tell");
    assert!(outcome.kind.reason().is_some_and(|r| r.contains("doesn't decide")));
    assert_eq!(exact_eigen(outcome), (0, 2));
    // x' = y, y' = -x^3 - its linearization is degenerate: an eigenvalue 0
    let degenerate = exact("x' = y, y' = -x^3").points[0].outcomes[0].kind;
    assert_eq!(degenerate, EquilibriumKind::Degenerate);
    assert!(degenerate.reason().is_some());
}

#[test]
fn a_pendulum_has_families_of_saddles_and_centers() {
    // x' = y, y' = -sin(x): (πm, 0), a center where m is even, a saddle where it's odd
    let found = exact("x' = y, y' = -sin(x)");
    assert!(found.infinite());
    let kinds: Vec<EquilibriumKind> =
        found.points.iter().flat_map(|p| p.outcomes.iter().map(|o| o.kind)).collect();
    assert!(kinds.contains(&EquilibriumKind::Saddle), "{kinds:?}");
    assert!(kinds.contains(&EquilibriumKind::LinearCenter), "{kinds:?}");
    // in a window the family is enumerated, each point classified at its own index
    let s = system("x' = y, y' = -sin(x)");
    let (points, cut) = s.exact_in_window(&found, &[(-4.0, 4.0), (-1.0, 1.0)]).unwrap();
    assert!(!cut);
    let at: Vec<(f64, EquilibriumKind)> = points.iter().map(|p| (p.at[0], p.kind)).collect();
    assert_eq!(at.len(), 3, "{at:?}");
    for (x, kind) in at {
        let odd = (x / std::f64::consts::PI).round().rem_euclid(2.0) == 1.0;
        assert_eq!(kind, if odd { EquilibriumKind::Saddle } else { EquilibriumKind::LinearCenter });
    }
}

#[test]
fn a_second_order_equation_is_seen_in_its_phase_plane() {
    let s = system("y'' = -y - 0.5y'");
    assert_eq!(s.names, ["y", "y'"]);
    let found = s.exact().unwrap().into_found().unwrap();
    assert_eq!(found.points.len(), 1);
    assert_eq!(found.points[0].outcomes[0].kind, EquilibriumKind::Spiral(Stability::Stable));
}

#[test]
fn a_named_field_is_a_system_and_other_names_work() {
    // R3e: a field is a system; its inputs are the state, whatever they're called
    let (defs, problems) = Definitions::resolve_each(&[parse_definition("F(u, v) = (v, u - u^3)").unwrap()]);
    assert!(problems.iter().all(Option::is_none));
    let s = Equilibria::new(&system_of("F", &defs).unwrap()).unwrap();
    assert_eq!(s.names, ["u", "v"]);
    let kinds: Vec<EquilibriumKind> =
        s.exact().unwrap().into_found().unwrap().points.iter().map(|p| p.outcomes[0].kind).collect();
    assert_eq!(
        kinds,
        [EquilibriumKind::LinearCenter, EquilibriumKind::Saddle, EquilibriumKind::LinearCenter]
    );
}

#[test]
fn the_numeric_search_finds_and_classifies() {
    // no exact method for x' = y, y' = cos(x) - x/3 - y (cos x = x/3 has no formula)
    let s = system("x' = y, y' = cos(x) - x/3 - y");
    assert!(matches!(s.exact(), Ok(mathcore::Verdict::CantTell(_))));
    let found = s.find(&[WINDOW, WINDOW]).unwrap();
    assert!(!found.points.is_empty());
    for p in &found.points {
        assert!(p.at[1].abs() < 1e-9, "{p:?}");
        assert!((p.at[0].cos() - p.at[0] / 3.0).abs() < 1e-9, "{p:?}");
    }
    // the same classification as the exact one where both answer
    let duffing = system("x' = y, y' = x - x^3 - 0.2y");
    let numeric: Vec<EquilibriumKind> =
        duffing.find(&[(-2.0, 2.0), (-2.0, 2.0)]).unwrap().points.iter().map(|p| p.kind).collect();
    let (exact, _) = duffing
        .exact_in_window(&duffing.exact().unwrap().into_found().unwrap(), &[(-2.0, 2.0), (-2.0, 2.0)])
        .unwrap();
    let exact: Vec<EquilibriumKind> = exact.iter().map(|p| p.kind).collect();
    assert_eq!(numeric, exact);
    // a linear center numerically too
    let center = system("x' = y, y' = -x");
    assert_eq!(center.find(&[WINDOW, WINDOW]).unwrap().points[0].kind, EquilibriumKind::LinearCenter);
}

#[test]
fn what_has_no_equilibria_or_is_not_a_planar_system_says_so() {
    assert!(matches!(system("x' = 1, y' = x").exact(), Ok(mathcore::Verdict::None(_))));
    let refused = |text: &str| {
        let ode = parse_ode_with(text, &Definitions::default()).unwrap();
        Equilibria::new(&ode).err().map(|e| e.to_string()).unwrap_or_default()
    };
    assert!(refused("x' = y, y' = -x + t").contains("uses t"));
    assert!(refused("y' = y").contains("two or three variables"));
    // a bad range is an error, not a panic
    assert!(system("x' = y, y' = -x").find(&[(1.0, 0.0), WINDOW]).is_err());
}

#[test]
fn eigen_directions_and_separatrices_of_a_saddle() {
    let s = system("x' = y, y' = x - x^3 - 0.2y");
    let directions = s.directions(&[0.0, 0.0]);
    assert_eq!(directions.len(), 2);
    for d in &directions {
        // J v = λ v
        let j = s.jacobian_at(&[0.0, 0.0]);
        let jv =
            [j[0][0] * d.vector[0] + j[0][1] * d.vector[1], j[1][0] * d.vector[0] + j[1][1] * d.vector[1]];
        assert!((jv[0] - d.value * d.vector[0]).abs() < 1e-9 && (jv[1] - d.value * d.vector[1]).abs() < 1e-9);
    }
    // a spiral has no real directions
    assert!(s.directions(&[1.0, 0.0]).is_empty());
    let others = [vec![-1.0, 0.0], vec![1.0, 0.0]];
    let branches = s.separatrices(&[0.0, 0.0], &others, &[(-2.0, 2.0), (-1.5, 1.5)]);
    assert_eq!(branches.len(), 4);
    assert_eq!(branches.iter().filter(|b| b.stable).count(), 2);
    for b in &branches {
        assert!(b.points.len() > 10, "{b:?}");
        assert!(b.points.len() <= mathcore::MAX_SEPARATRIX_STEPS + 2);
        // the unstable branches end at a spiral (damped: they wind into it); the stable ones
        // come from outside the window
        let end = b.points.last().unwrap();
        if !b.stable {
            let to_spiral =
                others.iter().map(|p| (end[0] - p[0]).hypot(end[1] - p[1])).fold(f64::MAX, f64::min);
            assert!(to_spiral < 0.1, "{end:?}");
        }
    }
    // not a saddle: none
    assert!(s.separatrices(&[1.0, 0.0], &others, &[(-2.0, 2.0), (-1.5, 1.5)]).is_empty());
}

#[test]
fn a_damped_pendulums_separatrices_are_smooth_and_end_in_its_spirals() {
    // the saddle's speed is tiny near it, and the window is wide: the first steps once
    // jumped across the window (dt capped only by the window's side)
    let s = system("p' = q, q' = -sin(p) - q/5");
    let pi = std::f64::consts::PI;
    let others = [[0.0, 0.0], [-2.0 * pi, 0.0], [pi, 0.0], [-3.0 * pi, 0.0]].map(|p: [f64; 2]| p.to_vec());
    let ranges = [(-21.0, 21.0), (-12.0, 12.0)];
    let branches = s.separatrices(&[-pi, 0.0], &others, &ranges);
    assert_eq!(branches.len(), 4);
    let ds = 42.0 / 300.0;
    for branch in &branches {
        assert!(branch.points.len() > 50, "it leaves the saddle: {} points", branch.points.len());
        for pair in branch.points.windows(2) {
            let step = (pair[1][0] - pair[0][0]).hypot(pair[1][1] - pair[0][1]);
            assert!(step <= 10.0 * ds, "a step of {step}");
        }
        let end = branch.points.last().unwrap();
        if !branch.stable {
            let near_spiral =
                [[0.0, 0.0], [-2.0 * pi, 0.0]].iter().any(|p| (end[0] - p[0]).hypot(end[1] - p[1]) < 0.5);
            assert!(near_spiral, "an unstable branch ends in a spiral, not at {end:?}");
        }
    }
}

// ---- three variables ------------------------------------------------------------------

const LORENZ: &str = "x' = 10*(y - x), y' = x*(28 - z) - y, z' = x*y - (8/3)*z";
const BOX: [(f64, f64); 3] = [(-30.0, 30.0), (-30.0, 30.0), (-5.0, 50.0)];

fn found(text: &str, ranges: &[(f64, f64)]) -> Vec<(Vec<f64>, EquilibriumKind)> {
    system(text).find(ranges).unwrap().points.into_iter().map(|p| (p.at, p.kind)).collect()
}

#[test]
fn lorenz_has_a_saddle_between_two_saddle_foci() {
    // Strogatz §9.2: the origin a saddle with a one-dimensional unstable manifold, C± =
    // (±√(b(r − 1)), ±√(b(r − 1)), r − 1) with a two-dimensional one for r = 28
    let points = found(LORENZ, &BOX);
    let c = (8.0f64 / 3.0 * 27.0).sqrt();
    let expected = [
        ([-c, -c, 27.0], EquilibriumKind::SaddleFocus(UnstableDimension::Two)),
        ([0.0, 0.0, 0.0], EquilibriumKind::SpaceSaddle(UnstableDimension::One)),
        ([c, c, 27.0], EquilibriumKind::SaddleFocus(UnstableDimension::Two)),
    ];
    assert_eq!(points.len(), 3, "{points:?}");
    for ((at, kind), (want, want_kind)) in points.iter().zip(expected) {
        assert!(at.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-9), "{at:?} {want:?}");
        assert_eq!(*kind, want_kind, "{at:?}");
    }
    // the origin's eigenvalues: −b, and (−(σ+1) ± √((σ+1)² + 4σ(r−1)))/2
    let values = system(LORENZ).eigenvalues_at(&[0.0, 0.0, 0.0]);
    let root = (121.0f64 + 40.0 * 27.0).sqrt();
    let want = [(-11.0 - root) / 2.0, -8.0 / 3.0, (-11.0 + root) / 2.0];
    for ((re, im), want) in values.iter().zip(want) {
        assert!((re - want).abs() < 1e-9 && *im == 0.0, "{values:?}");
    }
    // below r = 1 the origin is all there is, and stable
    let calm = found("x' = 10*(y - x), y' = x*(0.5 - z) - y, z' = x*y - (8/3)*z", &BOX);
    assert_eq!(calm, [(vec![0.0, 0.0, 0.0], EquilibriumKind::Node(Stability::Stable))]);
}

#[test]
fn every_kind_in_space_is_told_by_its_eigenvalues() {
    use EquilibriumKind::{Degenerate, FocusNode, ImaginaryPair, Node, SaddleFocus, SpaceSaddle};
    use Stability::{Stable, Unstable};
    use UnstableDimension::{One, Two};
    let cube = [(-2.0, 2.0); 3];
    let cases = [
        ("x' = -x, y' = -2y, z' = -3z", Node(Stable)),
        ("x' = x, y' = 2y, z' = 3z", Node(Unstable)),
        // repeated: J = -I, and a Jordan block
        ("x' = -x, y' = -y, z' = -z", Node(Stable)),
        ("x' = -x + y, y' = -y + z, z' = -z", Node(Stable)),
        ("x' = -x + y, y' = -x - y, z' = -z", FocusNode(Stable)),
        ("x' = x + y, y' = -x + y, z' = 2z", FocusNode(Unstable)),
        ("x' = x, y' = -y, z' = -2z", SpaceSaddle(One)),
        ("x' = x, y' = 2y, z' = -z", SpaceSaddle(Two)),
        ("x' = -x + y, y' = -x - y, z' = z", SaddleFocus(One)),
        ("x' = x + y, y' = -x + y, z' = -z", SaddleFocus(Two)),
        ("x' = y, y' = -x, z' = -z", ImaginaryPair),
        ("x' = x, y' = y, z' = -z^3", Degenerate),
    ];
    for (text, kind) in cases {
        let points = found(text, &cube);
        assert_eq!(points.len(), 1, "{text}: {points:?}");
        assert_eq!(points[0].1, kind, "{text}");
    }
    assert_eq!(ImaginaryPair.label(), "imaginary pair: can't tell");
    assert!(ImaginaryPair.reason().is_some_and(|r| r.contains("doesn't decide")));
}

#[test]
fn a_third_order_equation_has_equilibria_in_its_phase_space() {
    let s = system("y''' = -y'' - 2y' - y + y^3");
    assert_eq!(s.names, ["y", "y'", "y''"]);
    let at: Vec<f64> = s.find(&[(-2.0, 2.0); 3]).unwrap().points.iter().map(|p| p.at[0]).collect();
    assert_eq!(at.len(), 3, "{at:?}");
}

#[test]
fn a_saddle_in_space_has_its_one_dimensional_manifold_traced() {
    let s = system(LORENZ);
    let points = s.find(&BOX).unwrap().points;
    let others: Vec<Vec<f64>> = vec![points[0].at.clone(), points[2].at.clone()];
    // the origin: the unstable manifold is the curve (both branches go out along it)
    let branches = s.separatrices(&[0.0, 0.0, 0.0], &others, &BOX);
    assert_eq!(branches.len(), 2);
    for b in &branches {
        assert!(!b.stable);
        assert!(b.points.len() > 100 && b.points.len() <= mathcore::MAX_SEPARATRIX_STEPS + 2);
    }
    // C+: the unstable manifold is a surface, so the curve traced is the stable one
    let branches = s.separatrices(&points[2].at, &others[..1], &BOX);
    assert_eq!(branches.len(), 2);
    assert!(branches.iter().all(|b| b.stable));
    // J v = λ v at the origin
    let j = s.jacobian_at(&[0.0, 0.0, 0.0]);
    let directions = s.directions(&[0.0, 0.0, 0.0]);
    assert_eq!(directions.len(), 3);
    for d in directions {
        for (row, v) in j.iter().zip(&d.vector) {
            let jv: f64 = row.iter().zip(&d.vector).map(|(a, b)| a * b).sum();
            assert!((jv - d.value * v).abs() < 1e-9, "{d:?}");
        }
    }
}

#[test]
fn lorenz_is_solved_exactly_over_all_of_space() {
    let found = exact(LORENZ);
    assert_eq!(found.method(), "isolation");
    let listed: Vec<String> = listed(LORENZ);
    assert_eq!(listed.len(), 3, "{listed:?}");
    let points: Vec<(String, EquilibriumKind)> = found
        .points
        .iter()
        .map(|p| (format!("{}, {}, {}", p.at[0], p.at[1], p.at[2]), p.outcomes[0].kind))
        .collect();
    assert_eq!(
        points,
        [
            ("-6*sqrt(2), -6*sqrt(2), 27".to_string(), EquilibriumKind::SaddleFocus(UnstableDimension::Two)),
            ("0, 0, 0".to_string(), EquilibriumKind::SpaceSaddle(UnstableDimension::One)),
            ("6*sqrt(2), 6*sqrt(2), 27".to_string(), EquilibriumKind::SaddleFocus(UnstableDimension::Two)),
        ]
    );
    // the origin's eigenvalues are quadratic surds; C±'s are a cubic's, so numbers
    assert_eq!(exact_eigen(&found.points[1].outcomes[0]), (3, 0));
    let Eigenvalues::Approximate(values) = &found.points[2].outcomes[0].eigen else { panic!() };
    assert!((values[0].0 + 13.854_578).abs() < 1e-5 && (values[1].1.abs() - 10.194_505).abs() < 1e-5);
    // the window keeps them with their kinds
    let (drawn, cut) = system(LORENZ).exact_in_window(&found, &BOX).unwrap();
    assert!(!cut);
    let kinds: Vec<EquilibriumKind> = drawn.iter().map(|p| p.kind).collect();
    let numeric: Vec<EquilibriumKind> =
        system(LORENZ).find(&BOX).unwrap().points.iter().map(|p| p.kind).collect();
    assert_eq!(kinds, numeric);
}

#[test]
fn the_exact_kind_in_space_is_the_searchs() {
    for text in [
        "x' = x - y*z, y' = y - x*z, z' = z - x*y",
        "x' = x*(1-x-y), y' = y*(1-y-z), z' = z*(1-z-x)",
        "x' = y - x, y' = x*(2 - z) - y, z' = x*y - z",
        "x' = y, y' = z, z' = -z - 2y - x + x^3",
    ] {
        let s = system(text);
        let found = s.exact().unwrap().into_found().unwrap_or_else(|| panic!("{text}"));
        let box3 = [(-3.0, 3.0); 3];
        let (drawn, _) = s.exact_in_window(&found, &box3).unwrap();
        let searched = s.find(&box3).unwrap().points;
        assert_eq!(drawn.len(), searched.len(), "{text}");
        for p in &searched {
            let same = drawn.iter().find(|q| q.at.iter().zip(&p.at).all(|(a, b)| (a - b).abs() < 1e-6));
            assert_eq!(same.map(|q| q.kind), Some(p.kind), "{text}: {:?}", p.at);
        }
    }
    // a family in three indices
    let waves = exact("x' = sin(y), y' = sin(z), z' = sin(x)");
    assert!(waves.infinite());
    assert_eq!(waves.points[0].indices.len(), 3);
    // no exact method: can't tell, and the search answers
    assert!(matches!(system("x' = y, y' = z, z' = cos(x) - x").exact(), Ok(mathcore::Verdict::CantTell(_))));
}
