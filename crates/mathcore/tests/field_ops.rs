//! Step 9b: field operations, `div`, `curl`, `grad`, `norm`, `dot`, `cross`
//! (docs/design/field-operations.md), on textbook fields.

use mathcore::{Definition, Definitions, parse_definition, parse_with, vector_field};

fn defs_each(texts: &[&str]) -> (Definitions, Vec<Option<String>>) {
    let list: Vec<Definition> = texts.iter().map(|t| parse_definition(t).unwrap()).collect();
    let (defs, problems) = Definitions::resolve_each(&list);
    (defs, problems.into_iter().map(|p| p.map(|p| p.to_string())).collect())
}

fn defs(texts: &[&str]) -> Definitions {
    let (defs, problems) = defs_each(texts);
    assert!(problems.iter().all(Option::is_none), "{problems:?}");
    defs
}

/// `text` as it's worked out, evaluated: a number, for scalar formulas of `defs`.
fn value(text: &str, defs: &Definitions, point: &[(&str, f64)]) -> f64 {
    let expr = parse_with(text, defs).unwrap_or_else(|e| panic!("{text}: {e}"));
    let names: Vec<&str> = point.iter().map(|(n, _)| *n).collect();
    let at: Vec<f64> = point.iter().map(|(_, v)| *v).collect();
    mathcore::compile(&expr, &names).unwrap().eval(&at)
}

fn error(text: &str, defs: &Definitions) -> String {
    parse_with(text, defs).expect_err(text).to_string()
}

/// A field's components at `point`.
fn field_at(name: &str, defs: &Definitions, point: &[f64]) -> [f64; 3] {
    vector_field(name, defs).unwrap().at(point)
}

const XYZ: [(&str, f64); 3] = [("x", 0.7), ("y", -1.3), ("z", 0.4)];

#[test]
fn the_divergence_of_a_field_is_the_sum_of_its_partials() {
    let d = defs(&["F(x, y, z) = (x^2, x*y, z)", "d(x, y, z) = div(F)"]);
    // 2x + x + 1
    assert!((value("d(x, y, z)", &d, &XYZ) - (3.0 * 0.7 + 1.0)).abs() < 1e-12);
    let plane = defs(&["P(x, y) = (-y, x)", "q(x, y) = div(P)"]);
    assert_eq!(value("q(x, y)", &plane, &[("x", 3.0), ("y", 4.0)]), 0.0);
}

#[test]
fn the_curl_in_space_is_a_vector_field() {
    let d = defs(&["F(x, y, z) = (-y, x, z)", "G(x, y, z) = curl(F)"]);
    assert_eq!(d.vectors().get("G"), Some(&3));
    assert_eq!(field_at("G", &d, &[1.0, 2.0, 3.0]), [0.0, 0.0, 2.0]);
    // a component, like any field's
    assert_eq!(value("G(x, y, z).z", &d, &XYZ), 2.0);
    // the parameters may be named differently from the field's
    let d = defs(&["F(x, y, z) = (0, 0, x*y)", "G(a, b, c) = curl(F)"]);
    let at = [("x", 1.0), ("y", 2.0), ("z", 3.0)];
    assert_eq!(value("G(x, y, z).x", &d, &at), 1.0);
    assert_eq!(value("G(x, y, z).y", &d, &at), -2.0);
    assert_eq!(value("G(x, y, z).z", &d, &at), 0.0);
}

#[test]
fn the_curl_in_the_plane_is_the_scalar_q_x_minus_p_y() {
    let d = defs(&["F(x, y) = (-y, x)", "c(x, y) = curl(F)"]);
    assert_eq!(value("c(x, y)", &d, &[("x", 5.0), ("y", 6.0)]), 2.0);
    assert!(d.vectors().get("c").is_none());
}

