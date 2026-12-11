//! Tangent lines and planes: `linearize`, the `tangent(f, a[, b])` function, and
//! `parse_tangent_with` for the `tangent <surface> at (a, b)` plot.

mod common;

use common::{assert_close, p};
use mathcore::{
    Axis, Definitions, compile, linearize, parse, parse_definition, parse_tangent_with, parse_with,
};
use proptest::prelude::*;

fn defs(texts: &[&str]) -> Definitions {
    let list: Vec<_> = texts.iter().map(|t| parse_definition(t).unwrap()).collect();
    Definitions::new(&list).unwrap()
}

#[test]
fn linearize_prints_like_a_textbook() {
    let plane = linearize(&p("x^2 + y^2"), &["x", "y"], &[1.0, 2.0]).unwrap();
    assert_eq!(plane.to_string(), "5 + 2*(x - 1) + 4*(y - 2)");
    // negative slopes subtract, negative points add, slopes of 0 and points at 0 drop out
    let plane = linearize(&p("x^2 - y^3"), &["x", "y"], &[-1.0, 0.0]).unwrap();
    assert_eq!(plane.to_string(), "1 - 2*(x + 1)");
    let line = linearize(&p("x^2"), &["x"], &[0.0]).unwrap();
    assert_eq!(line.to_string(), "0");
    let line = linearize(&p("3x + 2"), &["x"], &[0.0]).unwrap();
    assert_eq!(line.to_string(), "2 + 3*x");
    // a slope of 1 is just the shift
    let plane = linearize(&p("(x^2 + y^2)/8"), &["x", "y"], &[4.0, -2.0]).unwrap();
    assert_eq!(plane.to_string(), "2.5 + (x - 4) - 0.5*(y + 2)");
    assert_eq!(linearize(&p("x - x^2"), &["x"], &[1.0]).unwrap().to_string(), "-(x - 1)");
}

#[test]
fn linearize_refuses_points_where_it_has_no_tangent() {
    let err = linearize(&p("sqrt(x)"), &["x"], &[-1.0]).unwrap_err().to_string();
    assert!(err.contains("isn't defined at x = -1"), "{err}");
    let err = linearize(&p("sqrt(x^2 + y^2)"), &["x", "y"], &[0.0, 0.0]).unwrap_err().to_string();
    assert!(err.contains("isn't differentiable at (0, 0)"), "{err}");
}

#[test]
fn a_kink_has_no_tangent() {
    // derivatives.md, decision 5: once a flat line y = 0 at |x|'s kink
    let err = linearize(&p("abs(x)"), &["x"], &[0.0]).unwrap_err().to_string();
    assert!(err.contains("isn't differentiable at x = 0"), "{err}");
    let err = linearize(&p("abs(x) + y"), &["x", "y"], &[0.0, 1.0]).unwrap_err().to_string();
    assert!(err.contains("isn't differentiable at (0, 1)"), "{err}");
    // away from the kink, as before
    assert_eq!(linearize(&p("abs(x)"), &["x"], &[1.0]).unwrap().to_string(), "1 + (x - 1)");
    // the cost, accepted: x|x| has slope 0 at 0, but the product rule meets |x|'s kink
    assert!(linearize(&p("x*abs(x)"), &["x"], &[0.0]).is_err());
}

#[test]
fn the_tangent_function() {
    assert_eq!(p("tangent(x^2 + y^2, 1, 2)").to_string(), "5 + 2*(x - 1) + 4*(y - 2)");
    assert_eq!(p("tangent(x^3, 2)").to_string(), "8 + 12*(x - 2)");
    // the point can be any number-valued expression, or defined constants
    let line = p("tangent(sin(x), pi/2)");
    assert_close(compile(&line, &["x"]).unwrap().eval(&[0.3]), 1.0, 0.0, 1e-15); // flat at the top
    let d = defs(&["a = 1", "b = 2"]);
    assert_eq!(parse_with("tangent(x^2 + y^2, a, b)", &d).unwrap().to_string(), "5 + 2*(x - 1) + 4*(y - 2)");
    // it's an ordinary expression from then on
    assert_eq!(p("2*tangent(x^2, 1)").to_string(), "2*(1 + 2*(x - 1))");
}

