//! Step 9c: points and vectors as values (docs/design/vectors-matrices.md, decisions 2-4, 6, 7).

use mathcore::{Definition, Definitions, Shaped, Tag, parse_definition, parse_shaped, parse_with};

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

/// The value of `text` as `tag(entries)`, entries printed.
fn shown(text: &str, defs: &Definitions) -> String {
    let value = parse_shaped(text, defs).unwrap_or_else(|e| panic!("{text}: {e}"));
    let Some(shaped) = value else { panic!("{text} isn't a point or vector") };
    describe(&shaped)
}

fn describe(shaped: &Shaped) -> String {
    let parts: Vec<String> = shaped.parts().iter().map(ToString::to_string).collect();
    format!("{}({})", shaped.tag().word(), parts.join(", "))
}

fn error(text: &str, defs: &Definitions) -> String {
    match parse_shaped(text, defs) {
        Ok(value) => panic!("{text} should fail, gave {value:?}"),
        Err(e) => e.message,
    }
}

#[test]
fn how_a_value_is_written_says_what_it_is() {
    let d = defs(&["P = (2, 1)", "v = vector(2, 1)", "Q = (1, 2, 3)"]);
    assert_eq!(d.shaped("P").unwrap().tag(), Tag::Point);
    assert_eq!(d.shaped("v").unwrap().tag(), Tag::Vector);
    assert_eq!(d.points().get("P"), Some(&2));
    assert_eq!(d.points().get("Q"), Some(&3));
    assert_eq!(shown("P", &d), "point(2, 1)");
    assert_eq!(shown("v", &d), "vector(2, 1)");
    assert_eq!(shown("vector(P)", &d), "vector(2, 1)");
    assert_eq!(shown("ihat", &d), "vector(1, 0)");
    assert_eq!(shown("khat", &d), "vector(0, 0, 1)");
}

#[test]
fn unit_vectors_are_plane_ones_until_khat_appears() {
    let d = Definitions::default();
    assert_eq!(shown("2*ihat + jhat", &d), "vector(2, 1)");
    assert_eq!(shown("ihat + 2*khat", &d), "vector(1, 0, 2)");
    assert_eq!(shown("jhat - ihat", &d), "vector(-1, 1)");
}

#[test]
fn arithmetic_keeps_the_tag() {
    let d = defs(&["P = (2, 1)", "Q = (1, 1)", "u = vector(1, 2)", "v = vector(3, 4)"]);
    assert_eq!(shown("u + v", &d), "vector(4, 6)");
    assert_eq!(shown("2*v", &d), "vector(6, 8)");
    assert_eq!(shown("v*2", &d), "vector(6, 8)");
    assert_eq!(shown("v/2", &d), "vector(1.5, 2)");
    assert_eq!(shown("-v", &d), "vector(-3, -4)");
    // point +/- vector, vector + point, point +/- point and number*point are points
    assert_eq!(shown("P + u", &d), "point(3, 3)");
    assert_eq!(shown("u + P", &d), "point(3, 3)");
    assert_eq!(shown("P - u", &d), "point(1, -1)");
    assert_eq!(shown("P + Q", &d), "point(3, 2)");
    assert_eq!(shown("P - Q", &d), "point(1, 0)");
    assert_eq!(shown("3*P", &d), "point(6, 3)");
    // the arrow from Q to P
    assert_eq!(shown("vector(P - Q)", &d), "vector(1, 0)");
    assert_eq!(shown("(1, 2) + ihat", &d), "point(2, 2)");
}

#[test]
fn a_plane_value_meeting_a_space_one_is_padded_with_zero() {
    let d = defs(&["P = (1, 2)", "Q = (1, 1, 1)"]);
    assert_eq!(shown("P + Q", &d), "point(2, 3, 1)");
    assert_eq!(shown("vector(P) + khat", &d), "vector(1, 2, 1)");
}

#[test]
fn entries_are_simplified_so_they_stay_exact() {
    let d = defs(&["v = vector(1/3, 1/2)", "w = vector(2/3, 1/2)"]);
    assert_eq!(shown("v + w", &d), "vector(1, 1)");
    assert_eq!(shown("3*v", &d), "vector(1, 1.5)");
}

#[test]
fn entries_may_use_defined_constants() {
    let d = defs(&["a = 3", "P = (a, a + 1)", "v = vector(a, 2)"]);
    assert_eq!(shown("P", &d), "point(3, 4)");
    assert_eq!(shown("v", &d), "vector(3, 2)");
}

#[test]
fn components_are_numbers() {
    let d = defs(&["P = (2, 1)", "v = vector(a, 3)", "a = 5", "Q = (P.x + 1, v.y)"]);
    assert_eq!(parse_with("P.x", &d).unwrap().to_string(), "2");
    assert_eq!(parse_with("P.y + v.x", &d).unwrap().to_string(), "1 + 5");
    assert_eq!(shown("Q", &d), "point(3, 3)");
    // a component is a plain constant: usable in a function body
    let d = defs(&["P = (2, 1)", "f(x) = P.x*x + P.y"]);
    assert_eq!(parse_with("f(3)", &d).unwrap().to_string(), "2*3 + 1");
}

#[test]
fn a_coordinate_that_is_not_there_says_so() {
    let d = defs(&["P = (2, 1)"]);
    let e = parse_with("P.z", &d).unwrap_err().message;
    assert!(e.contains("2 coordinates"), "{e}");
}

