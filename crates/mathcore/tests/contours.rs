mod common;

use common::assert_close;
use mathcore::{
    ANY_VALUE, Grid, MAX_LEVELS, Segment2, contour_levels, contour_levels_within, including_level, linspace,
    marching_squares, nice_spacing, parse_equation, sample_contours,
};

/// f on an n×n grid over [-3, 3]², with rows following v and columns following u.
fn grid(f: impl Fn(f64, f64) -> f64, n: usize) -> (Grid<f64>, Vec<f64>, Vec<f64>) {
    let (u, v) = (linspace(-3.0, 3.0, n), linspace(-3.0, 3.0, n));
    let values = Grid::from_fn(n, n, |row, col| f(u[col], v[row]));
    (values, u, v)
}

fn endpoints(segments: &[Segment2]) -> impl Iterator<Item = [f64; 2]> + '_ {
    segments.iter().flat_map(|s| s.iter().copied())
}

#[test]
fn circle_level_set() {
    let (values, u, v) = grid(|x, y| x * x + y * y, 61);
    let segments = marching_squares(&values, &u, &v, 4.0); // x² + y² = 4
    assert!(segments.len() > 20);
    for [x, y] in endpoints(&segments) {
        assert_close(x.hypot(y), 2.0, 0.0, 0.02);
    }
}

#[test]
fn straight_line_level_set() {
    let (values, u, v) = grid(|x, y| x + y, 61);
    for [x, y] in endpoints(&marching_squares(&values, &u, &v, 1.0)) {
        assert_close(x + y, 1.0, 0.0, 1e-9); // linear: interpolation is exact
    }
}

#[test]
fn level_outside_range_gives_nothing() {
    let (values, u, v) = grid(|x, y| x * x + y * y, 61);
    assert!(marching_squares(&values, &u, &v, -1.0).is_empty());
}

#[test]
fn undefined_cells_are_skipped() {
    let (values, u, v) = grid(|x, y| x.sqrt() + y, 61); // NaN for x < 0
    let segments = marching_squares(&values, &u, &v, 1.0);
    assert!(!segments.is_empty());
    for [x, y] in endpoints(&segments) {
        assert!(x.is_finite() && y.is_finite());
        assert!(x >= -1e-9);
    }
}

#[test]
fn saddle_is_resolved_by_cell_center() {
    // f = x*y has a saddle at the origin; level 0 is the two axes, which must not be cut
    let (values, u, v) = grid(|x, y| x * y + 0.01, 4);
    let segments = marching_squares(&values, &u, &v, 0.0);
    assert!(!segments.is_empty());
    assert!(endpoints(&segments).all(|[x, y]| x.is_finite() && y.is_finite()));
}

#[test]
fn marching_squares_is_deterministic() {
    let (values, u, v) = grid(|x, y| x.sin() * y.cos(), 61);
    assert_eq!(marching_squares(&values, &u, &v, 0.3), marching_squares(&values, &u, &v, 0.3));
}

#[test]
fn nice_spacing_examples() {
    for (span, expected) in [(20.0, 2.0), (100.0, 10.0), (7.0, 0.5), (0.3, 0.02), (50.0, 5.0)] {
        assert_close(nice_spacing(span, 10), expected, 1e-12, 0.0);
    }
}

#[test]
fn auto_levels_are_round_numbers_inside_the_range() {
    assert_eq!(contour_levels(&[0.0, 37.0], None, MAX_LEVELS), [5.0, 10.0, 15.0, 20.0, 25.0, 30.0, 35.0]);
}

#[test]
fn levels_at_a_set_interval() {
    assert_eq!(contour_levels(&[-2.5, 7.2], Some(2.0), MAX_LEVELS), [-2.0, 0.0, 2.0, 4.0, 6.0]);
    assert_eq!(contour_levels(&[0.1, 0.45], Some(0.1), MAX_LEVELS), [0.2, 0.3, 0.4]);
}

#[test]
fn levels_dont_move_when_the_range_shifts() {
    // the reason levels are multiples of the interval: panning keeps lines in place
    let a = contour_levels(&[0.0, 20.0], Some(5.0), MAX_LEVELS);
    let b = contour_levels(&[3.0, 23.0], Some(5.0), MAX_LEVELS);
    let shared: Vec<f64> = a.into_iter().filter(|c| b.contains(c)).collect();
    assert_eq!(shared, [5.0, 10.0, 15.0]);
}

#[test]
fn too_many_levels_skips_to_multiples_of_the_interval() {
    let levels = contour_levels(&[0.0, 1250.0], Some(1.0), 100);
    assert!(levels.len() <= 100);
    assert!(levels.iter().all(|c| c.fract() == 0.0)); // still multiples of 1
    assert_eq!(levels[1] - levels[0], 13.0); // every 13th: ceil(1250 / 100)
}

