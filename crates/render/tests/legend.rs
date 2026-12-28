//! The 2D view's legend: a header at the cursor, one row per plot (docs/design/view-2d.md).

use document::{Color, Plane, Plot, PlotKind};
use mathcore::parse_equation;
use render::{MAX_LEGEND_ROWS, NO_VALUE, legend, surface_legend};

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

fn solutions(lines: &[&str]) -> document::Document {
    let file = lines.join("\n");
    let doc = document::load_script(&document::Document::default(), &file).doc;
    assert!(doc.plots().count() > 0, "{file}");
    doc
}

#[test]
fn a_solution_has_its_value_at_the_cursor_inside_its_range() {
    // u' = u from (0, 1), forward over its default 10: u = e^x
    let doc = solutions(&["u' = u", "    from (0, 1)"]);
    let plots: Vec<&Plot> =
        doc.visible_plots().map(|(_, p)| p).filter(|p| p.kind() == PlotKind::Solution).collect();
    assert_eq!(plots.len(), 1);
    let at = |h: f64| legend(plots.iter().copied(), Plane::Xy, Some(((h, 0.0), 0.01)));
    let inside = at(1.0);
    assert_eq!(inside.header.as_deref(), Some("x = 1.00"));
    assert_eq!(inside.rows[0].value.as_deref(), Some("2.7183"));
    let (h, v) = inside.rows[0].marker.expect("a dot on the curve");
    assert!(h == 1.0 && (v - 1.0_f64.exp()).abs() < 1e-4, "{v}");
    // before its start, and past its end: nothing is drawn there
    for h in [-1.0, 10.5] {
        assert_eq!(at(h).rows[0].value.as_deref(), Some(NO_VALUE), "{h}");
        assert_eq!(at(h).rows[0].marker, None);
    }
    // not a graph in the other planes
    let other = legend(plots.iter().copied(), Plane::Xz, Some(((1.0, 0.0), 0.01)));
    assert_eq!(other.rows[0].value.as_deref(), Some(NO_VALUE));
}

#[test]
fn a_system_and_a_phase_plane_have_no_one_value() {
    for lines in
        [["x' = -y", "y' = x", "    from (1, 0)"].as_slice(), &["y'' = -y", "    from (0, 1, 0) phase"]]
    {
        let doc = solutions(lines);
        let plots = doc.visible_plots().map(|(_, p)| p).filter(|p| p.kind() == PlotKind::Solution);
        let panel = legend(plots, Plane::Xy, Some(((0.5, 0.0), 0.01)));
        assert_eq!(panel.rows.len(), 1, "{lines:?}");
        assert_eq!(panel.rows[0].value.as_deref(), Some(NO_VALUE), "{lines:?}");
    }
}

#[test]
fn a_modulus_surfaces_key_in_3d_and_its_value_at_the_cursor() {
    let file = "c = grid(-2 - 2i, 2 + 2i, 400)\nw = c^2 + 1\n    plot colormap\ny = x\n";
    let doc = document::load_script(&document::Document::default(), file).doc;
    let (id, _) = doc.visible_plots().next().unwrap();
    let key = surface_legend(doc.visible_plots(), None);
    assert_eq!(key.header, None);
    // only surfaces have rows: y = x is a curve
    assert_eq!(key.rows.len(), 1);
    let picture = key.rows[0].picture.as_ref().unwrap();
    assert_eq!((picture.bar.inside, picture.bar.inside_label.as_str()), (None, "height: |w|"));
    assert_eq!((picture.at.as_deref(), key.rows[0].value.as_deref()), (None, None));
    let at =
        render::picking::SurfacePoint { id, at: [1.0, 1.0], decimals: [2, 2], on: [1.0, 1.0, 5f64.sqrt()] };
    let read = surface_legend(doc.visible_plots(), Some(at));
    assert_eq!(
        read.rows[0].picture.as_ref().unwrap().at.as_deref(),
        Some("c = 1 + 1i: w = 1 + 2i, |w| = 2.23607, arg = 1.10715")
    );
}

#[test]
fn every_surface_has_a_row_in_3d_and_its_z_at_the_cursor() {
    let file = "z = x^2 + y\n    plot\nz = sqrt(x - 5) + 0*y\n    plot\nx = y^2 + z\n    plot\n\
                (u, v, u*v)\n    plot\nz = x*y\n    plot {x >= 2}\ny = x\n    plot\n\
                z = x + y\n    contour\n";
    let doc = document::load_script(&document::Document::default(), file).doc;
    let key = surface_legend(doc.visible_plots(), None);
    assert_eq!(key.header, None);
    // contours and curves have no rows
    assert_eq!(key.rows.len(), 5, "{:?}", key.rows);
    assert!(key.rows.iter().all(|r| r.value.is_none() && r.picture.is_none() && r.marker.is_none()));

    let (id, _) = doc.visible_plots().next().unwrap();
    let at = render::picking::SurfacePoint { id, at: [1.2, 0.5], decimals: [2, 2], on: [1.2, 0.5, 1.94] };
    let read = surface_legend(doc.visible_plots(), Some(at));
    assert_eq!(read.header.as_deref(), Some("x = 1.20,  y = 0.50"));
    let values: Vec<Option<&str>> = read.rows.iter().map(|r| r.value.as_deref()).collect();
    // undefined there, x = f(y, z) and parametric, outside the restriction
    assert_eq!(values, [Some("1.94"), Some(NO_VALUE), None, None, Some(NO_VALUE)]);
}

#[test]
fn a_3d_legend_has_at_most_its_rows() {
    let file: String = (0..MAX_LEGEND_ROWS + 3).map(|i| format!("z = x + y + {i}\n    plot\n")).collect();
    let doc = document::load_script(&document::Document::default(), &file).doc;
    let rows = surface_legend(doc.visible_plots(), None).rows;
    assert_eq!(rows.len(), MAX_LEGEND_ROWS + 1);
    assert_eq!(rows[MAX_LEGEND_ROWS].formula, "… and 3 more");
}
