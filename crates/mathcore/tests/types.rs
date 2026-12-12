//! Types (R3a, docs/design/r3-typed-results.md): every defined value and every row's
//! formula has one, printed as in class.

use mathcore::{Definitions, NumberSet, Shape, Space, Type, formula_type, parse_definition};

fn defs(lines: &[&str]) -> Definitions {
    let parsed: Vec<_> = lines.iter().map(|l| parse_definition(l).expect("a definition")).collect();
    Definitions::new(&parsed).expect("the definitions resolve")
}

fn type_of(lines: &[&str], name: &str) -> String {
    defs(lines).type_of(name).expect("defined").to_string()
}

#[test]
fn definitions_have_types() {
    let lines = [
        "a = 2",
        "f(x, y) = x^2 + a*y^2",
        "h(x) = sin(x)",
        "F(x, y) = (y, -x)",
        "G(x, y, z) = (x, y, z)",
        "g(x, y) = grad(f)",
        "c(x, y, z) = curl(G)",
        "P = (1, 2)",
        "Q = (1, 2, 3)",
        "v = vector(2, 1)",
        "A = [[1, 2], [3, 4]]",
        "B = [[1, 2, 3], [4, 5, 6]]",
        "J = jacobian(F)",
        "K = jacobian(f)",
    ];
    let expected = [
        ("a", "ℝ"),
        ("f", "ℝ² → ℝ"),
        ("h", "ℝ → ℝ"),
        ("F", "ℝ² → ℝ²"),
        ("G", "ℝ³ → ℝ³"),
        ("g", "ℝ² → ℝ²"),
        ("c", "ℝ³ → ℝ³"),
        ("P", "ℝ²"),
        ("Q", "ℝ³"),
        ("v", "ℝ²"),
        ("A", "ℝ^(2×2)"),
        ("B", "ℝ^(2×3)"),
        ("J", "ℝ² → ℝ^(2×2)"),
        ("K", "ℝ² → ℝ^(1×2)"),
    ];
    let defs = defs(&lines);
    for (name, ty) in expected {
        assert_eq!(defs.type_of(name).expect(name).to_string(), ty, "{name}");
    }
    assert_eq!(defs.type_of("nothing"), None);
}

#[test]
fn a_jacobian_keeps_its_inputs_when_its_entries_are_numbers() {
    // F is linear, so J's entries are numbers; J is still a map of x and y (values.md,
    // decision 10: a result inherits its inputs), and A, written as numbers, is a value
    assert_eq!(type_of(&["F(x, y) = (2*x, x + y)", "J = jacobian(F)"], "J"), "ℝ² → ℝ^(2×2)");
    let ty = defs(&["A = [[2, 0], [1, 1]]"]).type_of("A").expect("defined");
    assert!(ty.is_value());
}

#[test]
fn functions_keep_parameters_they_dont_use() {
    // f's input is its parameters, not the variables its body happens to use
    assert_eq!(type_of(&["f(x, y) = x"], "f"), "ℝ² → ℝ");
    assert_eq!(type_of(&["f(x, y, z) = 1"], "f"), "ℝ³ → ℝ");
}

#[test]
fn i_makes_an_output_complex() {
    let ty = defs(&["f(x) = e^(i*x)"]).type_of("f").expect("defined");
    assert_eq!(ty.output().set, NumberSet::Complexes);
    assert_eq!(ty.to_string(), "ℝ → ℂ");
    // (i·x)² = −x² is real: i doesn't survive
    assert_eq!(type_of(&["f(x) = (i*x)^2"], "f"), "ℝ → ℝ");
}

fn row(text: &str, lines: &[&str]) -> String {
    formula_type(text, &defs(lines)).unwrap_or_else(|e| panic!("{text}: {e}")).to_string()
}

#[test]
fn rows_have_types() {
    let lines = [
        "a = 2",
        "f(x, y) = x*y",
        "F(x, y) = (y, -x)",
        "P = (1, 2)",
        "v = vector(1, 1)",
        "A = [[1, 2], [3, 4]]",
    ];
    let expected = [
        ("y = sin(x)", "ℝ → ℝ"),
        ("x = y^2", "ℝ → ℝ"),
        ("y = 3", "ℝ → ℝ"),
        // a constant row is its value's type (the user, 2026-12-12); it still plots as y = c
        ("sin(a)", "ℝ"),
        ("f(3, a)", "ℝ"),
        ("3", "ℝ"),
        ("z = x^2 + a*y^2", "ℝ² → ℝ"),
        ("x*y", "ℝ² → ℝ"),
        ("z = f(x, y)", "ℝ² → ℝ"),
        ("(cos(t), sin(t))", "ℝ → ℝ²"),
        ("(cos(t), sin(t), t)", "ℝ → ℝ³"),
        ("(1, 2)", "ℝ²"),
        ("P + v", "ℝ²"),
        ("A*A", "ℝ^(2×2)"),
        ("jacobian(F)", "ℝ² → ℝ^(2×2)"),
        ("grad(f)", "ℝ² → ℝ²"),
        ("x' = y, y' = -x", "ℝ² → ℝ²"),
        ("y'' = -y", "ℝ² → ℝ²"),
        ("y' = x - y", "ℝ × ℝ → ℝ"),
        ("y' = -y", "ℝ × ℝ → ℝ"),
        ("x' = y, y' = -x + sin(t)", "ℝ × ℝ² → ℝ²"),
    ];
    for (text, ty) in expected {
        assert_eq!(row(text, &lines), ty, "{text}");
    }
}

#[test]
fn a_formula_that_is_only_an_answer_has_no_type_yet() {
    assert!(formula_type("diff(sin(t)*t, t)", &Definitions::default()).is_err());
}

#[test]
fn spaces_print_as_in_class() {
    assert_eq!(Space::reals(1).to_string(), "ℝ");
    assert_eq!(Space::reals(12).to_string(), "ℝ¹²");
    assert_eq!(Space::real_matrices(3, 2).to_string(), "ℝ^(3×2)");
    assert_eq!(Space::REAL.over(NumberSet::Integers).to_string(), "ℤ");
    let timed = Type::from_product(vec![Space::REAL, Space::reals(2)], Space::reals(2));
    assert_eq!(timed.to_string(), "ℝ × ℝ² → ℝ²");
    assert_eq!(timed.input_count(), Some(3));
    assert_eq!(Shape::vector(1), Shape::Scalar);
    assert_eq!(Shape::Matrix { rows: 2, columns: 3 }.count(), Some(6));
}

#[test]
fn a_list_in_u_and_v_is_a_surface() {
    // R3f, decision 6: ℝ² → ℝ³; a list in t alone stays a curve
    assert_eq!(row("(cos(u)*sin(v), sin(u)*sin(v), cos(v))", &[]), "ℝ² → ℝ³");
    assert_eq!(row("(u, v, u*v) for u from 0 to 1", &[]), "ℝ² → ℝ³");
    assert_eq!(row("(cos(t), sin(t), t)", &[]), "ℝ → ℝ³");
}