#[test]
fn dot_cross_and_norm_work_on_constant_vectors() {
    let d = defs(&["u = vector(1, 2, 3)", "v = vector(4, 5, 6)", "P = (3, 4)"]);
    assert_eq!(parse_with("dot(u, v)", &d).unwrap().to_string(), "32");
    assert_eq!(shown("cross(u, v)", &d), "vector(-3, 6, -3)");
    assert_eq!(parse_with("norm(P)", &d).unwrap().to_string(), "5");
    assert_eq!(parse_with("2*dot(u, v) + 1", &d).unwrap().to_string(), "2*32 + 1");
    // a plane vector meets a space one: padded
    assert_eq!(parse_with("dot(ihat, khat)", &d).unwrap().to_string(), "0");
    assert_eq!(shown("cross(ihat, jhat)", &d), "vector(0, 0, 1)");
    assert_eq!(shown("cross(u, v) + khat", &d), "vector(-3, 6, -2)");
    assert_eq!(parse_with("norm(cross(ihat, jhat))", &d).unwrap().to_string(), "1");
}

#[test]
fn a_point_or_vector_is_not_a_number() {
    let d = defs(&["P = (2, 1)", "v = vector(1, 2)"]);
    // by the rules' table (R3b): what each operand is
    assert_eq!(error("P + 1", &d), "a sum needs two values of the same shape; P is ℝ², the number is ℝ");
    assert_eq!(
        error("2 - P", &d),
        "a difference needs two values of the same shape; the number is ℝ, P is ℝ²"
    );
    assert!(error("v*v", &d).contains("(for two vectors: dot(v, v), cross(v, v)); v is ℝ²"));
    // not rules on shapes: what to write instead
    for text in ["v^2", "1/v"] {
        let e = error(text, &d);
        assert!(e.contains("vector"), "{text}: {e}");
    }
    let e = parse_with("sin(P)", &d).unwrap_err().message;
    assert!(e.contains("point") && e.contains("not a number"), "{e}");
    let e = parse_with("2*ihat", &d).unwrap_err().message;
    assert!(e.contains("unit vector"), "{e}");
    let e = parse_with("(1, 2)", &d).unwrap_err().message;
    assert!(e.contains("point"), "{e}");
    let e = parse_with("vector(1, 2)", &d).unwrap_err().message;
    assert!(e.contains("vector"), "{e}");
}

#[test]
fn bad_shapes_are_errors_not_panics() {
    let d = defs(&["P = (2, 1)"]);
    assert!(error("(1, 2, 3, 4)", &d).contains("2 or 3 coordinates"));
    assert!(error("vector(1)", &d).contains("vector()"));
    assert!(!error("vector()", &d).is_empty());
    assert!(error("vector(1, 2, 3, 4)", &d).contains("2 or 3"));
    // constant: no variables
    assert!(error("(x, 1)", &d).contains("constant"));
    // dot takes two vectors
    assert!(error("dot(P, 2)", &d).contains("dot"));
}

#[test]
fn the_row_form_is_an_error_saying_how_to_write_a_row() {
    // decision 2: [1, 2, 3] is kept free for lists; 9d reads [[1, 2, 3]] as a matrix
    let d = Definitions::default();
    let e = parse_with("[1, 2, 3]", &d).unwrap_err().message;
    assert!(e.contains("[[1, 2, 3]]") || e.contains("row"), "{e}");
}

#[test]
fn definitions_in_any_order_and_with_errors() {
    // used before defined
    let d = defs(&["Q = P + vector(1, 1)", "P = (2, 1)"]);
    assert_eq!(shown("Q", &d), "point(3, 2)");
    // a broken point is blamed, not "unknown variable"
    let (_, problems) = defs_each(&["P = (1, 2, 3, 4)", "Q = P + ihat"]);
    assert!(problems[0].as_ref().unwrap().contains("2 or 3"));
    assert!(problems[1].as_ref().unwrap().contains("error"), "{problems:?}");
    // a cycle
    let (_, problems) = defs_each(&["P = Q + ihat", "Q = P + ihat"]);
    assert!(problems.iter().all(|p| p.as_ref().is_some_and(|p| p.contains("Circular"))), "{problems:?}");
    // variables
    let (_, problems) = defs_each(&["P = (x, 1)"]);
    assert!(problems[0].as_ref().unwrap().contains("constant"), "{problems:?}");
}

#[test]
fn names_cannot_be_the_new_words() {
    assert!(parse_definition("vector = 2").is_err());
    assert!(parse_definition("vectors = 2").is_ok());
}

#[test]
fn dividing_a_point_or_vector_by_zero_is_an_error_exactly_or_as_a_number() {
    let d = defs(&["v = vector(2, 1)", "P = (2, 1)", "c = 0"]);
    for text in ["v/0", "P/0", "v/0.0", "v/(2 - 2)", "v/c", "vector(1, 2)/0"] {
        assert_eq!(error(text, &d), "division by zero", "{text}");
    }
    assert_eq!(shown("v/2", &d), "vector(1, 0.5)");
}

#[test]
fn position_is_where_a_point_is() {
    let d = defs(&["P = (2, 1)", "Q = (1, 2, 3)", "s = sqrt(2)", "R = (s, 0)"]);
    assert_eq!(d.shaped("P").unwrap().position(), Some([2.0, 1.0, 0.0]));
    assert_eq!(d.shaped("Q").unwrap().position(), Some([1.0, 2.0, 3.0]));
    let r = d.shaped("R").unwrap().position().unwrap();
    assert!((r[0] - 2f64.sqrt()).abs() < 1e-12);
}