#[test]
fn grad_of_a_function_or_a_formula_is_a_vector_field() {
    let d = defs(&["f(x, y, z) = x^2*y + z", "g(x, y, z) = grad(f)", "h(x, y) = nabla(x*y)"]);
    assert_eq!(field_at("g", &d, &[1.0, 2.0, 3.0]), [4.0, 1.0, 1.0]);
    assert_eq!(field_at("h", &d, &[3.0, 5.0]), [5.0, 3.0, 0.0]);
    let d = defs(&["f(x, y) = x^2*y", "g(x, y) = nabla f"]);
    assert_eq!(field_at("g", &d, &[3.0, 5.0]), [30.0, 9.0, 0.0]);
    // more parameters than the function has: the extra partial is 0
    let d = defs(&["f(x, y) = x*y", "g(x, y, z) = grad(f)"]);
    assert_eq!(field_at("g", &d, &[3.0, 5.0, 7.0]), [5.0, 3.0, 0.0]);
    // a constant is a constant, not a variable
    let d = defs(&["a = 3", "g(x, y) = grad(a*x*y)"]);
    assert_eq!(field_at("g", &d, &[2.0, 5.0]), [15.0, 6.0, 0.0]);
}

#[test]
fn norm_and_bars_and_dot_are_scalars_inside_formulas() {
    let d = defs(&["F(x, y, z) = (x, y, z)", "G(x, y, z) = (y, -x, 2)"]);
    let at = [("x", 3.0), ("y", 4.0), ("z", 12.0)];
    assert_eq!(value("norm(F)", &d, &at), 13.0);
    assert_eq!(value("|F|", &d, &at), 13.0);
    assert_eq!(value("|F| + 1", &d, &at), 14.0);
    assert_eq!(value("2*|F|^2", &d, &at), 338.0);
    assert_eq!(value("dot(F, G)", &d, &at), 24.0);
    // the absolute value of a number or a formula is still the absolute value
    assert_eq!(value("|x - 5| + |F|", &d, &at), 15.0);
    // a field in another field's parameters
    let d = defs(&["F(x, y) = (x, y)", "G(u, v) = (v, -u)"]);
    assert_eq!(value("dot(F, G)", &d, &[("x", 1.0), ("y", 2.0)]), 0.0);
}

#[test]
fn cross_is_the_vector_product_in_space() {
    let d = defs(&["F(x, y, z) = (1, 0, 0)", "G(x, y, z) = (0, 1, 0)", "H(x, y, z) = cross(F, G)"]);
    assert_eq!(field_at("H", &d, &[0.0, 0.0, 0.0]), [0.0, 0.0, 1.0]);
}

#[test]
fn the_curl_of_a_gradient_is_zero_and_the_divergence_of_a_curl_is_zero() {
    let d = defs(&[
        "f(x, y, z) = sin(x*y) + z^3*x + exp(y)",
        "g(x, y, z) = curl(grad(f))",
        "F(x, y, z) = (x*y*z, sin(x) + y^2, x*z)",
        "h(x, y, z) = div(curl(F))",
    ]);
    for point in [[0.3, 0.9, -1.1], [2.0, -0.5, 0.25]] {
        for part in field_at("g", &d, &point) {
            assert!(part.abs() < 1e-12, "{part}");
        }
        let at = [("x", point[0]), ("y", point[1]), ("z", point[2])];
        assert!(value("h(x, y, z)", &d, &at).abs() < 1e-12);
    }
}

#[test]
fn the_laplacian_is_div_of_grad() {
    let d = defs(&["f(x, y) = x^3 + x*y^2", "L(x, y) = div(grad(f))"]);
    // 6x + 2x
    assert_eq!(value("L(x, y)", &d, &[("x", 2.0), ("y", 1.0)]), 16.0);
}

