//! `graph_of`: a defined function as a graph to plot by name (Revision R, step R1a).
//! Its parameters are its inputs, matched to axes by name; the output is the axis left over,
//! by the same rule as a typed equation with no left side.

mod common;

use common::assert_close;
use mathcore::Axis::{X, Y, Z};
use mathcore::{Axis, Definition, Definitions, graph_of, parse_definition};

fn defs(texts: &[&str]) -> Definitions {
    let list: Vec<Definition> = texts.iter().map(|t| parse_definition(t).unwrap()).collect();
    Definitions::new(&list).unwrap_or_else(|e| panic!("Definitions::new({texts:?}): {e}"))
}

fn graph_error(texts: &[&str], name: &str) -> String {
    graph_of(name, &defs(texts)).expect_err("should be refused").to_string()
}

#[test]
fn a_surface() {
    let eq = graph_of("f", &defs(&["f(x, y) = x^2 + y^2"])).unwrap();
    assert_eq!((eq.output, eq.inputs.as_slice()), (Z, [X, Y].as_slice()));
    assert_eq!(eq.text, "z = f(x, y)");
    assert_eq!(eq.eval(&[1.0, 2.0]), 5.0);
}

#[test]
fn the_axes_follow_the_parameter_names() {
    let cases: [(&str, Axis, &[Axis], &str); 6] = [
        ("f(x) = x^2", Y, &[X], "y = f(x)"),
        ("f(y) = y^2", X, &[Y], "x = f(y)"),
        ("f(z) = z^2", Y, &[Z], "y = f(z)"),
        ("f(y, z) = y*z", X, &[Y, Z], "x = f(y, z)"),
        ("f(x, z) = x*z", Y, &[X, Z], "y = f(x, z)"),
        ("f(y, x) = y - x", Z, &[X, Y], "z = f(y, x)"),
    ];
    for (definition, output, inputs, text) in cases {
        let eq = graph_of("f", &defs(&[definition])).unwrap();
        assert_eq!(
            (eq.output, eq.inputs.as_slice(), eq.text.as_str()),
            (output, inputs, text),
            "{definition}"
        );
    }
}

#[test]
fn arguments_go_in_axis_order_whatever_the_parameter_order() {
    // inputs are always in x, y, z order, so eval takes (x, y) even for f(y, x)
    let eq = graph_of("f", &defs(&["f(y, x) = y - 2*x"])).unwrap();
    assert_eq!(eq.eval(&[1.0, 5.0]), 3.0);
}

#[test]
fn a_parameter_the_body_ignores_is_still_an_input() {
    // f(x, y) = x is a function of two variables: a surface flat in y, not the curve z = x
    let eq = graph_of("f", &defs(&["f(x, y) = x"])).unwrap();
    assert_eq!(eq.inputs, [X, Y]);
    assert_eq!(eq.eval(&[3.0, 9.0]), 3.0);
    let eq = graph_of("f", &defs(&["f(x) = 4"])).unwrap();
    assert_eq!((eq.output, eq.inputs.as_slice()), (Y, [X].as_slice()));
    assert_eq!(eq.eval(&[7.0]), 4.0);
}

#[test]
fn other_definitions_are_written_out() {
    let defs = defs(&["a = 2", "g(x) = a*x", "f(x, y) = g(x) + y + integrate(t, t, 0, y)"]);
    let eq = graph_of("f", &defs).unwrap();
    assert_close(eq.eval(&[1.0, 2.0]), 2.0 + 2.0 + 2.0, 1e-12, 1e-12);
}

#[test]
fn refusals() {
    assert_eq!(graph_error(&["f(x) = x"], "q"), "There's no function named q");
    assert_eq!(graph_error(&["a = 2"], "a"), "a is a constant, not a function");
    assert_eq!(
        graph_error(&["f(a, b) = a*b"], "f"),
        "To plot f, its parameters must be axes (x, y, z), like f(x, y); a, b aren't"
    );
    assert_eq!(
        graph_error(&["f(x, s) = x*s"], "f"),
        "To plot f, its parameters must be axes (x, y, z), like f(x, y); s isn't"
    );
    assert_eq!(
        graph_error(&["f(t) = t^2"], "f"),
        "To plot f, its parameters must be axes (x, y, z), like f(x, y); t isn't"
    );
    assert_eq!(graph_error(&["f(x, y, z) = x*y*z"], "f"), "f has 3 inputs; a graph can have at most 2");
}