#[test]
fn bad_tangent_calls() {
    for (bad, message) in [
        ("tangent(x^2)", "tangent(f, a) or tangent(f, a, b)"),
        ("tangent(x^2, 1, 2, 3)", "tangent(f, a) or tangent(f, a, b)"),
        ("tangent(x^2 + y, 1)", "tangent(f, a) is a line in x: f can't use y"),
        ("tangent(x*y*z, 1, 2)", "tangent(f, a, b) is a plane in x and y: f can't use z"),
        ("tangent(x^2, t)", "the point has to be numbers"),
        ("tangent(x^2, 1/0)", "the point has to be finite"),
        ("tangent(1/x, 0)", "isn't defined at x = 0"),
    ] {
        let err = parse(bad).unwrap_err().to_string();
        assert!(err.contains(message), "{bad}: {err}");
    }
}

#[test]
fn a_tangent_plane_plot() {
    let t = parse_tangent_with("z = x^2 + y^2 at (1, 2)", &Definitions::default()).unwrap();
    assert_eq!(t.point, [1.0, 2.0]);
    assert_eq!(t.height, 5.0);
    assert_eq!(t.plane.text, "z = 5 + 2*(x - 1) + 4*(y - 2)");
    assert_eq!(t.surface.inputs, [Axis::X, Axis::Y]);
    // other surfaces: x = g(y, z) is linearized in y and z
    let t = parse_tangent_with("x = y*z at (2, 3)", &Definitions::default()).unwrap();
    assert_eq!(t.plane.text, "x = 6 + 3*(y - 2) + 2*(z - 3)");
    // the point can use definitions (and so be slid around)
    let t = parse_tangent_with("z = x*y at (a, 2a)", &defs(&["a = 1.5"])).unwrap();
    assert_eq!(t.point, [1.5, 3.0]);
}

#[test]
fn bad_tangent_plots() {
    for (bad, message) in [
        ("z = x^2 + y^2", "tangent z = x^2 + y^2 at (1, 2)"),
        ("z = x^2 + y^2 at 1", "tangent needs a point of ℝ²; 'z = x^2 + y^2' is ℝ² → ℝ, the number is ℝ"),
        (
            "z = x^2 + y^2 at (1, 2, 3)",
            "tangent needs a point of ℝ²; 'z = x^2 + y^2' is ℝ² → ℝ, the point is ℝ³",
        ),
        (
            "y = 3 at (1, 2)",
            "tangent needs a function ℝⁿ → ℝ and a point of ℝⁿ; 'y = 3' is ℝ, the point is ℝ²",
        ),
        ("z = x^2 + y^2 at (x, 2)", "the point has to be numbers"),
        ("z = sqrt(x^2 + y^2) at (0, 0)", "isn't differentiable at (0, 0)"),
    ] {
        let err = parse_tangent_with(bad, &Definitions::default()).unwrap_err().to_string();
        assert!(err.contains(message), "{bad}: {err}");
    }
}

proptest! {
    /// The tangent plane touches the surface at the point, with the same slopes there
    /// (for a smooth surface, at a point where it's defined).
    #[test]
    fn the_plane_touches_with_the_same_slopes(a in -2.0f64..2.0, b in -2.0f64..2.0, k in 1usize..5) {
        let surface = ["sin(x)*cos(y)", "x^2*y - y^3", "exp(x/3)*atan(y)", "x*y + 2x - y", "ln(2 + x^2 + y^2)"][k - 1];
        let f = compile(&p(surface), &["x", "y"]).unwrap();
        let plane = compile(&linearize(&p(surface), &["x", "y"], &[a, b]).unwrap(), &["x", "y"]).unwrap();
        assert_close(plane.eval(&[a, b]), f.eval(&[a, b]), 1e-12, 1e-12);
        // near the point, the gap is second order: about h² (a wrong slope would make it ~h)
        let gap = |h: f64| (f.eval(&[a + h, b + h]) - plane.eval(&[a + h, b + h])).abs();
        prop_assert!(gap(1e-3) <= 1e-4, "{surface} at ({a}, {b}): {}", gap(1e-3));
    }
}