#[test]
fn operations_work_with_constants_and_inside_definitions() {
    let d = defs(&["a = 2", "F(x, y) = (a*x, a*y)", "d(x, y) = div(F)", "n(x, y) = |F|"]);
    assert_eq!(value("d(x, y)", &d, &[("x", 1.0), ("y", 1.0)]), 4.0);
    assert_eq!(value("n(x, y)", &d, &[("x", 3.0), ("y", 4.0)]), 10.0);
    // the same through the GPU's reading, which keeps the constant's name
    let named = mathcore::parse_naming_constants("div(F)", &d).unwrap().to_string();
    assert!(named.contains('a'), "{named}");
}

#[test]
fn nabla_is_a_reserved_word() {
    let error = parse_definition("nabla = 2").unwrap_err().to_string();
    assert!(error.contains("built-in"), "{error}");
    let d = defs(&["f(x, y) = x*y"]);
    assert!(error_of_nabla(&d).contains("nabla goes before a function's name"));
}

fn error_of_nabla(d: &Definitions) -> String {
    error("nabla 3", d)
}

#[test]
fn wrong_shapes_have_clear_messages() {
    let d = defs(&["F(x, y) = (x, y)", "G(x, y, z) = (x, y, z)", "f(x, y) = x*y", "H(x, y, z) = (z, x, y)"]);
    // a vector result in a scalar formula
    let e = error("curl(G) + 1", &d);
    assert!(e.contains("curl() gives a vector field"), "{e}");
    let e = error("grad(f) + 1", &d);
    assert!(e.contains("grad() gives a vector field"), "{e}");
    // dimensions
    let e = error("dot(F, G)", &d);
    assert!(
        e.contains(
            "dot needs two vectors or fields of one size, in the same variables; F is ℝ² → ℝ², G is ℝ³ → ℝ³"
        ),
        "{e}"
    );
    let e = error("cross(F, F)", &d);
    assert!(
        e.contains("cross needs two vectors or fields in ℝ³, in the same variables; F is ℝ² → ℝ²"),
        "{e}"
    );
    // a scalar where a field is needed, and the reverse
    let e = error("div(f)", &d);
    assert!(e.contains("div needs a field ℝⁿ → ℝⁿ; f is ℝ² → ℝ"), "{e}");
    let e = error("grad(F)", &d);
    assert!(e.contains("grad needs a function ℝⁿ → ℝ; F is ℝ² → ℝ²"), "{e}");
    // the number of arguments
    let e = error("dot(F)", &d);
    assert!(e.contains("takes 2 argument(s), not 1"), "{e}");
    let e = error("div(F, F)", &d);
    assert!(e.contains("takes 1 argument(s), not 2"), "{e}");
    // a field whose variables aren't among the parameters
    let (_, problems) = defs_each(&["f(x, y, z) = x*z", "g(x, y) = grad(f)"]);
    let e = problems[1].clone().expect("z isn't a parameter of g");
    assert!(e.contains("must be among"), "{e}");
    // a scalar body where the parameters call for a field
    let (_, problems) = defs_each(&["F(x, y) = (x, y)", "G(x, y, z) = curl(F)"]);
    let e = problems[1].clone().expect("curl in the plane is a scalar");
    assert!(e.contains("scalar"), "{e}");
    // an undefined name is not a field
    let e = error("div(W)", &d);
    assert!(e.contains("div needs a field ℝⁿ → ℝⁿ"), "{e}");
}

#[test]
fn a_definition_using_a_broken_field_is_broken_with_a_reason() {
    let (_, problems) = defs_each(&["F(x, y, z) = (x, y, w)", "G(x, y, z) = curl(F)", "d(x, y, z) = div(F)"]);
    assert!(problems[0].is_some());
    assert!(problems[1].is_some() && problems[2].is_some(), "{problems:?}");
}

