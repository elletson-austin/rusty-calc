//! M5: the Hessian determinant, D = f_aa·f_bb − f_ab² (the second derivative test):
//! `hessian_det`, the `hessdet(f, x, y)` function, and `parse_hessdet_with` for the plot.

mod common;

use common::{assert_close, p};

fn close(actual: f64, expected: f64) {
    assert_close(actual, expected, 1e-9, 1e-9);
}
use mathcore::{
    Axis, Definitions, Extremum, Verdict, compile, diff, hessian_det, if_critical, parse, parse_definition,
    parse_hessdet_with, test_fails,
};
use proptest::prelude::*;

fn defs(texts: &[&str]) -> Definitions {
    let list: Vec<_> = texts.iter().map(|t| parse_definition(t).unwrap()).collect();
    Definitions::new(&list).unwrap()
}

/// D of `f` in x and y, evaluated at (x, y).
fn d_at(f: &str, x: f64, y: f64) -> f64 {
    let d = hessian_det(&p(f), "x", "y").unwrap();
    compile(&d, &["x", "y"]).unwrap().eval(&[x, y])
}

#[test]
fn the_classic_cases() {
    assert_eq!(hessian_det(&p("x^2 + y^2"), "x", "y").unwrap().to_string(), "4");
    assert_eq!(hessian_det(&p("x^2 - y^2"), "x", "y").unwrap().to_string(), "-4");
    assert_eq!(hessian_det(&p("x*y"), "x", "y").unwrap().to_string(), "-1");
    // the monkey saddle: f_xx = 6x, f_yy = -6x, f_xy = -6y, so D = -36x² - 36y²
    for (x, y) in [(0.0, 0.0), (1.0, 2.0), (-0.5, 3.0)] {
        close(d_at("x^3 - 3x*y^2", x, y), -36.0 * x * x - 36.0 * y * y);
    }
}

#[test]
fn the_variables_are_the_ones_given() {
    // in y and z, x is a constant: f = x*y^2*z → f_yy = 2xz, f_zz = 0, f_yz = 2xy
    let d = hessian_det(&p("x*y^2*z"), "y", "z").unwrap();
    let value = compile(&d, &["x", "y", "z"]).unwrap().eval(&[2.0, 3.0, 5.0]);
    close(value, -(2.0 * 2.0 * 3.0f64).powi(2));
    // the order of the two variables doesn't change D
    let swapped = hessian_det(&p("x*y^2*z"), "z", "y").unwrap();
    close(compile(&swapped, &["x", "y", "z"]).unwrap().eval(&[2.0, 3.0, 5.0]), value);
}

#[test]
fn refusals() {
    let err = hessian_det(&p("x^2"), "x", "x").unwrap_err().to_string();
    assert_eq!(err, "hessdet needs two different variables, not x twice");
    // max is piecewise linear, so since D4 its Hessian is 0 off the crease and has no
    // value on it (x = y), where max has no second derivative. It used to be refused.
    let crease = hessian_det(&p("max(x, y)"), "x", "y").unwrap();
    let at = compile(&crease, &["x", "y"]).unwrap();
    close(at.eval(&[1.0, 2.0]), 0.0);
    close(at.eval(&[2.0, 1.0]), 0.0);
    assert!(at.eval(&[1.0, 1.0]).is_nan(), "no second derivative along x = y");
    // polygamma's order is still no place for a derivative
    assert!(hessian_det(&p("polygamma(x, y)"), "x", "y").is_err(), "what diff refuses");
}

#[test]
fn the_function_is_written_out_while_parsing() {
    assert_eq!(parse("hessdet(x^2 - y^2, x, y)").unwrap().to_string(), "-4");
    let monkey = parse("hessdet(x^3 - 3x*y^2, x, y)").unwrap();
    close(compile(&monkey, &["x", "y"]).unwrap().eval(&[1.0, 2.0]), -180.0);
    // so diff never sees a call: ∂/∂x of -36x² - 36y² is -72x
    let dx = diff(&monkey, "x").unwrap();
    close(compile(&dx, &["x", "y"]).unwrap().eval(&[1.0, 2.0]), -72.0);
    // with a defined function and a constant
    let d =
        mathcore::parse_with("hessdet(f(x, y), x, y)", &defs(&["a = 3", "f(u, v) = a*u^2 + v^2"])).unwrap();
    assert_eq!(d.to_string(), "12");
}

#[test]
fn the_function_needs_its_two_variables_written() {
    let usage = "hessdet() is written hessdet(f, x, y)";
    for text in ["hessdet(x*y)", "hessdet(x*y, x)", "hessdet(x*y, x, 2)", "hessdet(x*y, x, y, z)"] {
        let err = parse(text).unwrap_err().to_string();
        assert!(err.starts_with(usage), "{text}: {err}");
    }
    let err = parse("hessdet(x*y, y, y)").unwrap_err().to_string();
    assert!(err.starts_with("hessdet needs two different variables"), "{err}");
}

