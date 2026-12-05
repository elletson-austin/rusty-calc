//! D2 (docs/design/derivatives.md, decision 6): every derivative operation has a Direct and a
//! Jacobian path; both give the same answer, and `jacobian(…)` is a matrix value.

use mathcore::{
    Definition, Definitions, Operation, Path, Where, compile, curl_at, curl_formula, directional_at,
    divergence_at, divergence_formula, gradient_at, gradient_formula, hessian_det_formula, hessian_formula,
    jacobian_at, parse, parse_matrix, parse_with, path, tangent_at,
};

fn vars(names: &[&str]) -> Vec<String> {
    names.iter().map(ToString::to_string).collect()
}

fn exprs(texts: &[&str]) -> Vec<mathcore::Expr> {
    texts.iter().map(|t| parse(t).unwrap()).collect()
}

fn defs(texts: &[&str]) -> Definitions {
    let list: Vec<Definition> = texts.iter().map(|t| mathcore::parse_definition(t).unwrap()).collect();
    let (defs, problems) = Definitions::resolve_each(&list);
    assert!(problems.iter().all(Option::is_none));
    defs
}

fn matrix(text: &str, d: &Definitions) -> String {
    parse_matrix(text, d).unwrap_or_else(|e| panic!("{text}: {e}")).expect(text).to_string()
}

fn strings(list: &[mathcore::Expr]) -> Vec<String> {
    list.iter().map(ToString::to_string).collect()
}

#[test]
fn a_jacobian_is_a_matrix_with_the_guards_of_every_entry() {
    let d = defs(&["F(x, y) = (x^2*y, x + sin(y))", "G(x, y) = (x^2/x, y)"]);
    assert_eq!(matrix("jacobian(F)", &d), "[[2*x*y, x^2], [1, cos(y)]]");
    assert_eq!(matrix("jacobian(x^2*y, x + sin(y), x, y)", &d), "[[2*x*y, x^2], [1, cos(y)]]");
    assert_eq!(matrix("jacobian(G)", &d), "[[1, 0], [0, 1]] {x ≠ 0}");
    assert_eq!(matrix("jacobian(x*y, x, y)", &d), "[[y, x]]");
    // a value like any matrix: det, a product, a power
    assert_eq!(parse_with("det(jacobian(F))", &d).unwrap().to_string().replace(" ", ""), "-x^2+2*x*y*cos(y)");
    assert_eq!(matrix("jacobian(G)*jacobian(G)", &d), "[[1, 0], [0, 1]] {x ≠ 0}");
}

#[test]
fn a_jacobian_never_guesses_its_variables() {
    let d = defs(&["a = 2", "F(x, y) = (x*y, x)"]);
    // a slider is a parameter
    assert_eq!(matrix("jacobian(a*x, x*y, x, y)", &d), "[[2, 0], [y, x]]");
    // a stray letter is an error, not a guess
    let e = parse_matrix("jacobian(x*z, x, y)", &d).expect_err("z is not a variable");
    assert!(e.to_string().contains('z'), "{e}");
    assert!(parse_matrix("jacobian(x^2)", &d).is_err());
    assert!(parse_matrix("jacobian()", &d).is_err());
    assert!(parse_with("jacobian(F)", &d).is_err(), "a matrix is not a number");
}

#[test]
fn the_hessian_is_the_jacobian_of_the_gradient() {
    let d = defs(&["f(x, y) = x^3*y + sin(x*y)"]);
    let by_grad = matrix("jacobian(grad(f))", &d);
    let direct =
        hessian_formula(&parse("x^3*y + sin(x*y)").unwrap(), &vars(&["x", "y"]), Path::Direct).unwrap();
    let rows: Vec<String> = direct.iter().map(|r| format!("[{}]", strings(r).join(", "))).collect();
    assert_eq!(by_grad, format!("[{}]", rows.join(", ")));
}

#[test]
fn both_paths_agree_on_formulas() {
    let xy = vars(&["x", "y"]);
    let xyz = vars(&["x", "y", "z"]);
    for text in ["x^2*y + sin(x*y)", "exp(x)*ln(y) + x/y", "sqrt(x^2 + y^2)", "x*y/(1 + x^2)"] {
        let f = parse(text).unwrap();
        let g = |p| strings(&gradient_formula(&f, &xy, p).unwrap());
        assert_eq!(g(Path::Direct), g(Path::Jacobian), "gradient of {text}");
        let h = |p| hessian_formula(&f, &xy, p).unwrap().iter().map(|r| strings(r)).collect::<Vec<_>>();
        assert_eq!(h(Path::Direct), h(Path::Jacobian), "hessian of {text}");
        let hd = |p| hessian_det_formula(&f, "x", "y", p).unwrap().to_string();
        assert_eq!(hd(Path::Direct), hd(Path::Jacobian), "hessdet of {text}");
    }
    // hessdet's J path takes f_ba as f_ab: from its own diff it printed this a longer form
    // (the Hessian's J path still does, its entries being each one's own diff: equal by value)
    let f = parse("sin(atan(x)*(-y))").unwrap();
    let hd = |p| hessian_det_formula(&f, "x", "y", p).unwrap().to_string();
    assert_eq!(hd(Path::Direct), hd(Path::Jacobian));
    let plane = exprs(&["x^2*y", "y*sin(x) + x"]);
    let c = |p| strings(&curl_formula(&plane, &xy, p).unwrap());
    assert_eq!(c(Path::Direct), c(Path::Jacobian));
    let div = |p| divergence_formula(&plane, &xy, p).unwrap().to_string();
    assert_eq!(div(Path::Direct), div(Path::Jacobian));
    let space = exprs(&["y*z", "x*z^2", "sin(x*y)"]);
    let c = |p| strings(&curl_formula(&space, &xyz, p).unwrap());
    assert_eq!(c(Path::Direct), c(Path::Jacobian));
    let div = |p| divergence_formula(&space, &xyz, p).unwrap().to_string();
    assert_eq!(div(Path::Direct), div(Path::Jacobian));
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * (1.0 + a.abs().max(b.abs()))
}