#[test]
fn a_field_defined_by_an_operation_can_be_used_by_another() {
    let d = defs(&[
        "F(x, y, z) = (y*z, x*z, 0)",
        "G(x, y, z) = curl(F)",
        "H(x, y, z) = curl(G)",
        "w(x, y, z) = |H| + dot(G, F)",
    ]);
    // G = (-x, y... computed by hand: curl F = (0 - x, y - 0, z - z) = (-x, y, 0)
    assert_eq!(field_at("G", &d, &[2.0, 3.0, 5.0]), [-2.0, 3.0, 0.0]);
    // curl G = (0, 0, 0 - 0) = (0, 0, 0)
    assert_eq!(field_at("H", &d, &[2.0, 3.0, 5.0]), [0.0, 0.0, 0.0]);
    assert_eq!(value("w(x, y, z)", &d, &[("x", 2.0), ("y", 3.0), ("z", 5.0)]), -6.0 + 6.0);
}

// ---- coverage round (O8j) ---------------------------------------------------------------

#[test]
fn a_definition_that_is_an_operation_says_what_it_got_wrong() {
    let base = ["B(x, y, z) = (x, y, z)", "F(x, y) = (-y, x)", "f(x, y) = x*y"];
    let problem = |last: &str| {
        let mut texts = base.to_vec();
        texts.push(last);
        let (_, problems) = defs_each(&texts);
        assert!(problems[..3].iter().all(Option::is_none), "{problems:?}");
        problems[3].clone().unwrap_or_else(|| panic!("{last} should have a problem"))
    };
    // the curl of a plane field is a number, so three parameters can't be given to it
    assert!(
        problem("G(x, y, z) = curl(F)")
            .contains("G has 3 parameters, but curl(F) is a scalar, not a vector field"),
        "{}",
        problem("G(x, y, z) = curl(F)")
    );
    // grad takes a scalar; cross needs three components; a letter that isn't a parameter
    assert!(problem("G(x, y, z) = grad(F)").contains("grad needs a function ℝⁿ → ℝ; F is ℝ² → ℝ²"));
    assert!(problem("G(x, y) = cross(F, F)").contains("cross needs two vectors or fields in ℝ³"));
    assert!(problem("g(x, y) = grad(x*y*w)").contains("also uses w"));
    // a definition that uses one with an error says so
    let (_, problems) = defs_each(&["bad(x, y) = x + w", "g(x, y) = grad(bad)"]);
    assert!(problems[0].as_ref().unwrap().contains("unknown variable(s) w"));
    assert!(problems[1].as_ref().unwrap().contains("uses a definition that has an error"));
}

#[test]
fn how_many_components_an_operation_gives() {
    let d = defs(&["B(x, y, z) = (x, y, z)", "F(x, y) = (-y, x)", "f(x, y) = x*y"]);
    // grad of a function of two variables: 2 components; cross of two space vectors: 3
    assert_eq!(mathcore::vector_operation_value("grad(f)", &d).unwrap().unwrap(), 2);
    assert_eq!(mathcore::vector_operation_value("grad(x*y)", &d).unwrap().unwrap(), 2);
    assert_eq!(mathcore::vector_operation_value("cross((1, 2, 3), (4, 5, 6))", &d).unwrap().unwrap(), 3);
    // the curl in the plane is a scalar, so it isn't a field
    let scalar = mathcore::vector_operation_value("curl(F)", &d).unwrap().unwrap_err();
    assert_eq!(scalar.message, "curl(F) is a scalar, not a vector field");
    // a number-valued operation is not one at all
    assert!(mathcore::vector_operation_value("norm(curl(B))", &d).is_none());
    assert!(mathcore::vector_operation_value("x + 1", &d).is_none());
}

// ---- R3b: a named result inherits its inputs (values.md, decision 10) -------------------

