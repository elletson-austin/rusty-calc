//! The integral note's edges: walls, noise around 0, thin and tiny things (O8j).

use document::{Document, Plot, actions};
use render::{Bounds, DEFAULT_BOUNDS, integral_note};

fn drawn(row: &str, drawing: &str) -> Plot {
    let mut doc = Document::default();
    for (indent, text) in [(0, row), (1, drawing)] {
        doc = actions::insert_line(&doc, usize::MAX, indent, text).doc;
    }
    let id = doc.entries()[1].id;
    doc.plot(id).unwrap_or_else(|| panic!("{:?}", doc.reading_of(id))).clone()
}

fn note_in(bounds: Bounds, row: &str, drawing: &str) -> String {
    integral_note(&drawn(row, drawing), bounds).unwrap_or_else(|| panic!("{drawing}: no note"))
}

fn check(row: &str, drawing: &str, expected: &str) {
    assert_eq!(note_in(DEFAULT_BOUNDS, row, drawing), expected, "{row} {drawing}");
}

/// The box off centre, so its two ends can't be mistaken for each other.
const OFF: Bounds = [(2.0, 10.0), (1.0, 5.0), (-100.0, 100.0)];

#[test]
fn a_curve_is_followed_from_one_end_of_the_box_to_the_other() {
    assert_eq!(note_in(OFF, "y = 1 + 0*x", "plot {x > 3}"), "∫ = 7 (inside the box)");
    assert_eq!(note_in(OFF, "y = 1 + 0*x", "plot {x < 3}"), "∫ = 1 (inside the box)");
    assert_eq!(note_in(OFF, "y = x", "plot {3 <= x <= 4}"), "∫ = 3.5");
    assert_eq!(note_in(OFF, "y = 1 + 0*x", "plot {x > 30}"), "the region isn't inside the box");
}

#[test]
fn a_curve_in_two_runs_is_both() {
    check("y = 1 + 0*x", "plot {4 <= x^2 <= 9}", "∫ = 2");
    check("y = x^2", "plot {4 <= x^2 <= 9}", "∫ = 12.67");
    check("y = 1 + 0*x", "plot {x^2 >= 4}", "∫ = 16 (inside the box)");
}

#[test]
fn noise_around_zero_is_zero_and_a_tiny_value_is_not_noise() {
    check("y = x^3", "plot {-2 <= x <= 2}", "∫ = 0");
    check("y = x^3 - x", "plot {-7 <= x <= 7}", "∫ = 0");
    check("z = x^3*y^2", "plot {x^2 + y^2 <= 4}", "∫∫ = 0");
    // the same function moved aside is not noise
    check("y = 10^-7 + 0*x", "plot {0 <= x <= 2}", "∫ = 2e-07");
    check("z = 10^-7 + 0*x*y", "plot {0 <= x <= 2}{0 <= y <= 1}", "∫∫ = 2e-07");
}

#[test]
fn each_wall_of_the_box_marks_a_surfaces_region() {
    for (region, value) in [
        ("{x > 9}{-1 <= y <= 1}", "2"),
        ("{x < -9}{-1 <= y <= 1}", "2"),
        ("{y > 9}{-1 <= x <= 1}", "2"),
        ("{y < -9}{-1 <= x <= 1}", "2"),
    ] {
        check("z = 1 + 0*x*y", &format!("plot {region}"), &format!("∫∫ = {value} (inside the box)"));
    }
    check("z = 1 + 0*x*y", "plot {-1 <= x <= 1}{-1 <= y <= 1}", "∫∫ = 4");
}

#[test]
fn a_disk_inside_one_cell_is_found() {
    // the box's floor is in cells 1/3 across; this disk is inside one, around its centre
    let centre = -10.0 + 30.5 / 3.0;
    let region = format!("plot {{(x - {centre})^2 + (y - {centre})^2 <= 0.01}}");
    let note = note_in(DEFAULT_BOUNDS, "z = 1 + 0*x*y", &region);
    let value: f64 = note.strip_prefix("∫∫ = ").unwrap_or_else(|| panic!("{note}")).parse().unwrap();
    assert!((value - 0.0314).abs() < 0.001, "{note}");
}

#[test]
fn an_off_centre_disk_has_its_own_first_moment() {
    // the area times the centre's x, or y: 4·9π, -4·9π
    check("z = x + 0*y", "plot {(x - 4)^2 + y^2 <= 9}", "∫∫ = 113.1");
    check("z = y + 0*x", "plot {x^2 + (y + 4)^2 <= 9}", "∫∫ = -113.1");
}

#[test]
fn a_tilted_triangle_is_cut_to_its_corners() {
    // corners (0.05, 0.07), (1.16, 0.07), (0.05, 0.625): area 0.308025, centroid x 0.42
    let region = "plot {x >= 0.05}{y >= 0.07}{x + 2y <= 1.3}";
    check("z = 1 + 0*x*y", region, "∫∫ = 0.308");
    check("z = x + 0*y", region, "∫∫ = 0.1294");
}

#[test]
fn a_function_undefined_far_from_the_region_is_no_matter() {
    // sqrt(x - 5) has no value at the origin; the region is a disk around (7, 0)
    let note = note_in(DEFAULT_BOUNDS, "z = sqrt(x - 5) + 0*y", "plot {(x - 7)^2 + y^2 <= 1}");
    assert!(note.starts_with("∫∫ = 4.4"), "{note}");
}
