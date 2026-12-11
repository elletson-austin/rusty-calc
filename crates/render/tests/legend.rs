//! The 2D view's legend: a header at the cursor, one row per plot (docs/design/view-2d.md).

use document::{Color, Plane, Plot, PlotKind};
use mathcore::parse_equation;
use render::{MAX_LEGEND_ROWS, NO_VALUE, legend};

const RED: Color = [1.0, 0.0, 0.0];
const BLUE: Color = [0.0, 0.0, 1.0];

fn graph(text: &str, color: Color) -> Plot {
    Plot::graph(parse_equation(text).unwrap(), color).unwrap()
}

fn contour(text: &str) -> Plot {
    Plot::new(parse_equation(text).unwrap(), BLUE, PlotKind::Contour { interval: None, bold: None }).unwrap()
}

#[test]
fn a_row_per_plot_with_its_value_at_the_cursor() {
    let plots = [graph("y = x^2/4", RED), graph("y = 2x", BLUE)];
    let legend = legend(&plots, Plane::Xy, Some(((1.6, 0.0), 0.01)));
    assert_eq!(legend.header.as_deref(), Some("x = 1.60"));
    assert_eq!(legend.rows.len(), 2);
    assert_eq!((legend.rows[0].color, legend.rows[0].formula.as_str()), (RED, "y = x^2/4"));
    assert_eq!(legend.rows[0].value.as_deref(), Some("0.64"));
    assert!(legend.rows[0].marker.is_some_and(|(h, v)| h == 1.6 && (v - 0.64).abs() < 1e-12));
    assert_eq!((legend.rows[1].color, legend.rows[1].value.as_deref()), (BLUE, Some("3.2")));
}

#[test]
fn undefined_and_valueless_plots_show_a_dash() {
    // 1/x at 0 is undefined; a parametric curve has no one value at the cursor
    let curve = mathcore::parse_parametric_with("(cos(t), sin(t))", &mathcore::Definitions::default());
    let parametric = Plot::parametric(curve.unwrap(), BLUE).unwrap();
    let plots = [graph("y = 1/x", RED), parametric];
    let legend = legend(&plots, Plane::Xy, Some(((0.0, 0.0), 0.01)));
    assert_eq!(legend.rows[0].value.as_deref(), Some(NO_VALUE));
    assert_eq!(legend.rows[1].value.as_deref(), Some(NO_VALUE));
    assert_eq!(legend.rows[0].marker, None);
}

#[test]
fn a_plot_of_two_inputs_puts_y_in_the_header() {
    let plots = [graph("y = x^2", RED), contour("z = x^2 + y^2")];
    let legend = legend(&plots, Plane::Xy, Some(((1.0, 2.0), 0.01)));
    assert_eq!(legend.header.as_deref(), Some("x = 1.00,  y = 2.00"));
    assert_eq!(legend.rows[1].formula, "contour z = x^2 + y^2");
    assert_eq!(legend.rows[1].value.as_deref(), Some("5"));
}

#[test]
fn an_equation_of_a_curve_in_the_other_axis_needs_the_vertical_coordinate() {
    // x = y^2: its value is read at the cursor's y
    let legend = legend(&[graph("x = y^2", RED)], Plane::Xy, Some(((0.0, 3.0), 0.01)));
    assert_eq!(legend.header.as_deref(), Some("x = 0.00,  y = 3.00"));
    assert_eq!(legend.rows[0].value.as_deref(), Some("9"));
}

#[test]
fn off_the_view_the_rows_have_no_values_and_there_is_no_header() {
    let plots = [graph("y = x^2", RED), contour("z = x^2 + y^2")];
    let legend = legend(&plots, Plane::Xy, None);
    assert_eq!(legend.header, None);
    assert_eq!(legend.rows.len(), 2);
    assert!(legend.rows.iter().all(|row| row.value.is_none() && row.marker.is_none()));
    assert_eq!(legend.rows[0].formula, "y = x^2");
}

#[test]
fn no_plots_is_just_the_header() {
    let legend = legend([], Plane::Xz, Some(((1.5, -2.25), 0.01)));
    assert_eq!(legend.header.as_deref(), Some("x = 1.50"));
    assert!(legend.rows.is_empty());
}

#[test]
fn the_cursor_rounds_to_pixel_size_like_the_readout() {
    let legend = legend(&[graph("y = x", RED)], Plane::Xy, Some(((1.23456, 0.0), 0.1)));
    assert_eq!(legend.header.as_deref(), Some("x = 1.2"));
    assert_eq!(legend.rows[0].value.as_deref(), Some("1.2")); // computed at the rounded point
}

#[test]
fn too_many_plots_end_in_a_summary_row() {
    let plots: Vec<Plot> = (0..MAX_LEGEND_ROWS + 3).map(|i| graph(&format!("y = x + {i}"), RED)).collect();
    let legend = legend(&plots, Plane::Xy, Some(((0.0, 0.0), 0.01)));
    assert_eq!(legend.rows.len(), MAX_LEGEND_ROWS + 1);
    assert_eq!(legend.rows.last().unwrap().formula, "… and 3 more");
}