#[test]
fn a_named_result_takes_its_operands_parameters() {
    let d = defs(&[
        "f(x, y) = x^2*y",
        "g = grad(f)",
        "F(x, y, z) = (y*z, x*z, 0)",
        "c = curl(F)",
        "h = curl(c)",
        "dv = div(F)",
        "n = nabla f",
    ]);
    // g = ∇f in f's x, y: (2xy, x²)
    assert_eq!(field_at("g", &d, &[3.0, 2.0]), [12.0, 9.0, 0.0]);
    assert_eq!(field_at("n", &d, &[3.0, 2.0]), [12.0, 9.0, 0.0]);
    assert_eq!(d.type_of("g").unwrap().to_string(), "ℝ² → ℝ²");
    // through a chain: c = curl F = (-x, y, 0), h = curl c = 0
    assert_eq!(field_at("c", &d, &[2.0, 3.0, 5.0]), [-2.0, 3.0, 0.0]);
    assert_eq!(field_at("h", &d, &[2.0, 3.0, 5.0]), [0.0, 0.0, 0.0]);
    // a scalar result is a function: div F = 0 + 0 + 0
    assert_eq!(d.type_of("dv").unwrap().to_string(), "ℝ³ → ℝ");
    assert_eq!(value("dv(1, 2, 3)", &d, &[]), 0.0);
    // used as any field is
    assert_eq!(value("g(3, 2).x", &d, &[]), 12.0);
}

#[test]
fn only_a_named_operand_gives_parameters() {
    // a formula has no parameters to take: still a constant using variables
    let (_, problems) = defs_each(&["g = grad(x*y)"]);
    let e = problems[0].clone().expect("x*y has no parameters");
    assert!(e.contains("grad(…) is a field in x, y: name its variables, g(x, y) = grad(…)"), "{e}");
}

#[test]
fn a_number_of_a_jacobian_is_a_function_of_its_inputs() {
    // det keeps its operand's input (R3b): D = det(J) is ℝ² → ℝ, as J is ℝ² → ℝ^(2×2)
    let d = defs(&["F(x, y) = (x^2, x*y)", "J = jacobian(F)", "D = det(J)", "w = D(1, 3)"]);
    assert_eq!(d.type_of("D").unwrap().to_string(), "ℝ² → ℝ");
    // det [[2x, 0], [y, x]] = 2x²
    assert_eq!(value("D(3, 1)", &d, &[]), 18.0);
    assert_eq!(value("w", &d, &[]), 2.0);
}

/// A scalar operation in a definition with its own parameter names is written in them, the
/// field's k-th variable as the k-th parameter (as a vector result's components are).
#[test]
fn a_scalar_operation_takes_the_definitions_parameter_names() {
    let d = defs(&[
        "F(x, y) = (x^2, x*y)",
        "d(u, v) = div(F)",
        "c(s, t) = curl(F) + s",
        "n(u, v) = norm(F)",
        "p(y, x) = div(F)",
        "q(u, v) = dot(F, F)",
        "g(u, v) = norm(grad(u*v))",
        "h(v, u) = norm(grad(u^2*v))",
        "w(x, y, z) = div(F)",
        "G(u, v) = (div(F), v)",
    ]);
    let at = |text: &str| mathcore::parse_with(text, &d).unwrap().to_string();
    assert_eq!(at("d(u, v)"), "3*u");
    assert_eq!(at("c(s, t)"), "t + s");
    assert_eq!(at("n(u, v)"), "sqrt(u^4 + u^2*v^2)");
    // by position, not by name
    assert_eq!(at("p(y, x)"), "3*y");
    assert_eq!(at("q(u, v)"), "u^4 + u^2*v^2");
    // a formula's own variables are left alone
    assert_eq!(at("g(u, v)"), "sqrt(u^2 + v^2)");
    assert_eq!(at("h(v, u)"), "sqrt(u^4 + 4*u^2*v^2)");
    assert_eq!(at("w(x, y, z)"), "3*x");
    assert_eq!(at("G(u, v).x"), "3*u");
    let (_, problems) = defs_each(&["F(x, y) = (x^2, x*y)", "k(t) = div(F)"]);
    let message = problems[1].clone().unwrap_or_default();
    assert!(message.contains("div() here is a function of x, y (2)"), "{message}");
}
