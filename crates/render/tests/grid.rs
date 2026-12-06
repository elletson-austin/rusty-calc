//! The 2D grid: three levels and the axes (docs/design/view-2d.md).

use document::Plane;
use render::{GridLevel, Shape, grid_mesh};

/// The grid's vertices, in drawing order.
fn grid_vertices(h: (f64, f64), v: (f64, f64)) -> Vec<render::GridVertex> {
    let Shape::Grid(vertices) = grid_mesh(Plane::Xy, h, v, (600.0, 600.0)).shape else { panic!("grid") };
    vertices
}

/// The x positions of the vertical lines (their first vertex) at `alpha`.
fn vertical_lines_at(vertices: &[render::GridVertex], alpha: f32) -> Vec<f64> {
    vertices
        .chunks(2)
        .filter(|pair| pair[0].alpha == alpha && pair[0].position[0] == pair[1].position[0])
        .map(|pair| f64::from(pair[0].position[0]))
        .collect()
}

#[test]
fn the_grid_has_three_levels_and_axes_at_the_default_zoom() {
    let vertices = grid_vertices((-10.0, 10.0), (-10.0, 10.0));
    let close =
        |a: &[f64], b: &[f64]| a.len() == b.len() && a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-6);
    // every 5 units: the major lines, without the axis at 0
    let major = vertical_lines_at(&vertices, GridLevel::Major.alpha());
    assert!(close(&major, &[-10.0, -5.0, 5.0, 10.0]), "{major:?}");
    // every 1 unit, but not where a major line is
    let unit = vertical_lines_at(&vertices, GridLevel::Unit.alpha());
    assert_eq!(unit.len(), 21 - 5, "{unit:?}");
    assert!(unit.iter().all(|x| (x - x.round()).abs() < 1e-6 && x.round().rem_euclid(5.0) != 0.0));
    // every 0.2, but not where a unit line is: 4 of every 5
    let fine = vertical_lines_at(&vertices, GridLevel::Fine.alpha());
    assert_eq!(fine.len(), 100 - 20, "{fine:?}");
    // the axis: one vertical line at 0
    assert_eq!(vertical_lines_at(&vertices, GridLevel::Axis.alpha()), [0.0]);
}

#[test]
fn the_levels_keep_their_ratio_when_zooming() {
    // 10 times closer in: steps 0.1 and 0.02, major lines 0.5 apart
    let vertices = grid_vertices((-1.0, 1.0), (-1.0, 1.0));
    let major = vertical_lines_at(&vertices, GridLevel::Major.alpha());
    assert_eq!(major.len(), 4, "{major:?}"); // ±0.5, ±1
    assert!((major[2] - 0.5).abs() < 1e-6);
    let unit = vertical_lines_at(&vertices, GridLevel::Unit.alpha());
    assert_eq!(unit.len(), 21 - 5);
    // and zoomed out, the 1-2-5 step changes but the 5 : 1 ratios stay
    let wide = grid_vertices((-40.0, 40.0), (-40.0, 40.0));
    let major = vertical_lines_at(&wide, GridLevel::Major.alpha());
    let unit = vertical_lines_at(&wide, GridLevel::Unit.alpha());
    // 80 across → unit step 5 (nice_spacing(80, 20) = 5), major every 25
    assert!(major.iter().all(|x| (x / 25.0 - (x / 25.0).round()).abs() < 1e-6), "{major:?}");
    assert!(unit.iter().all(|x| (x / 5.0 - (x / 5.0).round()).abs() < 1e-6), "{unit:?}");
}

#[test]
fn a_line_is_drawn_once_at_its_highest_level() {
    let vertices = grid_vertices((-10.0, 10.0), (-10.0, 10.0));
    let mut seen: Vec<(i64, i64)> = Vec::new(); // (x in milli-units, orientation: 0 vertical, 1 horizontal)
    for pair in vertices.chunks(2) {
        let vertical = pair[0].position[0] == pair[1].position[0];
        let at = if vertical { pair[0].position[0] } else { pair[0].position[1] };
        let key = ((f64::from(at) * 1000.0).round() as i64, i64::from(!vertical));
        assert!(!seen.contains(&key), "a line drawn twice: {key:?}");
        seen.push(key);
    }
}

#[test]
fn the_grid_is_drawn_back_to_front_with_the_axes_widest() {
    let vertices = grid_vertices((-10.0, 10.0), (-10.0, 10.0));
    let alphas: Vec<f32> = vertices.iter().map(|v| v.alpha).collect();
    assert!(alphas.windows(2).all(|w| w[0] <= w[1]), "faint first, axes last");
    assert!(vertices.iter().all(|v| v.color == [1.0; 3]));
    for v in &vertices {
        let level = GridLevel::ALL.into_iter().find(|l| l.alpha() == v.alpha).expect("a level's alpha");
        assert_eq!(v.width, level.width());
    }
    assert_eq!(GridLevel::Axis.alpha(), 0.60);
    assert_eq!(GridLevel::Axis.width(), 1.5);
    assert_eq!(GridLevel::ALL.map(GridLevel::alpha), [0.04, 0.09, 0.19, 0.60]);
}
