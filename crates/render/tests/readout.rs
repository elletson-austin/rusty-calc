//! Ported from test_readout.py.

use document::{Color, Plane, Plot, PlotKind};
use mathcore::parse_equation;
use render::{ReadoutLine, plane_point, readout};

const RED: Color = [1.0, 0.0, 0.0];
const BLUE: Color = [0.0, 0.0, 1.0];

fn graph(text: &str, color: Color) -> Plot {
    Plot::graph(parse_equation(text).unwrap(), color).unwrap()
}

fn contour(text: &str) -> Plot {
    Plot::new(parse_equation(text).unwrap(), RED, PlotKind::Contour { interval: None, bold: None }).unwrap()
}

fn texts(lines: &[ReadoutLine]) -> Vec<&str> {
    lines.iter().map(|l| l.text.as_str()).collect()
}

fn line(text: &str, color: Color, marker: Option<(f64, f64)>) -> ReadoutLine {
    ReadoutLine { text: text.to_string(), color: Some(color), marker }
}

// ---- pixel → plane --------------------------------------------------------------------

#[test]
fn plane_point_corners() {
    let (size, h_range, v_range) = ((200.0, 100.0), (-10.0, 10.0), (0.0, 5.0));
    assert_eq!(plane_point((0.0, 0.0), size, h_range, v_range), (-10.0, 5.0)); // top-left
    assert_eq!(plane_point((200.0, 100.0), size, h_range, v_range), (10.0, 0.0)); // bottom-right
    assert_eq!(plane_point((100.0, 50.0), size, h_range, v_range), (0.0, 2.5)); // center
}

// ---- the cursor line ------------------------------------------------------------------

#[test]
fn first_line_is_the_cursor_in_plane_axes() {
    let lines = readout([], Plane::Xz, (1.5, -2.25), 0.01);
    assert_eq!(lines, [ReadoutLine { text: "x = 1.50,  z = -2.25".into(), color: None, marker: None }]);
}

#[test]
fn cursor_rounds_to_pixel_size() {
    assert_eq!(readout([], Plane::Xy, (1.23456, 6.54321), 0.1)[0].text, "x = 1.2,  y = 6.5");
    assert_eq!(readout([], Plane::Xy, (1234.5, -0.4), 5.0)[0].text, "x = 1234,  y = 0"); // no "-0"
}

#[test]
fn yz_view_puts_z_first() {
    assert_eq!(readout([], Plane::Yz, (1.0, 2.0), 1.0)[0].text, "z = 1,  y = 2");
}

// ---- curves ---------------------------------------------------------------------------

#[test]
fn curve_value_at_cursor() {
    let plots = [graph("y = x^2", RED)];
    let lines = readout(&plots, Plane::Xy, (1.5, 0.0), 0.01);
    assert_eq!(lines[1], line("y = x^2:  y = 2.25", RED, Some((1.5, 2.25))));
}

#[test]
fn curve_is_evaluated_at_the_shown_coordinate() {
    // The cursor shows x = 1.5, so y must be 1.5^2, not 1.5003^2
    let plots = [graph("y = x^2", RED)];
    assert_eq!(readout(&plots, Plane::Xy, (1.5003, 0.0), 0.01)[1].text, "y = x^2:  y = 2.25");
}

#[test]
fn sideways_curve_reads_along_vertical_axis() {
    let plots = [graph("x = y^2", RED)];
    let lines = readout(&plots, Plane::Xy, (0.0, 3.0), 1.0);
    assert_eq!(lines[1].text, "x = y^2:  x = 9");
    assert_eq!(lines[1].marker, Some((9.0, 3.0))); // (h, v): x is horizontal
}

#[test]
fn constant_curve() {
    let plots = [graph("y = 3", RED)];
    let lines = readout(&plots, Plane::Xy, (7.0, 0.0), 1.0);
    assert_eq!(lines[1].text, "y = 3:  y = 3");
    assert_eq!(lines[1].marker, Some((7.0, 3.0)));
}

#[test]
fn curve_not_in_plane_is_skipped() {
    assert_eq!(readout(&[graph("z = x", RED)], Plane::Xy, (1.0, 1.0), 1.0).len(), 1);
}

