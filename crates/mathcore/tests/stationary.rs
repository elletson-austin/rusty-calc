//! Exact critical points (docs/design/critical-points.md, "Exact critical points"):
//! resultants, and ∇f = 0 solved by isolation and resultants.

use mathcore::{
    CriticalSurface, ExactCritical, Expr, Extremum, Verdict, diff, expand, parse, parse_equation, resultant,
    simplify, solve_stationary, solve_stationary3,
};

fn exact(f: &str) -> Verdict<ExactCritical> {
    CriticalSurface::new(&parse_equation(&format!("z = {f}")).unwrap()).unwrap().exact().unwrap()
}

/// The critical points found, every one.
fn found(f: &str) -> ExactCritical {
    match exact(f) {
        Verdict::Found(found) => found.value,
        other => panic!("{f}: {other:?}"),
    }
}

/// The test's answer as a word: `Max`, or `Fails` where it can't tell.
fn word(verdict: &Verdict<Extremum>) -> String {
    verdict.found().map_or("Fails".to_string(), |v| format!("{v:?}"))
}

/// Each point as `(x, y) verdicts`, in the order given.
fn points(f: &str) -> Vec<String> {
    found(f)
        .points
        .iter()
        .map(|p| {
            let words: Vec<String> =
                p.outcomes.iter().map(|o| format!("{} {}", o.value, word(&o.verdict))).collect();
            format!("({}, {}) {}", p.at[0], p.at[1], words.join("/"))
        })
        .collect()
}

/// A resultant is only fixed up to sign: compare as polynomials, either sign.
fn same_up_to_sign(got: &Expr, want: &str) {
    let want = parse(want).unwrap();
    let flat = |e: &Expr| simplify(&expand(e).unwrap()).expr;
    let (got, want) = (flat(got), flat(&want));
    assert!(got == want || got == flat(&Expr::negate(want.clone())), "{got} is not ±({want})");
}

#[test]
fn known_resultants() {
    let r = |f: &str, g: &str, v: &str| resultant(&parse(f).unwrap(), &parse(g).unwrap(), v).unwrap();
    same_up_to_sign(&r("x^2 - y", "y^2 - x", "y"), "x^4 - x");
    same_up_to_sign(&r("x^2 - y", "y^2 - x", "x"), "y^4 - y");
    // Res(a·y + b, c·y + d) = a·d − b·c
    same_up_to_sign(&r("a*y + b", "c*y + d", "y"), "a*d - b*c");
    // x² + y² − 1 and x − y share a y where 2x² = 1
    same_up_to_sign(&r("x^2 + y^2 - 1", "x - y", "y"), "2*x^2 - 1");
    // the discriminant: Res(y² + b·y + c, 2y + b) = −(b² − 4c) up to sign
    same_up_to_sign(&r("y^2 + b*y + c", "2*y + b", "y"), "b^2 - 4*c");
    // a common factor: 0
    assert_eq!(simplify(&r("(y - 1)*(y - x)", "(y - 1)*(y + x)", "y")).expr, Expr::int(0));
    // a constant in y: its power
    same_up_to_sign(&r("x + 1", "y^2 + y", "y"), "(x + 1)^2");
}

#[test]
fn a_resultant_over_the_degree_limit_is_refused() {
    let big = (0..=7).map(|k| format!("x^{k}*y^{k}")).collect::<Vec<_>>().join(" + ");
    assert!(resultant(&parse(&big).unwrap(), &parse(&big.replace('+', "-")).unwrap(), "y").is_err());
    assert!(resultant(&parse("sin(y) + x").unwrap(), &parse("y").unwrap(), "y").is_err());
}

#[test]
fn a_cubic_with_a_saddle_and_a_minimum() {
    assert_eq!(points("x^3 - 3*x*y + y^3"), ["(0, 0) 0 Saddle", "(1, 1) -1 Min"]);
    assert_eq!(found("x^3 - 3*x*y + y^3").method(), "isolation");
}

#[test]
fn a_paraboloid_bowl() {
    assert_eq!(points("x^2 + y^2 - 2*x"), ["(1, 0) -1 Min"]);
}

#[test]
fn x4_y4_minus_4xy_has_three_points() {
    assert_eq!(points("x^4 + y^4 - 4*x*y"), ["(-1, -1) -2 Min", "(0, 0) 0 Saddle", "(1, 1) -2 Min"]);
}

#[test]
fn resultants_solve_what_isolation_cannot() {
    let found = found("x^3*y + x*y^3 - x*y");
    assert!(found.methods.resultants && found.methods.isolation);
    assert_eq!(found.points.len(), 9);
    let at_half =
        found.points.iter().find(|p| p.at[0] == parse("0.5").unwrap() && p.at[1] == parse("-0.5").unwrap());
    let at_half = at_half.expect("(1/2, -1/2) is critical");
    assert_eq!(at_half.outcomes[0].verdict.found(), Some(&Extremum::Max));
}

#[test]
fn sine_times_sine_is_two_families() {
    let found = found("sin(x)*sin(y)");
    assert!(found.infinite());
    assert_eq!(found.points.len(), 2);
    assert_eq!(found.points[0].indices, ["k", "m"]);
    // maxima and minima alternate in the indices; the saddles are one
    let verdicts: Vec<String> = found.points[1].outcomes.iter().map(|o| word(&o.verdict)).collect();
    assert_eq!(verdicts, ["Max", "Min"]);
    assert_eq!(found.points[0].outcomes.len(), 1);
}

