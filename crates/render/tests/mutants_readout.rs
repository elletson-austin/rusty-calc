//! The hover readout, line by line (round 35, T).

use document::{Color, Document, Plane, Plot, PlotKind, actions};
use mathcore::{Definitions, parse_equation};
use render::{ReadoutLine, plane_point, readout};

const RED: Color = [1.0, 0.0, 0.0];
const BLUE: Color = [0.0, 0.0, 1.0];

fn graph(text: &str) -> Plot {
    Plot::graph(parse_equation(text).unwrap(), RED).unwrap()
}

/// The plots' lines at (h, v), without the cursor's.
fn at(plots: &[&Plot], plane: Plane, h: f64, v: f64) -> Vec<String> {
    let lines = readout(plots.iter().copied(), plane, (h, v), 0.01);
    lines[1..].iter().map(|l| l.text.clone()).collect()
}

fn restricted(row: &str, drawing: &str) -> Plot {
    let mut doc = Document::default();
    for (indent, text) in [(0, row), (1, drawing)] {
        doc = actions::insert_line(&doc, usize::MAX, indent, text).doc;
    }
    doc.plot(doc.entries()[1].id).expect("a plot").clone()
}

#[test]
fn a_pixel_maps_into_ranges_that_dont_start_at_zero() {
    // a quarter across 2..12 is 4.5; a fifth down from 7 in -3..7 is 5
    assert_eq!(plane_point((50.0, 20.0), (200.0, 100.0), (2.0, 12.0), (-3.0, 7.0)), (4.5, 5.0));
}

#[test]
fn the_cursor_has_the_decimals_a_pixel_shows() {
    let cursor = |step: f64| readout([], Plane::Xy, (1.234_567, -0.000_4), step)[0].text.clone();
    assert_eq!(cursor(10.0), "x = 1,  y = 0");
    assert_eq!(cursor(1.0), "x = 1,  y = 0");
    assert_eq!(cursor(0.5), "x = 1.2,  y = 0.0");
    assert_eq!(cursor(0.1), "x = 1.2,  y = 0.0");
    assert_eq!(cursor(0.05), "x = 1.23,  y = 0.00");
    assert_eq!(cursor(0.001), "x = 1.235,  y = 0.000");
    assert_eq!(cursor(0.000_1), "x = 1.2346,  y = -0.0004");
}

#[test]
fn the_values_are_at_the_rounded_point_both_ways() {
    let plot = graph("z = x + 100*y");
    assert_eq!(at(&[&plot], Plane::Xy, 1.234, 2.345_1), ["z = x + 100*y:  z = 236.23"]);
}

#[test]
fn values_have_no_noise_and_no_minus_zero() {
    let value = |text: &str, x: f64| at(&[&graph(text)], Plane::Xy, x, 0.0).remove(0);
    assert_eq!(value("y = -x", 0.0), "y = -x:  y = 0");
    // rounded to ten decimals before the five digits
    assert_eq!(value("y = x/10^13", 1.0), "y = x/10^13:  y = 0");
    assert_eq!(value("y = x/10^9", 1.0), "y = x/10^9:  y = 1e-09");
}

#[test]
fn a_surface_reads_in_its_own_plane_only_with_no_dot() {
    let plot = graph("z = x + 2*y");
    let lines = readout([&plot], Plane::Xy, (1.0, 2.0), 1.0);
    assert_eq!(lines[1], ReadoutLine { text: "z = x + 2*y:  z = 5".into(), color: Some(RED), marker: None });
    assert!(at(&[&plot], Plane::Xz, 1.0, 2.0).is_empty());
    assert!(at(&[&plot], Plane::Yz, 1.0, 2.0).is_empty());
    // yz: z is horizontal. x = y + 10z at z = 3, y = 4
    assert_eq!(at(&[&graph("x = y + 10z")], Plane::Yz, 3.0, 4.0), ["x = y + 10z:  x = 34"]);
}

#[test]
fn a_tangent_is_named_by_its_word() {
    let tangent = restricted("y = x^2", "tangent at (1)");
    let lines = readout([&tangent], Plane::Xy, (3.0, 0.0), 1.0);
    assert_eq!(lines[1].text, format!("{}:  y = 5", tangent.label()));
    assert!(tangent.label().starts_with("tangent "));
    assert_eq!(lines[1].marker, Some((3.0, 5.0)));
}

#[test]
fn a_restricted_plot_is_there_on_its_edge() {
    let curve = restricted("y = x^2", "plot {x <= 2}");
    assert_eq!(at(&[&curve], Plane::Xy, 2.0, 0.0), ["y = x^2:  y = 4"]);
    assert!(at(&[&curve], Plane::Xy, 2.01, 0.0).is_empty());
    // the restriction's point is by axis name, not screen order: z horizontal in yz
    let surface = restricted("x = y + z", "plot {z <= 1}");
    assert_eq!(at(&[&surface], Plane::Yz, 1.0, 5.0), ["x = y + z:  x = 6"]);
    assert!(at(&[&surface], Plane::Yz, 5.0, 1.0).is_empty());
}

#[test]
fn a_hessdet_reads_only_in_its_surfaces_plane() {
    let h = mathcore::parse_hessdet_with("z = x^2 + 3*y^2", &Definitions::default()).unwrap();
    let plot = Plot::hessdet(h, RED, None, None).unwrap();
    assert_eq!(at(&[&plot], Plane::Xy, 1.0, 2.0), ["hessdet z = x^2 + 3*y^2:  D = 12,  min if critical"]);
    assert!(at(&[&plot], Plane::Xz, 1.0, 2.0).is_empty());
}

