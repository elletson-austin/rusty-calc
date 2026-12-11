//! Filled contours in 2D: bands cut between the levels, their lines and the colorbar.

use document::{Plane, Plot, PlotKind};
use mathcore::parse_equation;
use render::colormap::colormap;
use render::{DEFAULT_BOUNDS, Mesh, Region, Shape, SurfaceVertex, colorbar, contour_lines_mesh, plot_mesh};

fn contour(text: &str, interval: Option<f64>) -> Plot {
    Plot::new(parse_equation(text).unwrap(), [1.0, 0.0, 0.0], PlotKind::Contour { interval, bold: None })
        .unwrap()
}

const AROUND_ORIGIN: Region = Region::Plane { plane: Plane::Xy, h_range: (-4.0, 4.0), v_range: (-4.0, 4.0) };

fn bands(plot: &Plot, region: Region) -> Vec<SurfaceVertex> {
    match plot_mesh(plot, region) {
        Some(Mesh { shape: Shape::Triangles(vertices), .. }) => vertices,
        other => panic!("expected bands, got {other:?}"),
    }
}

fn area(triangles: &[SurfaceVertex]) -> f64 {
    triangles
        .chunks(3)
        .map(|t| {
            let p = |i: usize| t[i].position.map(f64::from);
            let u: [f64; 3] = std::array::from_fn(|k| p(1)[k] - p(0)[k]);
            let v: [f64; 3] = std::array::from_fn(|k| p(2)[k] - p(0)[k]);
            let cross = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
            cross.iter().map(|c| c * c).sum::<f64>().sqrt() / 2.0
        })
        .sum()
}

#[test]
fn the_bands_tile_the_view_exactly() {
    // z = x^2 + y^2 is defined everywhere: the bands cover the whole 8 x 8 square, once
    let vertices = bands(&contour("z = x^2 + y^2", Some(4.0)), AROUND_ORIGIN);
    assert_eq!(vertices.len() % 3, 0);
    assert!((area(&vertices) - 64.0).abs() < 1e-3, "{}", area(&vertices));
    assert!(vertices.iter().all(|v| v.position[2] == 0.0), "flat in the plane");
    assert!(vertices.iter().all(|v| v.normal == [0.0; 3]), "unlit: a zero normal");
}

#[test]
fn each_band_has_one_colour_rising_with_the_value() {
    let plot = contour("z = x^2 + y^2", Some(4.0));
    let vertices = bands(&plot, AROUND_ORIGIN);
    // a triangle is all one colour
    assert!(vertices.chunks(3).all(|t| t[0].color == t[1].color && t[1].color == t[2].color));
    // levels 4, 8, ..., 28 (32 is the corner's own value): 8 levels, 9 bands, nine colours
    let mut colors: Vec<[f32; 3]> = Vec::new();
    for v in &vertices {
        if !colors.contains(&v.color) {
            colors.push(v.color);
        }
    }
    assert_eq!(colors.len(), 8, "{colors:?}: the 9th band (above 28) is only the corner's tip or absent");
    // the centre is the lowest band, the colour map's start; the corner, a higher one
    let at = |x: f32, y: f32| {
        vertices
            .chunks(3)
            .find(|t| {
                let centre =
                    t.iter().fold((0.0, 0.0), |a, v| (a.0 + v.position[0] / 3.0, a.1 + v.position[1] / 3.0));
                (centre.0 - x).abs() < 0.1 && (centre.1 - y).abs() < 0.1
            })
            .map(|t| t[0].color)
    };
    assert_eq!(at(0.03, 0.03), Some(colormap(0.0)));
    let corner = at(3.9, 3.9).expect("a triangle at the corner");
    assert!(corner[1] > colormap(0.0)[1], "greener (higher) than the centre");
}

#[test]
fn a_constant_or_a_3d_contour_has_no_bands() {
    assert!(plot_mesh(&contour("z = 0*x*y + 3", None), AROUND_ORIGIN).is_none());
    // in 3D a contour is still lines, at its heights
    let Some(Mesh { shape: Shape::Lines(_), .. }) =
        plot_mesh(&contour("z = x^2 + y^2", None), Region::ThreeD(DEFAULT_BOUNDS))
    else {
        panic!("3D contours are lines")
    };
}

#[test]
fn index_lines_are_bright_and_labelled_every_tenth_level() {
    // 63 levels (every 0.5 up to 32): index lines at the multiples of 5
    let mesh = contour_lines_mesh(&contour("z = x^2 + y^2", Some(0.5)), AROUND_ORIGIN).unwrap();
    let Shape::Lines(lines) = &mesh.shape else { panic!("lines") };
    let (bright, thin): (Vec<&render::LineVertex>, Vec<&render::LineVertex>) =
        lines.iter().partition(|v| v.color[0] > 0.5);
    assert!(!bright.is_empty() && !thin.is_empty());
    assert!(bright.iter().all(|v| v.width > thin[0].width), "index lines are wider");
    // a bright vertex is on a circle of radius sqrt(5 k)
    for v in bright {
        let r2 = f64::from(v.position[0]).powi(2) + f64::from(v.position[1]).powi(2);
        let nearest = (r2 / 5.0).round() * 5.0;
        assert!((r2 - nearest).abs() < 0.2, "r^2 = {r2}");
    }
    // few levels (the automatic ten or so): every 2nd or 5th, not none
    let few = contour_lines_mesh(&contour("z = x^2 + y^2", None), AROUND_ORIGIN).unwrap();
    assert!(matches!(&few.shape, Shape::Lines(v) if v.iter().any(|v| v.color[0] > 0.5)));
}

#[test]
fn the_colorbar_runs_from_the_least_value_to_the_greatest() {
    let bar = colorbar(&contour("z = x^2 + y^2", Some(4.0)), AROUND_ORIGIN).unwrap();
    assert!(bar.min >= 0.0 && bar.min < 0.01, "{}", bar.min);
    assert!((bar.max - 32.0).abs() < 1e-9);
    assert_eq!(bar.bands.first().unwrap().1, bar.min);
    assert_eq!(bar.bands.last().unwrap().2, bar.max);
    for pair in bar.bands.windows(2) {
        assert_eq!(pair[0].2, pair[1].1, "the bands meet");
        assert!(pair[1].0[1] > pair[0].0[1], "greener going up");
    }
    assert!(colorbar(&contour("z = 0*x*y + 3", None), AROUND_ORIGIN).is_none());
}

#[test]
fn bands_follow_a_non_x_pair_of_variables() {
    // a surface of y and z in the yz plane: the horizontal axis is z, the vertical y
    let region = Region::Plane { plane: Plane::Yz, h_range: (-3.0, 3.0), v_range: (-3.0, 3.0) };
    let vertices = bands(&contour("x = y*z", Some(1.0)), region);
    assert!((area(&vertices) - 36.0).abs() < 1e-2, "{}", area(&vertices));
    // every vertex lies in the yz plane: x (index 0) is 0
    assert!(vertices.iter().all(|v| v.position[0] == 0.0));
}