#[test]
fn undefined_value() {
    let plots = [graph("y = sqrt(x)", RED), graph("y = 1/x", RED)];
    let lines = readout(&plots, Plane::Xy, (-1.0, 0.0), 1.0);
    assert_eq!(lines[1], line("y = sqrt(x):  undefined", RED, None));
    let lines = readout(&[graph("y = 1/x", RED)], Plane::Xy, (0.0, 0.0), 1.0);
    assert_eq!(lines[1].text, "y = 1/x:  undefined");
}

#[test]
fn integral_curve() {
    let plots = [graph("y = integrate(cos(t), t, 0, x)", RED)];
    let lines = readout(&plots, Plane::Xy, (std::f64::consts::FRAC_PI_2, 0.0), 1e-6);
    assert!(lines[1].text.ends_with("y = 1"), "{}", lines[1].text);
}

// ---- surfaces and contours ------------------------------------------------------------

#[test]
fn surface_value_at_cursor() {
    let lines = readout(&[graph("z = x^2 + y^2", RED)], Plane::Xy, (1.0, 2.0), 1.0);
    assert_eq!(lines[1], line("z = x^2 + y^2:  z = 5", RED, None));
}

#[test]
fn surface_inputs_follow_axis_names_not_screen_order() {
    // yz view: z is horizontal, y vertical. x = y - 10z must still get y and z right.
    let lines = readout(&[graph("x = y - 10z", RED)], Plane::Yz, (1.0, 3.0), 1.0); // z = 1, y = 3
    assert_eq!(lines[1].text, "x = y - 10z:  x = -7");
}

#[test]
fn surface_in_other_plane_is_skipped() {
    assert_eq!(readout(&[graph("z = x*y", RED)], Plane::Xz, (1.0, 1.0), 1.0).len(), 1);
}

#[test]
fn surface_and_contour_of_same_equation_shown_once() {
    let plots = [graph("z = x*y", BLUE), contour("z = x*y")];
    let lines = readout(&plots, Plane::Xy, (2.0, 3.0), 1.0);
    assert_eq!(lines[1..], [line("z = x*y:  z = 6", BLUE, None)]);
}

#[test]
fn values_use_significant_digits() {
    let lines = readout(&[graph("z = x/y", RED)], Plane::Xy, (1.0, 3.0), 1.0);
    assert_eq!(lines[1].text, "z = x/y:  z = 0.33333");
}

#[test]
fn order_follows_the_document() {
    let plots = [graph("y = x", BLUE), graph("y = 2x", RED)];
    let lines = readout(&plots, Plane::Xy, (1.0, 0.0), 1.0);
    assert_eq!(texts(&lines[1..]), ["y = x:  y = 1", "y = 2x:  y = 2"]);
}

#[test]
fn readout_is_deterministic() {
    let plots = [graph("y = x^2", RED), graph("z = x*y", RED), graph("x = sin(z)", RED)];
    for plane in Plane::ALL {
        assert_eq!(readout(&plots, plane, (0.5, 0.25), 0.01), readout(&plots, plane, (0.5, 0.25), 0.01));
    }
}

#[test]
fn parametric_curves_have_no_line() {
    let circle =
        mathcore::parse_parametric_with("(cos(t), sin(t))", &mathcore::Definitions::default()).unwrap();
    let circle = Plot::parametric(circle, RED).unwrap();
    let lines = readout([&circle, &graph("y = x", BLUE)], Plane::Xy, (0.5, 0.5), 0.01);
    assert_eq!(texts(&lines), ["x = 0.50,  y = 0.50", "y = x:  y = 0.5"]);
}

#[test]
fn a_gradient_field_reads_out_its_gradient() {
    let grad =
        Plot::new(parse_equation("z = x^2*y").unwrap(), BLUE, PlotKind::Gradient { normed: false }).unwrap();
    let surface = graph("z = x^2*y", RED);
    let lines = readout([&surface, &grad], Plane::Xy, (2.0, 3.0), 0.01);
    // ∇ = (2xy, x²) = (12, 4) at (2, 3); the surface's own value too (the same text, not skipped)
    assert_eq!(
        texts(&lines),
        ["x = 2.00,  y = 3.00", "z = x^2*y:  z = 12", "gradient z = x^2*y:  ∇ = (12, 4)"]
    );
}

// ---- hessdet (M5) ----

fn hessdet(text: &str) -> Plot {
    let h = mathcore::parse_hessdet_with(text, &mathcore::Definitions::default()).unwrap();
    Plot::hessdet(h, [1.0, 0.0, 0.0], None, None).unwrap()
}