fn field(system: &str, kind: PlotKind, phase: bool) -> Plot {
    let system = mathcore::parse_ode_with(system, &Definitions::default()).unwrap();
    Plot::field(mathcore::plane_field(&system, phase).unwrap(), BLUE, kind).unwrap()
}

#[test]
fn a_fields_rates_need_both_to_be_numbers() {
    for (system, x, y) in [("x' = 1/x, y' = y", 0.0, 1.0), ("x' = x, y' = 1/y", 1.0, 0.0)] {
        let slopes = field(system, PlotKind::Slopes, false);
        assert_eq!(at(&[&slopes], Plane::Xy, x, y), [format!("{system}:  undefined")]);
    }
    let system = field("x' = x, y' = 10*y", PlotKind::Slopes, false);
    assert_eq!(at(&[&system], Plane::Xy, 2.0, 3.0), ["x' = x, y' = 10*y:  (x', y') = (2, 30)"]);
    assert!(at(&[&system], Plane::Yz, 2.0, 3.0).is_empty());
}

fn vectors(definition: &str) -> Plot {
    restricted(definition, "arrows")
}

#[test]
fn a_vector_field_reads_its_components_in_its_own_plane() {
    let plot = vectors("F(x, y) = (y, 10*x)");
    assert_eq!(at(&[&plot], Plane::Xy, 2.0, 3.0), ["F:  (3, 20)"]);
    assert!(at(&[&plot], Plane::Xz, 2.0, 3.0).is_empty());
    let lines = readout([&plot], Plane::Xy, (2.0, 3.0), 1.0);
    assert_eq!(lines[1].marker, None);
    for (definition, x, y) in [("F(x, y) = (1/x, y)", 0.0, 1.0), ("F(x, y) = (x, 1/y)", 1.0, 0.0)] {
        assert_eq!(at(&[&vectors(definition)], Plane::Xy, x, y), ["F:  undefined"]);
    }
    assert!(at(&[&vectors("F(x, y, z) = (x, y, z)")], Plane::Xy, 2.0, 3.0).is_empty());
}

#[test]
fn a_gradient_that_isnt_there_is_undefined() {
    let grad = Plot::gradient(parse_equation("z = sqrt(x) + y").unwrap(), false, BLUE).unwrap();
    assert_eq!(at(&[&grad], Plane::Xy, -1.0, 0.0), ["gradient z = sqrt(x) + y:  undefined"]);
}

fn solution(system: &str, from: &str) -> Plot {
    let defs = Definitions::default();
    let system = mathcore::parse_ode_with(system, &defs).unwrap();
    Plot::solution(mathcore::parse_solution_with(&system, from, &defs).unwrap(), RED).unwrap()
}

#[test]
fn a_solution_reads_between_its_steps() {
    // y = t + 5
    let plot = solution("y' = 1", "(0, 5) for t from -5 to 5");
    let lines = readout([&plot], Plane::Xy, (0.255, 0.0), 0.001);
    assert_eq!(lines[1].text, "y' = 1:  y = 5.255");
    assert_eq!(lines[1].color, Some(RED));
    let (h, v) = lines[1].marker.expect("a dot on the solution");
    assert!((h - 0.255).abs() < 1e-12 && (v - 5.255).abs() < 1e-9, "{h} {v}");
    // behind its start too
    assert_eq!(at(&[&plot], Plane::Xy, -2.5, 0.0), ["y' = 1:  y = 2.5"]);
    // only in xy
    assert!(at(&[&plot], Plane::Xz, 0.25, 0.0).is_empty());
    assert!(at(&[&plot], Plane::Yz, 0.25, 0.0).is_empty());
    // past what was sampled
    assert!(at(&[&plot], Plane::Xy, 1e6, 0.0).is_empty());
    assert!(at(&[&plot], Plane::Xy, -1e6, 0.0).is_empty());
}

#[test]
fn only_one_equations_graph_has_a_value() {
    let system = solution("x' = y, y' = -x", "(1, 0)");
    assert!(at(&[&system], Plane::Xy, 0.5, 0.0).is_empty());
    let phase = solution("y'' = -y", "(0, 1, 0) phase");
    assert!(at(&[&phase], Plane::Xy, 0.5, 0.0).is_empty());
}

#[test]
fn two_solutions_of_one_equation_each_have_a_line() {
    let (a, b) = (solution("y' = 1", "(0, 0)"), solution("y' = 1", "(0, 2)"));
    assert_eq!(at(&[&a, &b], Plane::Xy, 1.0, 0.0), ["y' = 1:  y = 1", "y' = 1:  y = 3"]);
    assert_eq!(at(&[&a, &a], Plane::Xy, 1.0, 0.0), ["y' = 1:  y = 1"]);
}

#[test]
fn a_solution_that_stops_at_its_start_reads_only_there() {
    // 1/t has no value at the start, so no step is taken either way
    let plot = solution("y' = 1/t", "(0, 1)");
    assert_eq!(at(&[&plot], Plane::Xy, 0.0, 0.0), ["y' = 1/t:  y = 1"]);
    assert!(at(&[&plot], Plane::Xy, 0.5, 0.0).is_empty());
    assert!(at(&[&plot], Plane::Xy, -0.5, 0.0).is_empty());
}
