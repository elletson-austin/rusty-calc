//! The one table of operations' rules (R3b): what each gives from its operands' types, and
//! the one form of message when they don't fit.

use mathcore::{
    Argument, Definition, Definitions, Space, Type, TypeRule, parse_definition, parse_with, result_type,
};

fn map(n: usize, m: usize) -> Type {
    Type::map(Space::reals(n), Space::reals(m))
}

fn value(n: usize) -> Type {
    Type::value(Space::reals(n))
}

fn matrix(rows: usize, columns: usize) -> Type {
    Type::value(Space::real_matrices(rows, columns))
}

fn named(name: &str, ty: Type) -> Argument {
    Argument::new(Some(name), ty)
}

fn gives(rule: TypeRule, args: &[Argument]) -> String {
    match result_type(rule, args) {
        Ok(ty) => ty.to_string(),
        Err(mismatch) => format!("⚠ {mismatch}"),
    }
}

#[test]
fn field_operations() {
    assert_eq!(gives(TypeRule::Grad, &[named("f", map(2, 1))]), "ℝ² → ℝ²");
    assert_eq!(gives(TypeRule::Grad, &[named("f", map(3, 1))]), "ℝ³ → ℝ³");
    assert_eq!(gives(TypeRule::Div, &[named("F", map(3, 3))]), "ℝ³ → ℝ");
    assert_eq!(gives(TypeRule::Curl, &[named("F", map(3, 3))]), "ℝ³ → ℝ³");
    assert_eq!(gives(TypeRule::Curl, &[named("F", map(2, 2))]), "ℝ² → ℝ");
    assert_eq!(gives(TypeRule::Jacobian, &[named("F", map(2, 3))]), "ℝ² → ℝ^(3×2)");
    assert_eq!(gives(TypeRule::Jacobian, &[named("f", map(2, 1))]), "ℝ² → ℝ^(1×2)");
    assert_eq!(gives(TypeRule::Norm, &[named("F", map(2, 2))]), "ℝ² → ℝ");
    assert_eq!(gives(TypeRule::Norm, &[named("v", value(3))]), "ℝ");
    assert_eq!(gives(TypeRule::Dot, &[named("F", map(2, 2)), named("G", map(2, 2))]), "ℝ² → ℝ");
    assert_eq!(gives(TypeRule::Cross, &[named("u", value(3)), named("v", value(3))]), "ℝ³");
    // a constant vector goes with a field as a constant field
    assert_eq!(gives(TypeRule::Dot, &[named("F", map(2, 2)), Argument::new(None, value(2))]), "ℝ² → ℝ");
}

#[test]
fn a_mismatch_names_what_fits_and_what_each_operand_is() {
    // decision 9's form
    assert_eq!(gives(TypeRule::Div, &[named("f", map(2, 1))]), "⚠ div needs a field ℝⁿ → ℝⁿ; f is ℝ² → ℝ");
    assert_eq!(
        gives(TypeRule::Grad, &[named("F", map(2, 2))]),
        "⚠ grad needs a function ℝⁿ → ℝ; F is ℝ² → ℝ²"
    );
    assert_eq!(
        gives(TypeRule::Cross, &[named("u", value(2)), named("v", value(2))]),
        "⚠ cross needs two vectors or fields in ℝ³, in the same variables; u is ℝ², v is ℝ²"
    );
    assert_eq!(
        gives(TypeRule::Norm, &[Argument::new(None, value(1))]),
        "⚠ norm needs a vector or a field; the number is ℝ"
    );
    assert_eq!(
        gives(TypeRule::Dot, &[named("F", map(2, 2)), named("G", map(3, 3))]),
        "⚠ dot needs two vectors or fields of one size, in the same variables; F is ℝ² → ℝ², G is ℝ³ → ℝ³"
    );
}