#[test]
fn a_hessdet_reads_out_d_and_the_tests_verdict() {
    let at = |plot: &Plot, h: f64, v: f64| readout([plot], Plane::Xy, (h, v), 0.01)[1].text.clone();
    let saddle = hessdet("z = x^2 - y^2");
    assert_eq!(at(&saddle, 1.0, 1.0), "hessdet z = x^2 - y^2:  D = -4,  saddle if critical");
    let bowl = hessdet("z = x^2 + y^2");
    assert_eq!(at(&bowl, 0.0, 0.0), "hessdet z = x^2 + y^2:  D = 4,  min if critical");
    let cap = hessdet("z = -x^2 - y^2");
    assert_eq!(at(&cap, 0.0, 0.0), "hessdet z = -x^2 - y^2:  D = 4,  max if critical");
    let monkey = hessdet("z = x^3 - 3x*y^2");
    assert_eq!(at(&monkey, 0.0, 0.0), "hessdet z = x^3 - 3x*y^2:  D = 0,  test fails");
    let root = hessdet("z = sqrt(x) + y^2");
    assert_eq!(at(&root, -1.0, 0.0), "hessdet z = sqrt(x) + y^2:  undefined");
    // beside its own surface, both show (a hessdet isn't the surface's value)
    let surface = graph("z = x^2 - y^2", [0.0, 1.0, 0.0]);
    assert_eq!(readout([&surface, &saddle], Plane::Xy, (1.0, 1.0), 0.01).len(), 3);
}

#[test]
fn a_restricted_plot_reads_out_only_inside_its_region() {
    let mut doc = document::Document::default();
    for (indent, text) in [(0, "y = x^2"), (1, "plot {0 <= x <= 2}")] {
        doc = document::actions::insert_line(&doc, usize::MAX, indent, text).doc;
    }
    let plot = doc.plot(doc.entries()[1].id).unwrap().clone();
    assert_eq!(readout([&plot], Plane::Xy, (1.0, 0.0), 0.01).len(), 2, "inside: the cursor, and y");
    assert_eq!(readout([&plot], Plane::Xy, (3.0, 0.0), 0.01).len(), 1, "outside: just the cursor");
}

// ---- ODE fields (Step 5c) ----

fn field(system: &str, kind: PlotKind) -> Plot {
    field_in(system, kind, false)
}

/// The field of `system` drawn as `kind`, in its phase plane when `phase` (5d).
fn field_in(system: &str, kind: PlotKind, phase: bool) -> Plot {
    let defs = mathcore::Definitions::default();
    let field = mathcore::plane_field(&mathcore::parse_ode_with(system, &defs).unwrap(), phase).unwrap();
    Plot::field(field, BLUE, kind).unwrap()
}

#[test]
fn a_field_reads_out_its_rates_once() {
    let arrows = field("x' = y, y' = -x", PlotKind::Arrows { normed: false });
    let slopes = field("x' = y, y' = -x", PlotKind::Slopes);
    let lines = readout([&arrows, &slopes], Plane::Xy, (2.0, 3.0), 0.01);
    assert_eq!(texts(&lines), ["x = 2.00,  y = 3.00", "x' = y, y' = -x:  (x', y') = (3, -2)"]);
    // one equation: its slope there
    let lines = readout([&field("y' = x - y", PlotKind::Slopes)], Plane::Xy, (2.0, 3.0), 0.01);
    assert_eq!(texts(&lines)[1], "y' = x - y:  y' = -1");
    let lines = readout([&field("y' = 1/x", PlotKind::Slopes)], Plane::Xy, (0.0, 3.0), 0.01);
    assert_eq!(texts(&lines)[1], "y' = 1/x:  undefined");
    // only in xy, where it's drawn
    assert_eq!(readout([&slopes], Plane::Xz, (2.0, 3.0), 0.01).len(), 1);
}

#[test]
fn a_phase_field_reads_out_y_prime_and_y_double_prime() {
    let phase = field_in("y'' = -y - 0.5*y'", PlotKind::Slopes, true);
    let lines = readout([&phase], Plane::Xy, (2.0, 1.0), 0.01);
    assert_eq!(texts(&lines)[1], "y'' = -y - 0.5*y':  (y', y'') = (1, -2.5)");
}
