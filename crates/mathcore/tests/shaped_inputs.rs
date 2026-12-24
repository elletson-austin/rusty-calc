//! Shaped inputs (R3g, docs/design/r3-typed-results.md): a function giving a matrix
//! (`R(theta) = [[…]]`), a function of a matrix whose size each call gives (`f(A) =
//! det(A)`), and a named surface (`S(u, v) = (…, …, …)`).

use mathcore::{
    Definitions, Expr, formula_type, parse_definition, parse_matrix, parse_named_surface, parse_shaped,
    parse_with, simplify,
};

fn defs(lines: &[&str]) -> Definitions {
    let parsed: Vec<_> = lines.iter().map(|l| parse_definition(l).expect("a definition")).collect();
    Definitions::new(&parsed).expect("the definitions resolve")
}

fn refused(lines: &[&str]) -> String {
    let parsed: Vec<_> = lines.iter().map(|l| parse_definition(l).expect("a definition")).collect();
    Definitions::new(&parsed).expect_err("refused").to_string()
}

/// `text` worked out against `d`, simplified.
fn worked(text: &str, d: &Definitions) -> Expr {
    simplify(&parse_with(text, d).unwrap_or_else(|e| panic!("{text}: {e}"))).expr
}

fn ty(d: &Definitions, name: &str) -> String {
    d.type_of(name).expect("defined").to_string()
}

const ROTATION: &str = "R(theta) = [[cos(theta), -sin(theta)], [sin(theta), cos(theta)]]";

#[test]
fn a_function_giving_a_matrix_is_evaluated_to_one() {
    // the user's example (2026-12-11), and a parameter that isn't theta
    let d = defs(&[ROTATION, "v = vector(1, 0)", "Q(s) = [[s, 0], [0, 2*s]]"]);
    assert_eq!(ty(&d, "R"), "ℝ → ℝ^(2×2)");
    assert_eq!(ty(&d, "Q"), "ℝ → ℝ^(2×2)");
    let turned = parse_shaped("R(pi/2)*v", &d).unwrap().expect("a vector");
    assert_eq!(turned.parts(), [Expr::int(0), Expr::int(1)]);
    let m = parse_matrix("Q(3)", &d).unwrap().expect("a matrix");
    assert_eq!(m.rows()[1][1], Expr::int(6));
    assert_eq!(worked("det(Q(3))", &d), Expr::int(18));
    // named, it is a constant matrix
    let named = defs(&[ROTATION, "M = R(pi)"]);
    assert_eq!(ty(&named, "M"), "ℝ^(2×2)");
    // a row's type
    assert_eq!(formula_type("R(pi/4)", &d).unwrap().to_string(), "ℝ^(2×2)");
    assert_eq!(formula_type("R(pi/4)*v", &d).unwrap().to_string(), "ℝ²");
}

#[test]
fn a_function_giving_a_matrix_says_what_it_is_where_a_number_is_wanted() {
    let d = defs(&[ROTATION]);
    let error = parse_with("R(1) + 1", &d).unwrap_err().to_string();
    assert!(error.contains("R(…) is a matrix, not a number"), "{error}");
    let error = parse_matrix("R(1, 2)", &d).unwrap_err().to_string();
    assert!(error.contains("R(…) needs a point of ℝ"), "{error}");
    let error = refused(&["Q(s) = [[s, q]]"]);
    assert!(error.contains("unknown variable(s) q"), "{error}");
}

#[test]
fn a_function_of_a_matrix_takes_its_size_from_the_call() {
    let d = defs(&["f(A) = det(A)", "B = [[2, 0, 0], [0, 3, 0], [0, 0, 4]]", "g(A, s) = s*A[1, 2] + det(A)"]);
    assert_eq!(ty(&d, "f"), "ℝ^(n×n) → ℝ");
    assert_eq!(ty(&d, "g"), "ℝ^(n×n) × ℝ → ℝ");
    assert_eq!(worked("f([[1, 2], [3, 4]])", &d), Expr::int(-2));
    assert_eq!(worked("f(B)", &d), Expr::int(24));
    assert_eq!(worked("f([[5]])", &d), Expr::int(5));
    assert_eq!(worked("g([[1, 2], [3, 4]], 10)", &d), Expr::int(18));
    // a variable in an argument is never taken for a parameter
    let mixed = worked("g([[s, 1], [0, s]], 2)", &defs(&["g(A, s) = s*A[1, 2] + det(A)"]));
    assert_eq!(mixed, worked("2 + s^2", &Definitions::default()));
    // a formula row's type, and a graph through it
    assert_eq!(formula_type("f([[1, 2], [3, 4]])", &d).unwrap().to_string(), "ℝ");
    assert_eq!(formula_type("y = f([[x, 1], [1, x]])", &d).unwrap().to_string(), "ℝ → ℝ");
}