#[test]
fn levels_ignore_nan_constants_and_bad_intervals() {
    assert!(contour_levels(&[f64::NAN, 3.0, 3.0], None, MAX_LEVELS).is_empty());
    assert!(contour_levels(&[f64::NAN], None, MAX_LEVELS).is_empty());
    assert!(contour_levels(&[], None, MAX_LEVELS).is_empty());
    assert!(contour_levels(&[0.0, 1.0], Some(0.0), MAX_LEVELS).is_empty());
    assert!(contour_levels(&[0.0, 1.0], Some(-1.0), MAX_LEVELS).is_empty());
}

#[test]
fn sample_contours_lifts_lines_to_their_level() {
    let eq = parse_equation("z = x^2 + y^2").unwrap();
    let lines = sample_contours(&eq, ((-3.0, 3.0), (-3.0, 3.0)), Some(3.0), None, ANY_VALUE, 120).unwrap();
    let levels: Vec<f64> = lines.iter().map(|l| l.level).collect();
    assert_eq!(levels, [3.0, 6.0, 9.0, 12.0, 15.0]); // values 0..18
    for line in &lines {
        for [x, y, z] in line.segments.iter().flatten() {
            assert_eq!(*z, line.level); // z = c
            if x.abs().max(y.abs()) < 2.95 {
                assert_close(x.hypot(*y), line.level.sqrt(), 0.0, 0.05); // full circles only
            }
        }
    }
}

#[test]
fn sample_contours_uses_the_equation_axes() {
    let eq = parse_equation("x = y*z").unwrap(); // inputs (y, z), output x; values −4..4
    let lines = sample_contours(&eq, ((-2.0, 2.0), (-2.0, 2.0)), Some(1.0), None, ANY_VALUE, 120).unwrap();
    let one = lines.iter().find(|l| l.level == 1.0).unwrap();
    for [x, y, z] in one.segments.iter().flatten() {
        assert_eq!(*x, 1.0); // x = c
        assert_close(y * z, 1.0, 0.0, 0.02); // y*z = 1
    }
}

#[test]
fn sample_contours_needs_two_inputs() {
    let eq = parse_equation("y = x^2").unwrap();
    assert!(sample_contours(&eq, ((-1.0, 1.0), (-1.0, 1.0)), None, None, ANY_VALUE, 10).is_err());
}

#[test]
fn levels_can_be_kept_within_a_range() {
    // the 3D box shows z from -10 to 10 of values 0..200: pick ~10 levels from what shows
    let values = [0.0, 200.0];
    assert_eq!(
        contour_levels_within(&values, (-10.0, 10.0), None, MAX_LEVELS),
        [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0]
    );
    // an interval is kept, and only levels inside the range are listed
    assert_eq!(contour_levels_within(&values, (-10.0, 10.0), Some(5.0), MAX_LEVELS), [5.0]);
    // a range outside the values has none
    assert!(contour_levels_within(&values, (300.0, 400.0), None, MAX_LEVELS).is_empty());
    // ANY_VALUE is no limit at all
    assert_eq!(
        contour_levels_within(&values, ANY_VALUE, Some(50.0), MAX_LEVELS),
        contour_levels(&values, Some(50.0), MAX_LEVELS)
    );
}

#[test]
fn sample_contours_within_a_range() {
    let eq = parse_equation("z = x^2 + y^2").unwrap();
    let lines = sample_contours(&eq, ((-10.0, 10.0), (-10.0, 10.0)), None, None, (-10.0, 10.0), 120).unwrap();
    let levels: Vec<f64> = lines.iter().map(|l| l.level).collect();
    assert_eq!(levels, [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0]);
}

#[test]
fn a_bold_level_is_drawn_whether_or_not_its_a_multiple() {
    // R3d, decision 5: `contour every 3 bold 1` draws 1 too, in its place among the others
    let eq = parse_equation("z = x^2 + y^2").unwrap();
    let ranges = ((-3.0, 3.0), (-3.0, 3.0));
    let levels: Vec<f64> = sample_contours(&eq, ranges, Some(3.0), Some(1.0), ANY_VALUE, 120)
        .unwrap()
        .iter()
        .map(|l| l.level)
        .collect();
    assert_eq!(levels, [1.0, 3.0, 6.0, 9.0, 12.0, 15.0]);
    assert!(
        sample_contours(&eq, ranges, Some(3.0), Some(1.0), ANY_VALUE, 120).unwrap()[0].segments.len() > 10
    );
    // one of the levels already, it isn't drawn twice; one the values don't reach isn't drawn
    assert_eq!(including_level(vec![3.0, 6.0], Some(3.0), &[0.0, 7.0], ANY_VALUE), [3.0, 6.0]);
    assert_eq!(including_level(vec![3.0, 6.0], Some(-1.0), &[0.0, 7.0], ANY_VALUE), [3.0, 6.0]);
    // nor one outside the part that shows (the box's height)
    assert_eq!(including_level(vec![3.0], Some(5.0), &[0.0, 7.0], (0.0, 4.0)), [3.0]);
    assert_eq!(including_level(vec![], None, &[0.0, 7.0], ANY_VALUE), Vec::<f64>::new());
}