#[test]
fn the_plot_reads_a_surface_and_keeps_it() {
    let h = parse_hessdet_with("z = x^3 - 3x*y^2", &Definitions::default()).unwrap();
    assert_eq!(h.text, "z = x^3 - 3x*y^2");
    assert_eq!(h.surface.text, "z = x^3 - 3x*y^2");
    assert_eq!((h.d.inputs.clone(), h.d.output), (vec![Axis::X, Axis::Y], Axis::Z));
    close(h.d.eval(&[1.0, 2.0]), -180.0);
    // a constant D still has the surface's two inputs, so it can be drawn over them
    let bowl = parse_hessdet_with("z = x^2 + y^2", &Definitions::default()).unwrap();
    assert_eq!(bowl.d.inputs, [Axis::X, Axis::Y]);
    close(bowl.d.eval(&[7.0, -1.0]), 4.0);
    // a surface over y and z
    let side = parse_hessdet_with("x = y*z", &Definitions::default()).unwrap();
    assert_eq!((side.d.inputs.clone(), side.d.output), (vec![Axis::Y, Axis::Z], Axis::X));
    close(side.d.eval(&[1.0, 1.0]), -1.0);
}

#[test]
fn the_plot_needs_a_surface() {
    let err = parse_hessdet_with("y = x^2", &Definitions::default()).unwrap_err().to_string();
    assert_eq!(err, "hessdet needs a function ℝ² → ℝ; 'y = x^2' is ℝ → ℝ");
    assert!(parse_hessdet_with("z = q*x", &Definitions::default()).is_err());
}

#[test]
fn the_verdict_is_the_second_derivative_test() {
    let none = Definitions::default();
    let bowl = parse_hessdet_with("z = x^2 + y^2", &none).unwrap();
    assert_eq!(bowl.verdict(&[0.0, 0.0]).as_ref().and_then(Verdict::found), Some(&Extremum::Min));
    let cap = parse_hessdet_with("z = -x^2 - y^2", &none).unwrap();
    assert_eq!(cap.verdict(&[0.0, 0.0]).as_ref().and_then(Verdict::found), Some(&Extremum::Max));
    let saddle = parse_hessdet_with("z = x^2 - y^2", &none).unwrap();
    assert_eq!(saddle.verdict(&[3.0, 1.0]).as_ref().and_then(Verdict::found), Some(&Extremum::Saddle));
    let monkey = parse_hessdet_with("z = x^3 - 3x*y^2", &none).unwrap();
    assert_eq!(
        monkey.verdict(&[0.0, 0.0]).as_ref().map(if_critical),
        Some("test fails"),
        "D = 0: the test says nothing"
    );
    let root = parse_hessdet_with("z = sqrt(x) + y^2", &none).unwrap();
    assert_eq!(root.verdict(&[-1.0, 0.0]), None, "undefined there");
    assert_eq!(if_critical(&Verdict::approximate(Extremum::Saddle)), "saddle if critical");
    assert_eq!(if_critical(&test_fails()), "test fails");
}

/// Smooth functions of x and y built from a few pieces.
fn smooth() -> impl Strategy<Value = String> {
    let pieces = ["x^2*y", "sin(x)*cos(y)", "exp(x/3)*y", "x*y^3", "cos(x*y)", "x^4 - y^2"];
    (prop::sample::subsequence(pieces.to_vec(), 1..4), prop::collection::vec(-3i32..=3, 4)).prop_map(
        |(chosen, coefficients)| {
            chosen
                .iter()
                .zip(coefficients)
                .map(|(piece, c)| format!("{c}*({piece})"))
                .collect::<Vec<_>>()
                .join(" + ")
        },
    )
}

proptest! {
    /// D agrees with a Hessian worked out by finite differences of f itself.
    #[test]
    fn d_matches_finite_differences(f in smooth(), x in -1.5f64..1.5, y in -1.5f64..1.5) {
        let compiled = compile(&p(&f), &["x", "y"]).unwrap();
        let at = |dx: f64, dy: f64| compiled.eval(&[x + dx, y + dy]);
        let h = 1e-3;
        let fxx = (at(h, 0.0) - 2.0 * at(0.0, 0.0) + at(-h, 0.0)) / (h * h);
        let fyy = (at(0.0, h) - 2.0 * at(0.0, 0.0) + at(0.0, -h)) / (h * h);
        let fxy = (at(h, h) - at(h, -h) - at(-h, h) + at(-h, -h)) / (4.0 * h * h);
        let expected = fxx * fyy - fxy * fxy;
        let actual = d_at(&f, x, y);
        prop_assert!((actual - expected).abs() <= 1e-3 * (1.0 + expected.abs()), "{f} at ({x}, {y}): {actual} vs {expected}");
    }
}