#[test]
fn a_function_of_a_matrix_says_what_doesnt_fit() {
    let d = defs(&["f(A) = det(A)", "h(A) = A[3, 3]"]);
    let error = parse_with("f([[1, 2, 3], [4, 5, 6]])", &d).unwrap_err().to_string();
    assert!(error.contains("f(…) needs a square matrix ℝ^(n×n) for A; the argument is ℝ^(2×3)"), "{error}");
    let error = parse_with("f(2)", &d).unwrap_err().to_string();
    assert!(error.contains("the argument is ℝ"), "{error}");
    let error = parse_with("f([[1]], 2)", &d).unwrap_err().to_string();
    assert!(error.contains("f() takes 1 argument(s), not 2"), "{error}");
    let error = parse_with("h([[1, 2], [3, 4]])", &d).unwrap_err().to_string();
    assert!(error.contains("In h(…)") && error.contains("no entry A[3, 3]"), "{error}");
    assert_eq!(worked("h([[1, 0, 0], [0, 1, 0], [0, 0, 7]])", &d), Expr::int(7));
    // a number or a square matrix its size comes out, so far (a 1×1 matrix of a
    // 2×2 doesn't); and only its parameters go in
    let error = refused(&["k(A) = [[A[1, 1]]]"]);
    assert!(error.contains("gives a number or a square matrix its size so far"), "{error}");
    let error = refused(&["k(A) = det(A) + q"]);
    assert!(error.contains("unknown variable(s) q"), "{error}");
    let error = refused(&["k(A) = A[9, 1]"]); // the reader says it
    assert!(error.contains("from 1 to 8"), "{error}");
}

#[test]
fn a_named_surface_is_typed_called_and_drawn_over_its_uv_square() {
    let d = defs(&["S(a, b) = (cos(a)*sin(b), sin(a)*sin(b), cos(b))"]);
    assert_eq!(ty(&d, "S"), "ℝ² → ℝ³");
    let point = parse_shaped("S(0, pi/2)", &d).unwrap().expect("a point");
    let parts: Vec<Expr> = point.parts().iter().map(|p| simplify(p).expr).collect();
    assert_eq!(parts, [Expr::int(1), Expr::int(0), Expr::int(0)]);
    assert_eq!(worked("S(0, pi/2).x", &d), Expr::int(1));
    let surface = parse_named_surface("S", &d).expect("a named surface").unwrap();
    assert_eq!(surface.text, "S");
    let [x, y, z] = surface.point(0.0, std::f64::consts::FRAC_PI_2);
    assert!((x - 1.0).abs() < 1e-12 && y.abs() < 1e-12 && z.abs() < 1e-12, "{x}, {y}, {z}");
    let half = parse_named_surface("S for u from 0 to pi", &d).expect("a named surface").unwrap();
    assert_eq!(half.u_range, (0.0, std::f64::consts::PI));
    assert_eq!(formula_type("S for u from 0 to pi", &d).unwrap().to_string(), "ℝ² → ℝ³");
    assert!(parse_named_surface("T", &d).is_none());
    // not a field: no field operation fits it
    let error = parse_with("div(S)", &d).unwrap_err().to_string();
    assert!(error.contains("div needs a field"), "{error}");
}