#[test]
fn a_product_times_a_gaussian_is_exact() {
    // x·y·e^(−x²−y²): the factors split, the exponential is never 0
    let found = found("x*y*exp(-x^2 - y^2)");
    assert_eq!(found.points.len(), 5);
    assert_eq!(
        found.points.iter().filter(|p| p.outcomes[0].verdict.found() == Some(&Extremum::Saddle)).count(),
        1
    );
}

#[test]
fn what_has_no_exact_method_is_an_error() {
    // a curve of critical points
    assert!(matches!(exact("x^2*y^2"), Verdict::CantTell(_)));
    // x twice in a sine
    assert!(matches!(exact("x^2 + y^2 - 2*x + sin(x*y)/10"), Verdict::CantTell(_)));
    // an irreducible quartic in the one-variable step
    assert!(matches!(exact("x^5 - 5*x^2 - 5*x + y^2"), Verdict::CantTell(_)));
    // a parameter
    let f = parse("a*x^2 + y^2").unwrap();
    assert!(solve_stationary(&diff(&f, "x").unwrap(), &diff(&f, "y").unwrap(), ["x", "y"]).is_err());
}

#[test]
fn no_critical_points_is_an_answer() {
    assert!(matches!(exact("x + y"), Verdict::None(_)));
    // the one stationary point is outside the domain
    assert!(matches!(exact("1/(x^2 + y^2)"), Verdict::None(_)));
}

#[test]
fn a_test_that_fails_says_so() {
    assert_eq!(points("x^4 + y^4"), ["(0, 0) 0 Fails"]);
}

/// The solutions of equations in x, y, z, as `(x, y, z)` texts in sorted order.
fn triples(equations: &[&str]) -> Vec<String> {
    let equations: Vec<Expr> = equations.iter().map(|e| parse(e).unwrap()).collect();
    let mut found: Vec<String> = solve_stationary3(&equations, ["x", "y", "z"])
        .unwrap_or_else(|why| panic!("{equations:?}: {why:?}"))
        .points
        .iter()
        .map(|[x, y, z]| format!("({x}, {y}, {z})"))
        .collect();
    found.sort();
    found
}

#[test]
fn three_equations_in_three_unknowns() {
    // ∇(x² + y² + z² − 2xyz) = 0: the origin and four points (±1 each, product 1)
    let found = triples(&["2*x - 2*y*z", "2*y - 2*x*z", "2*z - 2*x*y"]);
    assert_eq!(found, ["(-1, -1, 1)", "(-1, 1, -1)", "(0, 0, 0)", "(1, -1, -1)", "(1, 1, 1)"]);
    // linear
    assert_eq!(triples(&["x + y + z - 6", "x - y", "z - 2*y + 1"]), ["(1.75, 1.75, 2.5)"]);
    // no solutions, and unknowns apart
    assert!(triples(&["x^2 + 1", "y - 1", "z - 1"]).is_empty());
    assert_eq!(triples(&["x^2 - 1", "y - x", "z^2 - 4*z"]).len(), 4);
}

#[test]
fn four_equations_the_fourth_is_checked() {
    // Lagrange for x + y + z on the unit sphere: the three cross products and the sphere
    let found = triples(&["2*z - 2*y", "2*z - 2*x", "2*y - 2*x", "x^2 + y^2 + z^2 - 1"]);
    assert_eq!(found.len(), 2, "{found:?}");
    // xy on the sphere: the factors of y² − x² split into cases
    let found = triples(&["2*y^2 - 2*x^2", "2*y*z", "-2*x*z", "x^2 + y^2 + z^2 - 1"]);
    assert_eq!(found.len(), 6, "{found:?}");
    // an equation that holds everywhere takes no part
    assert_eq!(triples(&["0", "x - 1", "y - 2", "z - 3"]), ["(1, 2, 3)"]);
}

#[test]
fn a_curve_of_solutions_cannot_be_told() {
    for equations in [["x - y", "y - x", "z"], ["x*y", "x*z", "y*z"]] {
        let equations: Vec<Expr> = equations.iter().map(|e| parse(e).unwrap()).collect();
        assert!(solve_stationary3(&equations, ["x", "y", "z"]).is_err(), "{equations:?}");
    }
}

/// An irreducible cubic's roots, by the cubic formula (C4m), are points like any other.
#[test]
fn a_cubics_roots_are_critical_points() {
    assert_eq!(
        points("x^4 - 6*x^2 + 4*x + y^2")
            .iter()
            .map(|p| p.split(") ").next().unwrap().to_string())
            .collect::<Vec<_>>(),
        ["(2*cos(8*pi/9), 0", "(2*cos(4*pi/9), 0", "(2*cos(2*pi/9), 0"]
    );
}

/// Two factors crossing at a cubic's root find that point as (r, r) and as (r, r³ − 2r + 1),
/// which nothing can see are one: can't tell, not the point twice.
#[test]
fn a_point_in_two_forms_is_not_listed_twice() {
    let p = parse("(y - x)*(y - x^3 + 2*x - 1)").unwrap();
    let q = parse("x^3 - 3*x + 1").unwrap();
    assert!(solve_stationary(&p, &q, ["x", "y"]).is_err());
}