#[test]
fn both_paths_agree_at_points() {
    let names = ["x", "y", "z"];
    let point = [0.7, -1.3, 0.4];
    let f = parse("x^2*y + sin(y*z) + exp(x)").unwrap();
    let a = gradient_at(&f, &names, &point, Path::Direct).unwrap();
    let b = gradient_at(&f, &names, &point, Path::Jacobian).unwrap();
    assert!(a.iter().zip(&b).all(|(p, q)| close(*p, *q)), "{a:?} {b:?}");
    let u = [0.3, -0.5, 2.0];
    let da = directional_at(&f, &names, &point, &u, Path::Direct).unwrap();
    let db = directional_at(&f, &names, &point, &u, Path::Jacobian).unwrap();
    assert!(close(da, db), "{da} {db}");
    let ta = tangent_at(&f, &names, &point, Path::Direct).unwrap();
    let tb = tangent_at(&f, &names, &point, Path::Jacobian).unwrap();
    assert!(close(ta.0, tb.0) && ta.1.iter().zip(&tb.1).all(|(p, q)| close(*p, *q)));
    let field = exprs(&["y*z + x^2", "x*sin(z)", "exp(x*y)"]);
    for p in [Path::Direct, Path::Jacobian] {
        let div = divergence_at(&field, &names, &point, p).unwrap();
        let other = divergence_at(&field, &names, &point, Path::Direct).unwrap();
        assert!(close(div, other));
        let curl = curl_at(&field, &names, &point, p).unwrap();
        let first = curl_at(&field, &names, &point, Path::Direct).unwrap();
        assert!(curl.iter().zip(&first).all(|(p, q)| close(*p, *q)));
    }
}

#[test]
fn a_jacobian_at_a_point_is_the_formula_evaluated() {
    let parts = exprs(&["x^2*y", "x + sin(y)"]);
    let point = [0.7, -1.3];
    let numbers = jacobian_at(&parts, &["x", "y"], &point).unwrap();
    let d = Definitions::default();
    let formula = parse_matrix("jacobian(x^2*y, x + sin(y), x, y)", &d).unwrap().unwrap();
    for (row, numbers) in formula.rows().iter().zip(&numbers) {
        for (entry, n) in row.iter().zip(numbers) {
            let value = compile(entry, &["x", "y"]).unwrap().eval(&point);
            assert!(close(value, *n), "{entry}: {value} {n}");
        }
    }
    assert!(jacobian_at(&parts, &["x", "y"], &[1.0]).is_err());
}

#[test]
fn the_table_names_every_pair_and_keeps_todays_forms() {
    // a formula path that prints differently stays Direct: every formula row is Direct today
    for op in Operation::ALL {
        let way = path(op, Where::Formula, mathcore::Shape { variables: 2, size: 10, points: 1 });
        assert_eq!(way, Path::Direct, "{}", op.name());
    }
}

#[test]
fn a_huge_jacobian_is_refused_not_waited_for() {
    let big = format!("({})", vec!["sin(x*y)*exp(x)"; 60].join(" + "));
    let parts: Vec<_> = (0..40).map(|_| parse(&big).unwrap()).collect();
    let r = mathcore::jacobian_partials(&parts, &vars(&["x", "y"]));
    // either it fits the bound or it says so; no panic, no hang
    if let Err(e) = r {
        assert!(e.to_string().contains("too big"), "{e}");
    }
}

#[test]
fn values_at_a_point_use_duals_until_many_points_make_compiled_partials_pay() {
    let shape = mathcore::Shape { variables: 2, size: 100, points: 1 };
    for op in [Operation::Gradient, Operation::Directional, Operation::Tangent] {
        assert_eq!(path(op, Where::Point, shape), Path::Jacobian, "{}", op.name());
        let many = shape.at_points(mathcore::POINT_CROSSOVER + 1);
        assert_eq!(path(op, Where::Point, many), Path::Direct, "{}", op.name());
    }
    // div and curl at a point: duals at any count (no built-once Direct to compare)
    let many = shape.at_points(100_000);
    assert_eq!(path(Operation::Divergence, Where::Point, many), Path::Jacobian);
    assert_eq!(path(Operation::Curl, Where::Point, many), Path::Jacobian);
}
