//! D5: implicit differentiation, `implicitdiff(F, x, y)` (docs/design/derivatives.md).
//! Where F(x, y) = 0 defines y as a function of x, dy/dx = −F_x/F_y, guarded by F_y ≠ 0.
//! Written out while parsing, like `hessdet` (CLAUDE.md, "Adding things").

use mathcore::{compile, parse, simplify};

fn d(text: &str) -> String {
    simplify(&parse(text).unwrap()).to_string()
}

fn refused(text: &str) -> String {
    parse(text).unwrap_err().message
}

#[test]
fn the_circle_is_the_textbook_case() {
    // x² + y² − 1 = 0: dy/dx = −x/y
    // the guard F_y ≠ 0 is not printed: -x/y has y under the bar already, so it says the
    // same thing, and `simplify` drops a guard the result still implies
    assert_eq!(d("implicitdiff(x^2 + y^2 - 1, x, y)"), "-x/y");
}

#[test]
fn the_folium_is_the_harder_one() {
    // x³ + y³ − 3xy = 0: dy/dx = −(3x² − 3y)/(3y² − 3x) = (y − x²)/(y² − x)
    // -(3x² - 3y)/(3y² - 3x), the 3s cancelled: (x² - y)/(x - y²), the same thing
    assert_eq!(d("implicitdiff(x^3 + y^3 - 3*x*y, x, y)"), "(x^2 - y)/(x - y^2)");
}

#[test]
fn the_slope_matches_the_curve() {
    // on the unit circle at 45°, dy/dx = −1
    let slope = parse("implicitdiff(x^2 + y^2 - 1, x, y)").unwrap();
    let at = compile(&slope, &["x", "y"]).unwrap();
    let r = std::f64::consts::FRAC_1_SQRT_2;
    assert!((at.eval(&[r, r]) + 1.0).abs() < 1e-12, "{}", at.eval(&[r, r]));
    // where F_y = 0 the curve has a vertical tangent: no value
    assert!(at.eval(&[1.0, 0.0]).is_nan());
}

#[test]
fn either_variable_may_be_the_one_solved_for() {
    // dx/dy on the same circle is −y/x
    assert_eq!(d("implicitdiff(x^2 + y^2 - 1, y, x)"), "-y/x");
}

#[test]
fn it_is_written_out_while_parsing() {
    // like hessdet: diff and the compiler never see a call
    assert_eq!(parse("implicitdiff(x + y, x, y)").unwrap().to_string(), "-(1/1) {1 ≠ 0}");
    assert_eq!(d("implicitdiff(x + y, x, y)"), "-1");
}

/// The guard earns its keep where F_x and F_y share a factor: it cancels out of the
/// quotient, and without the guard the answer would claim to hold on the whole curve.
#[test]
fn a_cancelled_factor_leaves_the_guard_behind() {
    // F = (x − y)²: F_x = 2(x − y), F_y = −2(x − y), so dy/dx is 1 — but only where
    // x ≠ y, which is nowhere on the curve F = 0. The guard is what says so.
    let slope = d("implicitdiff((x - y)^2, x, y)");
    assert!(slope.starts_with('1') && slope.contains("≠ 0"), "{slope}");
}

#[test]
fn bad_input_is_a_clear_error() {
    assert!(refused("implicitdiff(x^2 + y^2 - 1, x)").contains("implicitdiff(F, x, y)"));
    assert!(refused("implicitdiff(x^2 + y^2 - 1, x, y, z)").contains("implicitdiff(F, x, y)"));
    assert!(refused("implicitdiff(x^2 + y^2 - 1, 2, y)").contains("implicitdiff(F, x, y)"));
    assert!(refused("implicitdiff(x^2 + y^2 - 1, x, x)").contains("two different variables"));
}