#[test]
fn a_named_surfaces_parameters_are_its_own_whatever_u_and_v_are() {
    // `v` defined elsewhere (a vector, a number) doesn't reach into S's drawing
    let d = defs(&["v = 3", "u = 1", "S(a, b) = (a, b, a*b)"]);
    let surface = parse_named_surface("S", &d).expect("a named surface").unwrap();
    let [x, y, z] = surface.point(2.0, 5.0);
    assert_eq!((x, y, z), (2.0, 5.0, 10.0));
}

#[test]
fn a_fields_value_at_a_point_is_a_vector() {
    // as S(0, pi/2) of a named surface is a point (R3g's follow-up, the user's call)
    let d = defs(&["F(x, y) = (y, x - x^3)", "G(x, y, z) = (-y, x, z^2)", "v = F(1, 2)"]);
    let value = parse_shaped("F(2, 1)", &d).unwrap().expect("a vector");
    assert_eq!(value.tag(), mathcore::Tag::Vector);
    let parts: Vec<Expr> = value.parts().iter().map(|p| simplify(p).expr).collect();
    assert_eq!(parts, [Expr::int(1), Expr::int(-6)]);
    let value = parse_shaped("G(1, 2, 3)", &d).unwrap().expect("a vector");
    assert_eq!(value.parts().len(), 3);
    assert_eq!(ty(&d, "v"), "ℝ²");
    assert_eq!(d.shaped("v").map(mathcore::Shaped::tag), Some(mathcore::Tag::Vector));
    // vector arithmetic with it, and its components
    let sum = parse_shaped("F(1, 2) + vector(1, 1)", &d).unwrap().expect("a vector");
    let parts: Vec<Expr> = sum.parts().iter().map(|p| simplify(p).expr).collect();
    assert_eq!(parts, [Expr::int(3), Expr::int(1)]);
    assert_eq!(worked("F(1, 2).x", &d), Expr::int(2));
    // the wrong number of arguments says so
    let error = parse_shaped("F(1, 2, 3)", &d).unwrap_err().to_string();
    assert!(error.contains("F"), "{error}");
}

#[test]
fn a_function_of_a_matrix_can_give_a_square_matrix_its_size() {
    // g(A) = transpose(A)*A: ℝ^(n×n) → ℝ^(n×n), its size taken from the call as f(A)'s
    let d = defs(&["g(A) = transpose(A)*A", "s(A, t) = A + t*transpose(A)", "f(A) = det(A)"]);
    assert_eq!(ty(&d, "g"), "ℝ^(n×n) → ℝ^(n×n)");
    assert_eq!(ty(&d, "s"), "ℝ^(n×n) × ℝ → ℝ^(n×n)");
    let entries = |text: &str| -> Vec<Vec<Expr>> {
        let m = parse_matrix(text, &d).unwrap_or_else(|e| panic!("{text}: {e}")).expect("a matrix");
        m.rows().iter().map(|row| row.iter().map(|e| simplify(e).expr).collect()).collect()
    };
    let int = Expr::int;
    assert_eq!(entries("g([[1, 2], [3, 4]])"), [[int(10), int(14)], [int(14), int(20)]]);
    assert_eq!(entries("g([[1, 0, 0], [0, 2, 0], [0, 0, 3]])")[2][2], int(9), "any size");
    assert_eq!(entries("s([[0, 1], [0, 0]], 2)"), [[int(0), int(1)], [int(2), int(0)]]);
    // a matrix value: inside det, a function of matrices, and matrix products
    assert_eq!(worked("det(g([[1, 2], [3, 4]]))", &d), int(4));
    assert_eq!(worked("f(g([[1, 2], [3, 4]]))", &d), int(4));
    assert_eq!(entries("g([[1, 2], [3, 4]])*[[1, 0], [0, 0]]"), [[int(10), int(0)], [int(14), int(0)]]);
    // in a scalar formula it says it's a matrix; a non-square argument says what it needs
    let error = parse_with("g([[1, 2], [3, 4]]) + 1", &d).unwrap_err().to_string();
    assert!(error.contains("g(…) is a matrix, not a number"), "{error}");
    let error = parse_matrix("g([[1, 2, 3]])", &d).unwrap_err().to_string();
    assert!(error.contains("needs a square matrix ℝ^(n×n) for A"), "{error}");
}

