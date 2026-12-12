//! Step 9a: vector fields, `F(x, y, z) = (x, y, z)` (docs/design/vectors.md).

use mathcore::{Definition, Definitions, parse_definition, parse_with, vector_call, vector_field};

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

fn written(text: &str, defs: &Definitions) -> String {
    parse_with(text, defs).unwrap_or_else(|e| panic!("{text}: {e}")).to_string()
}

#[test]
fn a_tuple_body_with_as_many_parameters_is_a_vector_field() {
    let d = defs(&["F(x, y, z) = (x, y, z)", "G(x, y) = (-y, x)"]);
    assert_eq!(d.vectors().get("F"), Some(&3));
    assert_eq!(d.vectors().get("G"), Some(&2));
    let f = vector_field("F", &d).unwrap();
    assert_eq!(f.dimension(), 3);
    assert_eq!(f.at(&[1.0, 2.0, 3.0]), [1.0, 2.0, 3.0]);
    let g = vector_field("G", &d).unwrap();
    assert_eq!(g.at(&[1.0, 2.0]), [-2.0, 1.0, 0.0]);
}

#[test]
fn components_are_scalars_usable_in_formulas() {
    let d = defs(&["F(x, y, z) = (x*y, y + 1, z^2)", "a = 2"]);
    assert_eq!(written("F(1, 2, 3).x", &d), "1*2");
    assert_eq!(written("F(1, 2, 3).z + 1", &d), "3^2 + 1");
    // nested, inside an argument and inside a function call
    assert_eq!(written("sin(F(0, F(1, 1, 1).y, 0).y)", &d), "sin(1 + 1 + 1)");
    // a constant's value is put in, and the component of another is a scalar too
    let d = defs(&["a = 2", "F(x, y) = (a*x, y)", "g(x) = F(x, 1).x"]);
    assert_eq!(written("g(3)", &d), "2*3");
}

#[test]
fn a_vector_field_in_a_scalar_formula_is_a_type_error() {
    let d = defs(&["F(x, y) = (x, y)"]);
    let error = parse_with("F(1, 2) + 1", &d).unwrap_err().to_string();
    assert!(error.contains("F is a vector field; use F(…).x"), "{error}");
    let error = parse_with("F(1, 2).z", &d).unwrap_err().to_string();
    assert!(error.contains("F has 2 components"), "{error}");
    let error = parse_with("(1 + 2).x", &d).unwrap_err().to_string();
    assert!(error.contains("only a vector field's value has components"), "{error}");
}

#[test]
fn other_shapes_say_what_isnt_built() {
    // (two parameters and three components is a named surface since R3g)
    let (_, problems) =
        defs_each(&["F(x, y) = (x, y, 1, 0)", "H(x) = (x, 2)", "S(x, y, z, w) = (x, y, z, w)"]);
    for problem in problems {
        let message = problem.expect("not a vector field yet");
        assert!(message.contains("only vector fields with as many"), "{message}");
    }
}

#[test]
fn a_component_uses_only_the_parameters() {
    let (_, problems) = defs_each(&["F(x, y) = (x, q)"]);
    let message = problems[0].clone().unwrap();
    assert!(message.contains("In F's y component") && message.contains("q"), "{message}");
}

#[test]
fn a_vector_field_that_is_broken_makes_its_users_broken() {
    let (d, problems) = defs_each(&["F(x, y) = (x, q)", "g(x) = F(x, 1).x", "h(x) = x"]);
    assert!(problems[0].is_some() && problems[1].is_some() && problems[2].is_none());
    assert_eq!(d.broken_names_in("F(1, 2).x + h(1)"), ["F"]);
    let error = parse_with("F(1, 2).x", &d).unwrap_err().to_string();
    assert!(error.contains("uses F, which has an error") && !error.contains('ˣ'), "{error}");
}

#[test]
fn definitions_find_the_vector_fields_they_use_in_any_order() {
    let (_, problems) = defs_each(&["g(x) = F(x, 1).y", "F(x, y) = (x, y + 1)"]);
    assert_eq!(problems, [None, None]);
}

#[test]
fn a_whole_call_is_recognised_for_show() {
    let d = defs(&["F(x, y, z) = (x, y, z)"]);
    assert_eq!(vector_call("F(1, 2, 3)", &d), Some(("F".to_string(), 3)));
    assert_eq!(vector_call(" F(1, (2), 3) ", &d), Some(("F".to_string(), 3)));
    assert_eq!(vector_call("F(1, 2, 3).x", &d), None);
    assert_eq!(vector_call("F(1, 2, 3) + 1", &d), None);
    assert_eq!(vector_call("G(1, 2, 3)", &d), None);
}

#[test]
fn drawing_wants_the_axes_as_parameters() {
    let d = defs(&["F(u, v) = (v, u)", "G(x, y) = (y, x)"]);
    let error = vector_field("F", &d).unwrap_err().to_string();
    assert!(error.contains("must be x, y"), "{error}");
    assert!(vector_field("G", &d).is_ok());
    assert!(vector_field("nope", &d).is_err());
}

#[test]
fn undefined_components_are_nan() {
    let d = defs(&["F(x, y) = (1/x, y)"]);
    let f = vector_field("F", &d).unwrap();
    assert!(!f.at(&[0.0, 1.0])[0].is_finite());
}