#[test]
fn splitting_a_tangent_plot_text() {
    use mathcore::split_tangent_text;
    assert_eq!(split_tangent_text("z = x^2 + y^2 at (1, 2)"), Some(("z = x^2 + y^2", vec!["1", "2"])));
    assert_eq!(split_tangent_text("z = f(x, y) at ( a , 2*b )"), Some(("z = f(x, y)", vec!["a", "2*b"])));
    assert_eq!(split_tangent_text("z = x*y at (max(1, 2), 3)"), Some(("z = x*y", vec!["max(1, 2)", "3"])));
    // any number of coordinates splits; parse_tangent_with checks there are as many as inputs
    assert_eq!(split_tangent_text("z = x*y at 1"), Some(("z = x*y", vec!["1"])));
    for bad in ["z = x*y", "z = x*y at (1, 2) extra", "z = x*y at (1"] {
        assert_eq!(split_tangent_text(bad), None, "{bad}");
    }
}

// ---- tangent lines (a curve's tangent, as a plot) ----

#[test]
fn a_tangent_line_plot() {
    let t = parse_tangent_with("y = x^2 at 1", &Definitions::default()).unwrap();
    assert_eq!(t.point, [1.0]);
    assert_eq!(t.height, 1.0);
    assert_eq!(t.plane.text, "y = 1 + 2*(x - 1)");
    assert_eq!(t.contact(), [1.0, 1.0, 0.0]);
    assert_eq!(t.at(&[3.0]), [3.0, 5.0, 0.0]);
    // in parentheses too, any curve, and with constants
    let t = parse_tangent_with("x = y^3 at (2)", &Definitions::default()).unwrap();
    assert_eq!(t.plane.text, "x = 8 + 12*(y - 2)");
    let t = parse_tangent_with("z = sin(x) at a", &defs(&["a = 0"])).unwrap();
    assert_eq!(t.plane.text, "z = x");
    assert_eq!(mathcore::split_tangent_text("y = x^2 at 1"), Some(("y = x^2", vec!["1"])));
}

#[test]
fn bad_tangent_lines() {
    for (bad, message) in [
        ("y = x^2 at (1, 2)", "tangent needs a point of ℝ; 'y = x^2' is ℝ → ℝ, the point is ℝ²"),
        ("z = x*y at 1", "tangent needs a point of ℝ²; 'z = x*y' is ℝ² → ℝ, the number is ℝ"),
        ("y = 3 at 1", "tangent needs a function ℝⁿ → ℝ and a point of ℝⁿ; 'y = 3' is ℝ"),
        ("y = sqrt(x) at 0", "isn't differentiable at x = 0"),
    ] {
        let err = parse_tangent_with(bad, &Definitions::default()).unwrap_err().to_string();
        assert!(err.contains(message), "{bad}: {err}");
    }
}

/// R3d3: a tangent is drawn as its graph is, so its line or plane is over the graph's inputs
/// even where a slope is 0 and drops out of the formula.
#[test]
fn the_plane_is_over_the_graphs_inputs_used_or_not() {
    let defs = Definitions::default();
    let tangent = parse_tangent_with("z = x^2 + y at (0, 1)", &defs).unwrap();
    assert_eq!(tangent.plane.text, "z = 1 + (y - 1)");
    assert_eq!(tangent.plane.inputs, [Axis::X, Axis::Y]);
    assert_eq!(tangent.plane.eval(&[5.0, 3.0]), 3.0);
    // flat at a critical point: still a plane in x and y, and a line in x
    let tangent = parse_tangent_with("z = x^2 + y^2 at (0, 0)", &defs).unwrap();
    assert_eq!((tangent.plane.text.as_str(), &tangent.plane.inputs[..]), ("z = 0", &[Axis::X, Axis::Y][..]));
    let tangent = parse_tangent_with("y = x^2 at 0", &defs).unwrap();
    assert_eq!(tangent.plane.inputs, [Axis::X]);
}