#[test]
fn an_ordinary_function_takes_a_matrixs_shape_from_the_call_site() {
    // R3g (the user, 2026-12-11): g(A) = A*A shows no matrix in its body, so it's typed
    // ℝ → ℝ; called with a square matrix, its body is worked out with A that matrix
    let d = defs(&["g(A) = A*A", "s(A, t) = t*A + A^2", "h(A) = sin(A)", "k(A) = A + 1", "q(A) = A*A"]);
    assert_eq!(ty(&d, "g"), "ℝ → ℝ");
    assert_eq!(worked("g(3)", &d), Expr::int(9));
    let entries = |text: &str| -> Vec<Vec<Expr>> {
        let m = parse_matrix(text, &d).unwrap_or_else(|e| panic!("{text}: {e}")).expect("a matrix");
        m.rows().iter().map(|row| row.iter().map(|e| simplify(e).expr).collect()).collect()
    };
    let int = Expr::int;
    assert_eq!(entries("g([[1, 2], [3, 4]])"), [[int(7), int(10)], [int(15), int(22)]]);
    assert_eq!(entries("g([[0, 1, 0], [0, 0, 1], [0, 0, 0]])")[0][2], int(1), "any size");
    assert_eq!(entries("s([[1, 0], [0, 2]], 3)"), [[int(4), int(0)], [int(0), int(10)]]);
    assert_eq!(worked("det(g([[1, 2], [3, 4]]))", &d), int(4));
    assert_eq!(entries("q(g([[1, 1], [0, 1]]))"), [[int(1), int(4)], [int(0), int(1)]]);
    // a body that doesn't work for a matrix says why, at the call
    let error = parse_matrix("h([[1, 2], [3, 4]])", &d).unwrap_err().to_string();
    assert!(error.contains("In h(…)"), "{error}");
    let error = parse_matrix("k([[1, 2], [3, 4]])", &d).unwrap_err().to_string();
    assert!(error.contains("In k(…)"), "{error}");
    let error = parse_matrix("g([[1, 2, 3]])", &d).unwrap_err().to_string();
    assert!(error.contains("takes a number or a square matrix for A; the argument is ℝ^(1×3)"), "{error}");
}

#[test]
fn diff_of_a_function_giving_a_matrix_is_entrywise() {
    // the open item in derivatives.md: d/dθ of R(θ) : ℝ → ℝ^(2×2)
    let d = defs(&[ROTATION]);
    let entries = |text: &str, d: &Definitions| -> Vec<Vec<Expr>> {
        let m = parse_matrix(text, d).unwrap_or_else(|e| panic!("{text}: {e}")).expect("a matrix");
        m.rows().iter().map(|row| row.iter().map(|e| simplify(e).expr).collect()).collect()
    };
    let at = |text: &str| simplify(&parse_with(text, &d).unwrap()).expr;
    let (neg_sin, neg_cos, cos) = (at("-sin(theta)"), at("-cos(theta)"), at("cos(theta)"));
    assert_eq!(
        entries("diff(R, theta)", &d),
        [[neg_sin.clone(), neg_cos], [cos, neg_sin]],
        "d/dθ of each entry, arranged like R"
    );
    // named, it is typed ℝ → ℝ^(2×2) like R itself: a partial can still depend on the other
    // parameters, so its inputs are all of R's, not just the one `diff` was taken in
    let named = defs(&["W(a, b) = [[a*b, a], [b, a + b]]", "dW = diff(W, a)"]);
    assert_eq!(ty(&named, "dW"), "ℝ² → ℝ^(2×2)");
    let b = simplify(&parse_with("b", &named).unwrap()).expr;
    let int = Expr::int;
    assert_eq!(entries("dW", &named), [[b, int(1)], [int(0), int(1)]]);
}

#[test]
fn diff_of_a_matrix_function_needs_one_of_its_own_parameters() {
    // never guessed: `s` isn't R's parameter, so this is refused rather than taken as 0
    let d = defs(&[ROTATION]);
    let error = parse_matrix("diff(R, s)", &d).unwrap_err().to_string();
    assert!(error.contains("diff(R, s) needs s to be one of R's parameters (theta)"), "{error}");
}