#[test]
fn matrices() {
    assert_eq!(gives(TypeRule::Product, &[named("A", matrix(2, 3)), named("B", matrix(3, 4))]), "ℝ^(2×4)");
    assert_eq!(gives(TypeRule::Product, &[named("A", matrix(2, 3)), named("v", value(3))]), "ℝ²");
    assert_eq!(gives(TypeRule::Product, &[named("A", matrix(3, 1)), named("B", matrix(1, 3))]), "ℝ^(3×3)");
    assert_eq!(
        gives(TypeRule::Product, &[Argument::new(None, value(1)), named("A", matrix(2, 2))]),
        "ℝ^(2×2)"
    );
    assert_eq!(gives(TypeRule::Det, &[named("A", matrix(3, 3))]), "ℝ");
    assert_eq!(gives(TypeRule::Transpose, &[named("A", matrix(2, 3))]), "ℝ^(3×2)");
    assert_eq!(gives(TypeRule::Sum, &[named("P", value(2)), named("v", value(2))]), "ℝ²");
    // det of a Jacobian keeps its input
    let jacobian = Type::map(Space::reals(2), Space::real_matrices(2, 2));
    assert_eq!(gives(TypeRule::Det, &[named("J", jacobian)]), "ℝ² → ℝ");
    assert_eq!(
        gives(TypeRule::Product, &[named("A", matrix(2, 3)), named("B", matrix(2, 2))]),
        "⚠ A*B needs A's columns to be B's rows; A is ℝ^(2×3), B is ℝ^(2×2)"
    );
    assert_eq!(
        gives(TypeRule::Product, &[named("v", value(2)), named("A", matrix(2, 2))]),
        "⚠ v*A needs the matrix first: A*v; v is ℝ², A is ℝ^(2×2)"
    );
    assert_eq!(
        gives(TypeRule::Difference, &[named("A", matrix(2, 2)), Argument::new(None, value(1))]),
        "⚠ a difference needs two values of the same shape; A is ℝ^(2×2), the number is ℝ"
    );
    assert_eq!(
        gives(TypeRule::Det, &[named("B", matrix(2, 3))]),
        "⚠ det needs a square matrix ℝ^(n×n); B is ℝ^(2×3)"
    );
}

#[test]
fn at_a_point() {
    assert_eq!(gives(TypeRule::Evaluate, &[named("F", map(2, 3)), named("P", value(2))]), "ℝ³");
    assert_eq!(gives(TypeRule::Tangent, &[named("f", map(2, 1)), named("P", value(2))]), "ℝ² → ℝ");
    assert_eq!(gives(TypeRule::Hessdet, &[named("f", map(2, 1))]), "ℝ² → ℝ");
    assert_eq!(
        gives(TypeRule::Tangent, &[named("f", map(2, 1)), named("P", value(3))]),
        "⚠ tangent needs a point of ℝ²; f is ℝ² → ℝ, P is ℝ³"
    );
    assert_eq!(
        gives(TypeRule::Hessdet, &[named("f", map(3, 1))]),
        "⚠ hessdet needs a function ℝ² → ℝ; f is ℝ³ → ℝ"
    );
    assert_eq!(gives(TypeRule::Grad, &[]), "⚠ grad needs one operand");
}

fn defs(texts: &[&str]) -> Definitions {
    let list: Vec<Definition> = texts.iter().map(|t| parse_definition(t).unwrap()).collect();
    let (defs, problems) = Definitions::resolve_each(&list);
    assert!(problems.iter().all(Option::is_none), "{problems:?}");
    defs
}

fn read(text: &str, d: &Definitions) -> String {
    parse_with(text, d).map_or_else(|e| format!("⚠ {}", e.message), |e| e.to_string())
}

#[test]
fn a_function_at_a_point() {
    let d = defs(&[
        "f(x, y) = x*y",
        "G(x, y, z) = (y, z, x)",
        "P = (3, 2)",
        "Q = (1, 2, 3)",
        "A = [[1, 2], [3, 4]]",
    ]);
    // a point of its input, written out or as a point (spread into its coordinates)
    assert_eq!(read("f(P)", &d), read("f(3, 2)", &d));
    assert_eq!(read("f(P + vector(1, 1))", &d), read("f(4, 3)", &d));
    // anything else, by the table
    assert_eq!(read("f(1, 2, 3)", &d), "⚠ f(…) needs a point of ℝ²; f is ℝ² → ℝ, the point is ℝ³");
    assert_eq!(read("f(Q)", &d), "⚠ f(…) needs a point of ℝ²; f is ℝ² → ℝ, Q is ℝ³");
    assert_eq!(read("f(A)", &d), "⚠ f(…) needs a point of ℝ²; f is ℝ² → ℝ, A is ℝ^(2×2)");
    // a component of a field is about the field
    assert_eq!(read("G(1, 2).x", &d), "⚠ G(…) needs a point of ℝ³; G is ℝ³ → ℝ³, the point is ℝ²");
}
