//! M6d-4: the integral of a restricted plot over its region (inside the 3D box), shown under
//! its line to 4 significant digits: `∫ = 2.667`, `∫∫ = 0.04167`.

use document::{Document, Plot, actions};
use render::{DEFAULT_BOUNDS, integral_note};

/// The plot line 2 of `[row, drawing]` draws.
fn drawn(row: &str, drawing: &str) -> Plot {
    let mut doc = Document::default();
    for (indent, text) in [(0, row), (1, drawing)] {
        doc = actions::insert_line(&doc, usize::MAX, indent, text).doc;
    }
    let id = doc.entries()[1].id;
    doc.plot(id).unwrap_or_else(|| panic!("{:?}", doc.reading_of(id))).clone()
}

fn note(row: &str, drawing: &str) -> Option<String> {
    integral_note(&drawn(row, drawing), DEFAULT_BOUNDS)
}

/// The number a note gives, checked to be within its display's rounding of `expected`
/// (4 significant digits: within 6 parts in 10 000).
fn close_to(row: &str, drawing: &str, sign: &str, expected: f64) {
    let text = note(row, drawing).unwrap_or_else(|| panic!("{drawing}: no note"));
    let value: f64 = text
        .strip_prefix(&format!("{sign} = "))
        .unwrap_or_else(|| panic!("{drawing}: {text}"))
        .split(' ')
        .next()
        .unwrap()
        .parse()
        .unwrap();
    assert!((value - expected).abs() <= 6e-4 * expected.abs().max(1e-3), "{drawing}: {text}, not {expected}");
}

#[test]
fn under_a_piece_of_a_curve() {
    assert_eq!(note("y = x^2", "plot {0 <= x <= 2}").as_deref(), Some("∫ = 2.667"));
    close_to("y = x^2", "plot {0 <= x <= 2}", "∫", 8.0 / 3.0);
    // a region given by a curve's own value: y <= 1 keeps -1..1 of y = x^2
    close_to("y = x^2", "plot {y <= 1}", "∫", 2.0 / 3.0);
}

#[test]
fn over_textbook_regions() {
    use std::f64::consts::PI;
    close_to("z = 1 + 0*x*y", "plot {x^2 + y^2 <= 1}", "∫∫", PI);
    close_to("z = x^2 + y^2", "plot {x^2 + y^2 <= 1}", "∫∫", PI / 2.0);
    close_to("z = x*y", "plot {0 <= x <= 1}{x^2 <= y <= x}", "∫∫", 1.0 / 24.0);
    close_to("z = 1 + 0*x*y", "plot {0 <= x <= 1}{x^2 <= y <= x}", "∫∫", 1.0 / 6.0);
    close_to("z = x + y", "plot {0 <= x <= 2}{0 <= y <= 3}", "∫∫", 15.0);
    close_to("z = 1 + 0*x*y", "plot {x^2 + y^2 <= 81}", "∫∫", 81.0 * PI);
    // a triangle: two straight sides meeting at corners (exact where comparisons meet)
    close_to("z = 1 + 0*x*y", "plot {x >= 0}{y >= 0}{x + y <= 1}", "∫∫", 0.5);
    assert_eq!(note("z = x*y", "plot {0 <= x <= 1}{x^2 <= y <= x}").as_deref(), Some("∫∫ = 0.04167"));
}

#[test]
fn a_region_reaching_the_boxs_walls_is_marked() {
    assert_eq!(note("y = x", "plot {x >= 0}").as_deref(), Some("∫ = 50 (inside the box)"));
    assert_eq!(
        note("z = x*y", "plot {y >= 0}").as_deref(),
        Some("∫∫ = 0 (inside the box)"),
        "odd in x: exactly 0"
    );
    assert_eq!(note("y = x", "plot {x > 100}").as_deref(), Some("the region isn't inside the box"));
    assert_eq!(note("z = x*y", "plot {x > 100}").as_deref(), Some("the region isn't inside the box"));
}

#[test]
fn undefined_inside_the_region_says_so() {
    assert_eq!(
        note("z = sqrt(x) + 0*y", "plot {-1 <= x <= 1}{0 <= y <= 1}").as_deref(),
        Some("∫∫ isn't defined: the function isn't, somewhere in the region")
    );
}

#[test]
fn only_restricted_graphs_have_one() {
    assert_eq!(note("z = x*y", "plot"), None, "not restricted");
    assert_eq!(note("z = x*y", "contour {x > 0}"), None, "a contour isn't an integral");
    assert_eq!(note("z = x*y", "gradient {x > 0}"), None);
}
