//! The real app (through eframe, with the GPU): render it, then check the pixels.
//! Ported from the Python version's test_ui.py, plus orientation checks.
//!
//! Every test runs at 1× and 1.5× display scaling (the two monitors), so pixel counts and
//! positions are scaled, never fixed. Screenshots go to `tests/output/` to look at.
//!
//! These need a GPU, so they only run when asked:
//!     cargo test -p rusty-calc --test screens -- --ignored
//! all at once, on one device shared by every test: the real GPU (`common::shared_gpu`).

mod common;

use common::type_command;
use document::Color;
use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use render::Camera;
use rusty_calc::CalcApp;
use rusty_calc::app::Tab;

const SCALES: [f32; 2] = [1.0, 1.5];

const BLUE: Color = document::actions::PALETTE[0]; // the first two palette colors
const RED: Color = document::actions::PALETTE[1];

fn gpu_harness(scale: f32) -> Harness<'static, CalcApp> {
    let harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .with_pixels_per_point(scale)
        .wgpu_setup(common::shared_gpu())
        .build_eframe(|cc| CalcApp::new(cc));
    assert!(harness.state().viewport.has_gpu(), "the harness should hand the app its GPU");
    harness
}

fn run(harness: &mut Harness<'static, CalcApp>, lines: &[&str]) {
    for line in lines {
        type_command(harness, line);
    }
}

/// The viewport's pixels from one render (physical pixels, RGB).
struct Shot {
    width: usize,
    height: usize,
    pixels: Vec<[u8; 3]>,
    /// Physical pixels per point.
    scale: f32,
}

/// Render the window, save it as `tests/output/<name>_<scale>x.png`, and cut out the viewport.
fn shot(harness: &mut Harness<'static, CalcApp>, name: &str, scale: f32) -> Shot {
    harness.run();
    let image = harness.render().expect("rendering needs a GPU");
    // tests/output/ is gitignored, so a fresh checkout has no such folder: make it.
    let folder = format!("{}/tests/output", env!("CARGO_MANIFEST_DIR"));
    std::fs::create_dir_all(&folder).expect("tests/output can be made");
    image.save(format!("{folder}/{name}_{scale}x.png")).expect("tests/output is writable");

    let (image_width, _) = image.dimensions();
    let raw = image.into_raw(); // RGBA, row by row
    let rect = harness.state().viewport.rect().expect("the viewport was drawn");
    let px = |points: f32| (points * scale).round() as usize;
    let (x0, y0, x1, y1) = (px(rect.left()), px(rect.top()), px(rect.right()), px(rect.bottom()));
    let mut pixels = Vec::with_capacity((x1 - x0) * (y1 - y0));
    for y in y0..y1 {
        for x in x0..x1 {
            let i = (y * image_width as usize + x) * 4;
            pixels.push([raw[i], raw[i + 1], raw[i + 2]]);
        }
    }
    Shot { width: x1 - x0, height: y1 - y0, pixels, scale }
}

impl Shot {
    fn at(&self, x: usize, y: usize) -> [u8; 3] {
        self.pixels[y * self.width + x]
    }

    /// Pixels within `tolerance` of `color`, inside the region given as fractions of the
    /// viewport: (left, top, right, bottom), each 0..1.
    fn count_in(&self, color: Color, region: (f32, f32, f32, f32)) -> usize {
        let target = color.map(|c| (c * 255.0).round() as i32);
        let (l, t, r, b) = region;
        let xs = (l * self.width as f32) as usize..(r * self.width as f32) as usize;
        let ys = (t * self.height as f32) as usize..(b * self.height as f32) as usize;
        let mut count = 0;
        for y in ys {
            for x in xs.clone() {
                let pixel = self.at(x, y);
                if (0..3).all(|k| (i32::from(pixel[k]) - target[k]).abs() <= 25) {
                    count += 1;
                }
            }
        }
        count
    }

    fn count(&self, color: Color) -> usize {
        self.count_in(color, (0.0, 0.0, 1.0, 1.0))
    }

    /// A count that's "clearly visible" at this scale: line pixels grow with the scale.
    fn visible(&self, points: f32) -> usize {
        (points * self.scale * self.scale) as usize
    }

    /// Standard deviation of brightness: 0 for an empty, flat image.
    fn spread(&self) -> f64 {
        let brightness: Vec<f64> =
            self.pixels.iter().map(|p| p.iter().map(|&c| f64::from(c)).sum::<f64>() / 3.0).collect();
        let mean = brightness.iter().sum::<f64>() / brightness.len() as f64;
        (brightness.iter().map(|b| (b - mean).powi(2)).sum::<f64>() / brightness.len() as f64).sqrt()
    }
}

/// Every plot's color shows up on screen.
fn assert_all_plots_visible(harness: &Harness<'static, CalcApp>, shot: &Shot) {
    for (_, plot) in harness.state().session.doc().plots() {
        let count = shot.count(plot.color());
        assert!(
            count > shot.visible(30.0),
            "{} '{}' isn't on screen ({count} pixels)",
            plot.kind().name(),
            plot.text()
        );
    }
}

#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn every_plot_is_drawn_in_2d() {
    // In the Python version the last-drawn plot used to vanish (Qt corrupted its vertex array).
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        run(&mut harness, &["view xy", "y = x", "y = -x/2", "y = 5.5", "y = x^2/4", "contour z = x^2 + y^2"]);
        let shot = shot(&mut harness, "2d_xy", scale);
        assert_all_plots_visible(&harness, &shot);
    }
}

#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn the_xy_view_is_not_mirrored() {
    // y = x runs from bottom-left to top-right; nothing in the other two quadrants
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        run(&mut harness, &["view xy", "y = x"]);
        let shot = shot(&mut harness, "2d_xy_orientation", scale);
        let (top_right, bottom_left) =
            (shot.count_in(BLUE, (0.5, 0.0, 1.0, 0.5)), shot.count_in(BLUE, (0.0, 0.5, 0.5, 1.0)));
        let (top_left, bottom_right) =
            (shot.count_in(BLUE, (0.0, 0.0, 0.45, 0.45)), shot.count_in(BLUE, (0.55, 0.55, 1.0, 1.0)));
        assert!(
            top_right > shot.visible(100.0) && bottom_left > shot.visible(100.0),
            "{top_right}, {bottom_left}"
        );
        assert_eq!((top_left, bottom_right), (0, 0));
    }
}

#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn the_xz_view_has_z_up_and_x_right() {
    // The first Python camera drew xz and yz mirrored relative to their labels.
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        run(&mut harness, &["view xz", "z = 3x^2", "x = z^2/4"]);
        let shot = shot(&mut harness, "2d_xz", scale);
        assert_all_plots_visible(&harness, &shot);
        // z = 3x^2 opens upward; x = z^2/4 opens to the right
        assert!(shot.count_in(BLUE, (0.0, 0.0, 1.0, 0.5)) > 10 * shot.count_in(BLUE, (0.0, 0.52, 1.0, 1.0)));
        assert!(shot.count_in(RED, (0.5, 0.0, 1.0, 1.0)) > 10 * shot.count_in(RED, (0.0, 0.0, 0.48, 1.0)));
    }
}

#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn hover_readout_draws_a_box_and_a_dot_on_the_curve() {
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        run(&mut harness, &["view xy", "y = x^2/4", "contour z = x^2 + y^2"]);
        let rect = harness.state().viewport.rect().expect("drawn");
        let Camera::Flat(camera) = harness.state().viewport.camera() else { panic!("2D") };
        let ((h0, h1), (v0, v1)) = camera.visible_ranges(f64::from(rect.width()), f64::from(rect.height()));

        harness.hover_at(egui::pos2(rect.left() + 10.0, rect.bottom() + 20.0)); // off the view
        let before = shot(&mut harness, "hover_off", scale);
        // at x = 4, where the curve passes through (4, 4)
        let x = rect.left() + ((4.0 - h0) / (h1 - h0)) as f32 * rect.width();
        harness.hover_at(egui::pos2(x, rect.center().y));
        let after = shot(&mut harness, "hover_readout", scale);

        let changed = |(l, t, r, b): (usize, usize, usize, usize)| {
            (t..b)
                .flat_map(|y| (l..r).map(move |x| (x, y)))
                .filter(|&(x, y)| before.at(x, y) != after.at(x, y))
                .count()
        };
        let (w, h) = (after.width, after.height);
        assert!(changed((w / 2, 0, w, h / 8)) > 0, "no readout box at the top right");

        // Nothing else differs between the two shots, so pixels that changed around the
        // dot's spot were changed by the dot.
        let dot_x = ((4.0 - h0) / (h1 - h0) * w as f64).round() as usize;
        let dot_y = ((v1 - 4.0) / (v1 - v0) * h as f64).round() as usize;
        let r = (8.0 * scale).round() as usize;
        let around = changed((dot_x - r, dot_y - r, dot_x + r, dot_y + r));
        assert!(around > after.visible(20.0), "no dot on the curve at the cursor ({around} pixels changed)");
    }
}

#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn contour_in_3d() {
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        run(&mut harness, &["contour z = x^2 + y^2"]);
        let shot = shot(&mut harness, "3d_contour", scale);
        assert_all_plots_visible(&harness, &shot);
    }
}

/// The Python plan's Step 4 check: a helix in 3D, and a circle in xy (where the helix,
/// which isn't flat, doesn't show).
#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn parametric_helix_and_circle() {
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        run(&mut harness, &["(cos(t), sin(t), t/4) for t from 0 to 6*pi"]);
        let shot_3d = shot(&mut harness, "3d_parametric_helix", scale);
        assert_all_plots_visible(&harness, &shot_3d);

        run(&mut harness, &["(3cos(t), 2sin(t))", "view xy", "range x -5 5", "range y -4 4"]);
        let shot_xy = shot(&mut harness, "2d_parametric_ellipse", scale);
        // the helix took the first palette color, the ellipse the second
        assert!(shot_xy.count(RED) > shot_xy.visible(100.0), "the ellipse is drawn in xy");
        assert_eq!(shot_xy.count(BLUE), 0, "the helix isn't flat, so it's 3D only");
    }
}

#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn surface_and_contour_together() {
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        let empty = shot(&mut harness, "3d_empty", scale).spread();
        run(&mut harness, &["z = sin(x)*cos(y)*3", "contour z = sin(x)*cos(y)*3"]);
        let shot = shot(&mut harness, "3d_surface_contour", scale);
        // lit surfaces don't keep their exact color, so check that a lot more was drawn
        assert!(shot.spread() > empty + 10.0, "spread {} vs empty {empty}", shot.spread());
    }
}

#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn a_scaled_box_still_looks_like_a_cube() {
    for scale in SCALES {
        // the same surface stretched twice as tall in y, drawn at half the scale: the same
        // picture as the default box (the PNGs are compared by eye; the corners exactly in
        // render/tests/frame.rs)
        let mut harness = gpu_harness(scale);
        run(&mut harness, &["z = sin(x)*cos(y)*3"]);
        let cube = shot(&mut harness, "3d_cube", scale);
        let mut harness = gpu_harness(scale);
        run(&mut harness, &["z = sin(x)*cos(y/2)*3", "range y -20 20", "scale y 2"]);
        let scaled = shot(&mut harness, "3d_scaled_box", scale);
        assert!(
            (scaled.spread() - cube.spread()).abs() < 2.0,
            "scaled {} vs cube {}",
            scaled.spread(),
            cube.spread()
        );
    }
}

#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn ranges_then_back_to_3d() {
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        run(
            &mut harness,
            &["view xy", "range x 0 10", "range y -2 8", "y = sin(x)", "range auto", "view 3d"],
        );
        let shot = shot(&mut harness, "after_ranges", scale);
        assert!(shot.count([1.0, 0.0, 0.0]) > shot.visible(30.0), "the red x axis is drawn in 3D");
    }
}

/// Not a check: renders a tour of the app to look at (3D, 2D with the readout, each tab).
#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn tour() {
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        run(
            &mut harness,
            &[
                "z = sin(x)*cos(y)",
                "contour z = x^2 + y^2 every 25",
                "y = 2sin(x)",
                "(8cos(t), 8sin(t), t/2) for t from 0 to 6*pi",
                "y = (",
            ],
        );
        shot(&mut harness, "tour_3d", scale);
        run(&mut harness, &["view xy", "range x -6 6", "range y -4 4", "y = x^2/4", "tan(x)"]);
        harness.hover_at(egui::pos2(950.0, 250.0));
        shot(&mut harness, "tour_2d", scale);
        run(&mut harness, &["a = 1.5", "slider a 0 3", "k = 2*pi", "f(x) = a*sin(k*x/4)", "y = f(x)"]);
        harness.state_mut().tab = Tab::View;
        shot(&mut harness, "tour_tab_view", scale);
        harness.state_mut().tab = Tab::Editor;
        // the editor with every kind of mark: a hidden line, a warning, an error, sliders
        let file = "a = 2\nz = x^2 + a*y^2\n    plot color #5c9efa hidden\n    contour 5 color #fa7361\n    \
                    contour z = x*y color #66d980\n# a note\nz = f(x, q)\ntangent z = x*y at (1, 2) color #fac74d\n\
                    lorenz rho 20\n";
        harness.state_mut().session.start_scene(None, |doc| document::load_script(doc, file));
        toggle_particles(&mut harness); // its particles would keep the window repainting in 3D
        shot(&mut harness, "tour_editor", scale);
        // a row's "+" menu: line 2 already has its plot, so the menu offers the rest
        harness.get_by_label(&rusty_calc::editor::line_name(2)).click();
        harness.run();
        harness.get_by_label(&rusty_calc::editor::plus_name(2)).click();
        harness.run();
        shot(&mut harness, "tour_editor_plus", scale);
        harness.key_press(egui::Key::Escape);
        harness.run();
        // the View tab in 3D: the same boxes set the 3D box
        run(&mut harness, &["view 3d", "range z -2 6", "scale z 0.5"]);
        harness.state_mut().tab = Tab::View;
        shot(&mut harness, "tour_tab_view_3d", scale);
        harness.state_mut().tab = Tab::Editor;
        harness.get_by_label("File").click();
        shot(&mut harness, "tour_file_menu", scale);
        harness.key_press(egui::Key::Escape);
        harness.run();
        harness.state_mut().pending = Some(rusty_calc::app::Pending::New);
        shot(&mut harness, "tour_unsaved_prompt", scale);
    }
}

#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn resizing_and_switching_views_with_many_plots() {
    let mut harness = gpu_harness(1.0);
    for i in 0..40 {
        harness.state_mut().session.run_command(&format!("y = sin(x + {i})*{}", 1 + i % 5));
    }
    for line in ["z = sin(x)*cos(y)", "contour z = x^2 - y^2 every 2", "y = 1e37*x", "z = 1e30*x*y"] {
        harness.state_mut().session.run_command(line);
    }
    let sizes = [(1280.0, 800.0), (330.0, 120.0), (100.0, 80.0), (1.0, 1.0), (1600.0, 900.0), (777.7, 333.3)];
    for (i, (width, height)) in sizes.into_iter().enumerate() {
        harness.set_size(egui::vec2(width, height));
        let view = ["view xy", "view 3d", "view xz", "view yz"][i % 4];
        harness.state_mut().session.run_command(view);
        harness.run();
    }
    harness.set_size(egui::vec2(1280.0, 800.0));
    harness.state_mut().session.run_command("view xy");
    let shot = shot(&mut harness, "stress_many_plots", 1.0);
    assert!(shot.spread() > 5.0, "plots were drawn after all that");
}

// ---- the 3D box ----------------------------------------------------------------------

/// The box's 8 corners on screen, in physical pixels from the viewport's top left.
fn box_corners_on_screen(harness: &Harness<'static, CalcApp>, scale: f32) -> Vec<(f64, f64)> {
    let state = harness.state();
    let rect = state.viewport.rect().expect("drawn");
    let doc = state.session.doc();
    let plan = render::frame(doc, state.viewport.camera(), f64::from(rect.width()), f64::from(rect.height()));
    let bounds = doc.view().bounds();
    (0..8usize)
        .map(|corner| {
            let pick = |axis: usize| if corner >> axis & 1 == 0 { bounds[axis].0 } else { bounds[axis].1 };
            let (x, y) = plan.world_to_screen([pick(0), pick(1), pick(2)]).expect("in front of the camera");
            (x * f64::from(scale), y * f64::from(scale))
        })
        .collect()
}

/// The legend panel's own rectangle, in the shot's pixels: (left, top, right, bottom), from
/// the last frame's shapes (the one rectangle filled with the panel's color).
fn legend_panel(harness: &Harness<'static, CalcApp>, scale: f32) -> (usize, usize, usize, usize) {
    let fill = egui::Color32::from_black_alpha(170);
    let panels: Vec<egui::Rect> = harness
        .output()
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(rect) if rect.fill == fill => Some(rect.rect),
            _ => None,
        })
        .collect();
    assert_eq!(panels.len(), 1, "one legend panel: {panels:?}");
    let origin = harness.state().viewport.rect().expect("drawn").min;
    let (min, max) = (panels[0].min - origin, panels[0].max - origin);
    let px = |points: f32| points * scale;
    (
        px(min.x).floor() as usize,
        px(min.y).floor() as usize,
        px(max.x).ceil() as usize,
        px(max.y).ceil() as usize,
    )
}

/// Pixels in rows `0..rows` that aren't the background, leaving out the rectangle `but`.
fn drawn_above(shot: &Shot, rows: usize, but: (usize, usize, usize, usize)) -> usize {
    let background = 22; // #151617
    let (left, top, right, bottom) = but;
    (0..rows.min(shot.height))
        .flat_map(|y| (0..shot.width).map(move |x| (x, y)))
        .filter(|&(x, y)| !((left..right).contains(&x) && (top..bottom).contains(&y)))
        .filter(|&(x, y)| shot.at(x, y).iter().any(|&c| (i32::from(c) - background).abs() > 30))
        .count()
}

#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn the_3d_box_cuts_plots_off_at_its_walls() {
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        // the bowl rises to z = 200, far above the default box's lid at z = 10
        run(&mut harness, &["z = x^2 + y^2"]);
        let shot_cut = shot(&mut harness, "3d_box_cuts_off", scale);
        assert!(shot_cut.spread() > 1.0, "something is drawn");
        let top = box_corners_on_screen(&harness, scale).iter().map(|c| c.1).fold(f64::INFINITY, f64::min);
        let rows = (top - 2.0 * f64::from(scale)).max(0.0) as usize;
        assert!(rows > 20, "the box's top corner is well below the top of the view: {top}");
        // the legend's row for the surface is drawn up there, over the view: only its own
        // rectangle is left out
        let legend = legend_panel(&harness, scale);
        assert_eq!(drawn_above(&shot_cut, rows, legend), 0, "nothing above the box's highest corner");

        // a taller box shows the whole bowl, and the camera frames it
        run(&mut harness, &["range z 0 200"]);
        let _ = shot(&mut harness, "3d_box_tall", scale);
        let size = harness.state().viewport.rect().expect("drawn").size() * scale;
        for (x, y) in box_corners_on_screen(&harness, scale) {
            assert!(
                (0.0..=f64::from(size.x)).contains(&x) && (0.0..=f64::from(size.y)).contains(&y),
                "corner at {x}, {y}"
            );
        }
    }
}

#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn contours_of_a_steep_surface_show_in_3d() {
    // the todo's example: the levels used to float up to z = 180, out of view
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        run(&mut harness, &["contour z = x^2 + y^2"]);
        let shot = shot(&mut harness, "3d_contour_steep", scale);
        assert!(shot.count(BLUE) > shot.visible(300.0), "rings in view: {}", shot.count(BLUE));
    }
}

/// The Python plan's multivariable picture: a surface, its tangent plane at a point, and a
/// dot where they touch.
#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn a_tangent_plane_touches_its_surface() {
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        // at (2, 4) the plane faces the default camera (at (4, -2) it's seen almost edge-on)
        run(&mut harness, &["z = (x^2 + y^2)/8", "tangent z = (x^2 + y^2)/8 at (2, 4)"]);
        let shot = shot(&mut harness, "3d_tangent_plane", scale);
        // the plane is lit, so its shade varies: count reddish pixels, not one exact color
        let reddish = shot
            .pixels
            .iter()
            .filter(|[r, g, b]| *r > g.saturating_add(40) && *r > b.saturating_add(40))
            .count();
        assert!(reddish > shot.visible(1000.0), "the plane: {reddish} reddish pixels");
        // the dot, drawn where the point lands on screen
        let state = harness.state();
        let rect = state.viewport.rect().expect("drawn");
        let plan = render::frame(
            state.session.doc(),
            state.viewport.camera(),
            f64::from(rect.width()),
            f64::from(rect.height()),
        );
        let (x, y) = plan.world_to_screen([2.0, 4.0, 2.5]).expect("in front of the camera");
        let at = |p: f64| (p * f64::from(scale)).round() as usize;
        assert_eq!(shot.at(at(x), at(y)), [0xfa, 0x73, 0x61], "the dot, in the plane's color");
    }
}

/// Points, a tangent line on its curve, and a hidden plot, in the xy view.
#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn points_tangent_lines_and_hidden_plots_in_2d() {
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        run(
            &mut harness,
            &[
                "y = x^2/4",
                "tangent y = x^2/4 at 2",
                "(-3, 2)",
                "y = -x",
                "hide y = -x",
                "view xy",
                "range x -6 6",
                "range y -4 4",
            ],
        );
        let shot = shot(&mut harness, "2d_points_tangent_hidden", scale);
        let state = harness.state();
        let rect = state.viewport.rect().expect("drawn");
        let plan = render::frame(
            state.session.doc(),
            state.viewport.camera(),
            f64::from(rect.width()),
            f64::from(rect.height()),
        );
        let pixel = |p: [f64; 3]| {
            let (x, y) = plan.world_to_screen(p).expect("in view");
            shot.at((x * f64::from(scale)).round() as usize, (y * f64::from(scale)).round() as usize)
        };
        // the tangent's dot on the curve, and the point, in their plots' colors
        let color_of = |i: usize| {
            let c = harness.state().session.doc().plots().nth(i).unwrap().1.color();
            c.map(|v| (v * 255.0).round() as u8)
        };
        assert_eq!(pixel([2.0, 1.0, 0.0]), color_of(1), "the tangent's dot");
        assert_eq!(pixel([-3.0, 2.0, 0.0]), color_of(2), "the point");
        // the hidden line y = -x isn't drawn: no pixel of its color along it
        let hidden_color = harness.state().session.doc().plots().nth(3).unwrap().1.color();
        assert_eq!(shot.count(hidden_color), 0, "the hidden plot");
    }
}

/// Step 9c: a point is a labelled dot and a vector an arrow, in their plots' colors.
#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn points_and_vectors_are_dots_and_arrows() {
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        for (indent, text) in
            [(0, "P = (2, 1)"), (1, "dot"), (0, "v = vector(3, -2)"), (1, "arrow from P"), (1, "dot")]
        {
            harness
                .state_mut()
                .session
                .apply(|doc| document::actions::insert_line(doc, usize::MAX, indent, text));
        }
        run(&mut harness, &["view xy", "range x -6 6", "range y -4 4"]);
        let shot = shot(&mut harness, "2d_point_and_vector", scale);
        let state = harness.state();
        let rect = state.viewport.rect().expect("drawn");
        let plan = render::frame(
            state.session.doc(),
            state.viewport.camera(),
            f64::from(rect.width()),
            f64::from(rect.height()),
        );
        let pixel = |p: [f64; 3]| {
            let (x, y) = plan.world_to_screen(p).expect("in view");
            shot.at((x * f64::from(scale)).round() as usize, (y * f64::from(scale)).round() as usize)
        };
        let color_of = |i: usize| {
            let c = state.session.doc().plots().nth(i).unwrap().1.color();
            c.map(|v| (v * 255.0).round() as u8)
        };
        assert_eq!(pixel([2.0, 1.0, 0.0]), color_of(0), "P's dot");
        // the arrow from P to P + v = (5, -1): its middle is on its shaft
        // (a thin line is antialiased: close to its color, not exact)
        let on_shaft = pixel([3.5, 0.0, 0.0]);
        let want = color_of(1);
        assert!(
            on_shaft.iter().zip(want).all(|(a, b)| a.abs_diff(b) < 16),
            "v's arrow: {on_shaft:?} vs {want:?}"
        );
    }
}

/// Contour levels labelled on their curves in 2D, and a too-fine interval noted in the
/// editor under its line.
#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn contour_levels_are_labelled() {
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        run(&mut harness, &["contour z = x^2 + y^2 every 2", "view xy", "range x -4 4", "range y -3 3"]);
        shot(&mut harness, "2d_contour_labels", scale);
        // a second contour every 0.01 over 0..25: widened, and the editor says so
        run(&mut harness, &["contour z = x*y every 0.01"]);
        harness.run();
        harness.get_by_label_contains("every 0.01 is too fine here: drawn every "); // the note under line 2 …
        harness.get_by_label_contains(" (at most 50 levels)"); // … all of it
        assert!(harness.query_by_label_contains("every 2 is too fine").is_none(), "line 1 isn't widened");
        shot(&mut harness, "2d_contour_labels_capped", scale);
    }
}

/// Numbers at every whole number along the axes, with a halo, and 2.5-point curves (view-2d.md).
/// The PNGs are the check: `2d_ticks_*.png` (xy), `2d_ticks_xz_*.png` (z as the vertical axis).
#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn the_axes_are_numbered_at_every_whole_number() {
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        run(&mut harness, &["view xy", "range x -8 8", "range y -6 6", "y = 3sin(x)", "y = x^2/4 - 5"]);
        let xy = shot(&mut harness, "2d_ticks", scale);
        // light text below the x axis (the middle row of the view): the numbers
        let light = |region| {
            let (l, t, r, b): (f32, f32, f32, f32) = region;
            let (xs, ys) = (
                (l * xy.width as f32) as usize..(r * xy.width as f32) as usize,
                (t * xy.height as f32) as usize..(b * xy.height as f32) as usize,
            );
            ys.flat_map(|y| xs.clone().map(move |x| (x, y)))
                .filter(|&(x, y)| xy.at(x, y).iter().all(|c| *c > 170))
                .count()
        };
        let below_axis = light((0.05, 0.5, 0.95, 0.5 + 24.0 * scale / xy.height as f32));
        assert!(below_axis > xy.visible(60.0), "the x numbers are drawn ({below_axis} light pixels)");
        // the 2.5-point curve: the first curve's colour is thicker than a 2-point line
        assert!(xy.count(BLUE) > xy.visible(300.0), "the curves are drawn");

        run(&mut harness, &["view xz", "z = x^2/4"]);
        shot(&mut harness, "2d_ticks_xz", scale);
    }
}

/// Contours in a 2D view are level lines in the plot's colour, labelled with their values: no
/// filled bands, no colorbar (the user, 2026-12-11). The PNGs are the check: `contour_2d_*.png`
/// (z of x and y), `contour_2d_curve_*.png` (with a curve), `contour_2d_yz_*.png` (x of y and
/// z, in the yz view).
#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn a_contour_is_level_lines_in_2d() {
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        run(&mut harness, &["view xy", "range x -8 8", "range y -8 8", "contour z = x^2 + y^2 every 8"]);
        let lines = shot(&mut harness, "contour_2d", scale);
        assert_all_plots_visible(&harness, &lines);
        // the background shows between the lines: the middle of the view (inside the first
        // circle, radius sqrt(8)) is the background's colour, not a fill
        let (cx, cy) = (lines.width / 2 + 3, lines.height / 2 + 3);
        let centre = lines.at(cx, cy).map(i32::from);
        assert!(centre.iter().all(|c| *c < 60), "the background at the centre: {centre:?}");

        run(&mut harness, &["y = x/2"]);
        let with_curve = shot(&mut harness, "contour_2d_curve", scale);
        assert_all_plots_visible(&harness, &with_curve);
        run(&mut harness, &["view yz", "contour x = y*z every 4"]);
        shot(&mut harness, "contour_2d_yz", scale);
    }
}

/// Hovering a curve draws it brighter and wider and marks its zeros, extrema and crossings
/// with the other curves. The PNGs are the check: `focus_*.png`.
#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn the_hovered_curve_is_focused_and_marked() {
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        run(&mut harness, &["view xy", "range x -8 8", "range y -6 6", "y = 3sin(x)", "y = x^2/4 - 5"]);
        let rect = harness.state().viewport.rect().expect("drawn");
        let plan = render::frame(
            harness.state().session.doc(),
            harness.state().viewport.camera(),
            f64::from(rect.width()),
            f64::from(rect.height()),
        );
        let at = |p: [f64; 3]| {
            let (x, y) = plan.world_to_screen(p).expect("in view");
            egui::pos2(rect.left() + x as f32, rect.top() + y as f32)
        };
        harness.hover_at(egui::pos2(rect.left() + 5.0, rect.bottom() + 20.0)); // off the view
        let before = shot(&mut harness, "focus_off", scale);
        // on the blue curve, at x = 1 (y = 3 sin 1)
        harness.hover_at(at([1.0, 3.0 * 1.0_f64.sin(), 0.0]));
        let after = shot(&mut harness, "focus_on", scale);
        // the hovered curve is drawn lighter than its own color, and its marks add white dots
        let blue = BLUE;
        let (plain, lit) = (before.count(blue), after.count(blue));
        assert!(lit < plain, "the focused blue curve is no longer its plain color ({plain} -> {lit})");
        let bright = |s: &Shot| s.count_in(BLUE.map(|c| c + (1.0 - c) * 0.45), (0.0, 0.0, 1.0, 1.0));
        assert!(bright(&after) > bright(&before) + after.visible(100.0), "a brighter, wider curve");
        // hovering the other curve focuses that one instead
        harness.hover_at(at([0.0, -5.0, 0.0]));
        shot(&mut harness, "focus_other", scale);
        // a sideways curve (the input is y) in a second scene
        run(&mut harness, &["x = y^2/2 - 3"]);
        harness.hover_at(at([-1.0, 2.0, 0.0]));
        shot(&mut harness, "focus_sideways", scale);
    }
}

/// A parametric curve is focused like a graph: drawn brighter and wider, marked where it turns
/// along each axis and where it crosses them (`focus_parametric_*.png`).
#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn a_hovered_parametric_curve_is_focused_and_marked() {
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        run(&mut harness, &["view xy", "range x -4 4", "range y -4 4", "(3cos(t), 2sin(t))"]);
        let rect = harness.state().viewport.rect().expect("drawn");
        let plan = render::frame(
            harness.state().session.doc(),
            harness.state().viewport.camera(),
            f64::from(rect.width()),
            f64::from(rect.height()),
        );
        let at = |p: [f64; 3]| {
            let (x, y) = plan.world_to_screen(p).expect("in view");
            egui::pos2(rect.left() + x as f32, rect.top() + y as f32)
        };
        harness.hover_at(egui::pos2(rect.left() + 5.0, rect.bottom() + 20.0)); // off the view
        let before = shot(&mut harness, "focus_parametric_off", scale);
        // on the ellipse, at t = 1
        harness.hover_at(at([3.0 * 1.0_f64.cos(), 2.0 * 1.0_f64.sin(), 0.0]));
        let after = shot(&mut harness, "focus_parametric_on", scale);
        let lit = |s: &Shot| s.count_in(BLUE.map(|c| c + (1.0 - c) * 0.45), (0.0, 0.0, 1.0, 1.0));
        assert!(lit(&after) > lit(&before) + after.visible(100.0), "a brighter, wider curve");
        // the four extremes carry marks (a white outline around a dot) in the curve's colour
        for p in [[3.0, 0.0, 0.0], [-3.0, 0.0, 0.0], [0.0, 2.0, 0.0], [0.0, -2.0, 0.0]] {
            assert!(drawn_at(&after, &plan, p, [1.0, 1.0, 1.0], 8), "a mark at {p:?}");
            assert!(!drawn_at(&before, &plan, p, [1.0, 1.0, 1.0], 8), "no mark before at {p:?}");
        }
    }
}

/// An ODE solution is focused like a graph (brighter, wider), and so is a contour's one level
/// line under the cursor (`focus_solution_*.png`, `focus_contour_*.png`). The legend's
/// solution entry has its space before "from" (`focus_solution_on`, top right).
#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn a_hovered_solution_and_contour_are_focused() {
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        let file = "y' = x - y\n    from (0, 3)\n";
        harness.state_mut().session.start_scene(None, |doc| document::load_script(doc, file));
        run(&mut harness, &["view xy", "range x -5 5", "range y -4 4"]);
        let rect = harness.state().viewport.rect().expect("drawn");
        let plan = render::frame(
            harness.state().session.doc(),
            harness.state().viewport.camera(),
            f64::from(rect.width()),
            f64::from(rect.height()),
        );
        let at = |p: [f64; 3]| {
            let (x, y) = plan.world_to_screen(p).expect("in view");
            egui::pos2(rect.left() + x as f32, rect.top() + y as f32)
        };
        harness.hover_at(egui::pos2(rect.left() + 5.0, rect.bottom() + 20.0));
        let before = shot(&mut harness, "focus_solution_off", scale);
        // y' = x - y from (0, 3): y = x - 1 + 4e^-x; at x = 1, y = 4/e
        harness.hover_at(at([1.0, 4.0 / std::f64::consts::E, 0.0]));
        let after = shot(&mut harness, "focus_solution_on", scale);
        let (_, solution) = harness.state().session.doc().plots().next().expect("the solution");
        let lit = solution.color().map(|c| c + (1.0 - c) * 0.45);
        assert!(after.count_in(lit, (0.0, 0.0, 1.0, 1.0)) > before.count_in(lit, (0.0, 0.0, 1.0, 1.0)));

        let mut harness = gpu_harness(scale);
        run(&mut harness, &["view xy", "range x -4 4", "range y -4 4", "contour z = x^2 + y^2 every 4"]);
        let rect = harness.state().viewport.rect().expect("drawn");
        let plan = render::frame(
            harness.state().session.doc(),
            harness.state().viewport.camera(),
            f64::from(rect.width()),
            f64::from(rect.height()),
        );
        let at = |p: [f64; 3]| {
            let (x, y) = plan.world_to_screen(p).expect("in view");
            egui::pos2(rect.left() + x as f32, rect.top() + y as f32)
        };
        harness.hover_at(egui::pos2(rect.left() + 5.0, rect.bottom() + 20.0));
        let before = shot(&mut harness, "focus_contour_off", scale);
        // on a level line: z = 4 is the circle of radius 2; only that one lights up (the user,
        // 2026-12-11), not z = 8 (radius sqrt(8)) or z = 12 (radius sqrt(12))
        harness.hover_at(at([2.0, 0.0, 0.0]));
        let after = shot(&mut harness, "focus_contour_on", scale);
        let (_, bowl) = harness.state().session.doc().plots().next().expect("the contour");
        let lit = bowl.color().map(|c| c + (1.0 - c) * 0.45);
        // lit pixels within 6 points of `p` (a shot is the viewport alone: from its corner)
        let near = |s: &Shot, p: egui::Pos2| {
            let (w, h, r) = (s.width as f32, s.height as f32, 6.0 * scale);
            let (x, y) = ((p.x - rect.left()) * scale, (p.y - rect.top()) * scale);
            s.count_in(lit, ((x - r) / w, (y - r) / h, (x + r) / w, (y + r) / h))
        };
        // at 45° below the x axis, clear of the axes and the labels: the same circle away from
        // the cursor, and the next two circles
        let diagonal = |r: f64| at([r / 2.0_f64.sqrt(), -r / 2.0_f64.sqrt(), 0.0]);
        let hovered = diagonal(2.0);
        let others = [diagonal(8.0_f64.sqrt()), diagonal(12.0_f64.sqrt())];
        assert!(near(&after, hovered) > near(&before, hovered) + 3, "the hovered level line is lit");
        for p in others {
            assert_eq!(near(&after, p), near(&before, p), "another level line stays as it was");
        }
    }
}

/// Equal scales (view-2d.md, "Equal scales"): with ranges that don't fit the window's shape the
/// view widens one of them, so a circle is round; `range stretch` stretches them to fit
/// (`equal_scales_*.png`, `stretched_*.png`).
#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn a_circle_is_round_unless_the_view_stretches() {
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        run(&mut harness, &["view xy", "range x -4 4", "range y -4 4", "(3cos(t), 3sin(t))"]);
        let sizes = |harness: &Harness<'static, CalcApp>| {
            let rect = harness.state().viewport.rect().expect("drawn");
            let plan = render::frame(
                harness.state().session.doc(),
                harness.state().viewport.camera(),
                f64::from(rect.width()),
                f64::from(rect.height()),
            );
            let (cx, cy) = plan.world_to_screen([0.0, 0.0, 0.0]).expect("in view");
            let (rx, _) = plan.world_to_screen([3.0, 0.0, 0.0]).expect("in view");
            let (_, ry) = plan.world_to_screen([0.0, 3.0, 0.0]).expect("in view");
            (plan, (rx - cx).abs(), (ry - cy).abs())
        };
        let equal = shot(&mut harness, "equal_scales", scale);
        let (plan, across, up) = sizes(&harness);
        assert!((across - up).abs() < 0.01, "a round circle: {across} wide, {up} tall (points)");
        for p in [[3.0, 0.0, 0.0], [0.0, 3.0, 0.0], [-3.0, 0.0, 0.0], [0.0, -3.0, 0.0]] {
            assert!(drawn_at(&equal, &plan, p, BLUE, 3), "the circle passes {p:?}");
        }
        run(&mut harness, &["range stretch"]);
        let stretched = shot(&mut harness, "stretched", scale);
        let (plan, across, up) = sizes(&harness);
        // the window is taller than wide here, so the stretched circle is taller than wide
        assert!((across - up).abs() > 20.0, "an ellipse: {across} wide by {up} tall (points)");
        assert!(drawn_at(&stretched, &plan, [3.0, 0.0, 0.0], BLUE, 3));
    }
}

/// The background is #151617 in 2D and 3D, and the grid, numbers and curves still read on it.
#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn the_background_is_151617() {
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        run(&mut harness, &["view xy", "y = sin(x)"]);
        let flat = shot(&mut harness, "background_2d", scale);
        let near = |a: [u8; 3]| (0..3).all(|k| (i32::from(a[k]) - [21, 22, 23][k]).abs() <= 2);
        // a third of the view is the plain background (the rest is the grid, dense at this zoom)
        let plain = flat.pixels.iter().filter(|p| near(**p)).count();
        assert!(plain * 4 > flat.pixels.len(), "{plain} of {} pixels are #151617", flat.pixels.len());
        assert!(flat.count(render::GRID_TEXT) > flat.visible(20.0), "the axis numbers read on it");
        run(&mut harness, &["view 3d"]);
        let solid = shot(&mut harness, "background_3d", scale);
        assert!(near(solid.at(3, 3)), "3D corner {:?}", solid.at(3, 3));
    }
}

/// The 3D box's axis names and tick numbers, from the front and from behind: the numbers
/// follow the walls facing the camera.
#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn the_3d_box_has_ticks_on_the_walls_facing_the_camera() {
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        run(&mut harness, &["z = x*y/10", "range z -5 5"]);
        let front = shot(&mut harness, "3d_ticks_front", scale);
        assert!(
            front.count(render::GRID_TEXT) > front.visible(20.0),
            "tick numbers: {}",
            front.count(render::GRID_TEXT)
        );
        // orbit half way round: drag across the view, 180° worth of points
        let points = (180.0 / render::camera::ORBIT_DEGREES_PER_PIXEL) as f32;
        let start = egui::pos2(830.0, 650.0);
        harness.drag_at(start);
        harness.run();
        for step in 1..=10 {
            harness.hover_at(start + egui::vec2(-points * step as f32 / 10.0, 0.0));
            harness.run();
        }
        harness.drop_at(start + egui::vec2(-points, 0.0));
        harness.run();
        let behind = shot(&mut harness, "3d_ticks_behind", scale);
        assert!(behind.count(render::GRID_TEXT) > behind.visible(20.0));
    }
}

/// Plots restricted to regions (Desmos-style `{…}`): a surface over a half disk with the
/// region's outline on the floor (back since 2026-12-12, the user), and in 2D a piece of a
/// curve and contours over y >= 0.
#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn plots_restricted_to_regions() {
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        run(&mut harness, &["plot z = (x^2 - y^2)/5 {x^2 + y^2 <= 36}{y >= 0}"]);
        let solid = shot(&mut harness, "3d_region", scale);
        // the floor below the surface: the region's outline (the user, 2026-12-12)
        let floor = solid.count_in(BLUE, (0.43, 0.69, 0.6, 0.74));
        assert!(floor > solid.visible(20.0), "the outline on the floor: {floor}");
        run(
            &mut harness,
            &[
                "remove z = (x^2 - y^2)/5",
                "y = x^2/4 {0 <= x <= 4}",
                "contour z = x^2 + y^2 every 4 {y >= 0}",
                "view xy",
            ],
        );
        let flat = shot(&mut harness, "2d_region", scale);
        assert!(flat.count(BLUE) > flat.visible(100.0));
    }
}

/// A surface coloured by height: blue low, yellow high, beside a one-colour one.
#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn a_surface_coloured_by_height() {
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        run(&mut harness, &["plot z = (x^2 - y^2)/10 colormap"]);
        let shot = shot(&mut harness, "3d_colormap", scale);
        // lighting shades the colours, so count hues: yellowish (high) and bluish (low)
        let hue = |test: fn([u8; 3]) -> bool| shot.pixels.iter().filter(|p| test(**p)).count();
        let yellowish = hue(|[r, g, b]| r > 140 && g > 120 && i32::from(b) < i32::from(g) - 60);
        let bluish =
            hue(|[r, g, b]| b > 70 && i32::from(b) > i32::from(r) + 30 && i32::from(b) > i32::from(g));
        assert!(yellowish > shot.visible(400.0), "the high corners: {yellowish}");
        assert!(bluish > shot.visible(400.0), "the low corners: {bluish}");
    }
}

/// Parametric surfaces (R3f, decision 6): a sphere in u and v, shaded like any surface,
/// inside a torus coloured by height.
#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn parametric_surfaces() {
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        run(
            &mut harness,
            &[
                "(4*cos(u)*sin(v), 4*sin(u)*sin(v), 4*cos(v)) for v from 0 to pi",
                "plot ((7 + 2*cos(v))*cos(u), (7 + 2*cos(v))*sin(u), 2*sin(v)) colormap",
            ],
        );
        let shot = shot(&mut harness, "3d_parametric_surfaces", scale);
        // the sphere in the middle, shaded blue (the first palette colour, lit)
        let bluish = shot
            .pixels
            .iter()
            .filter(|[r, g, b]| *b > 120 && i32::from(*b) > i32::from(*r) + 40 && *g > *r)
            .count();
        assert!(bluish > shot.visible(2000.0), "the sphere: {bluish}");
        assert!(shot.spread() > 10.0);
    }
}

/// Shaped inputs (R3g): a rotation R(θ) : ℝ → ℝ^(2×2) draws nothing (its caption, and its
/// value used in `R(pi/4)*v`), a function of a matrix takes its size from the call
/// (`f : ℝ^(n×n) → ℝ`), and a named surface S(a, b) draws as its list in u and v. The PNG
/// is the check for the captions (open it).
#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn shaped_inputs() {
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        let file = "R(theta) = [[cos(theta), -sin(theta)], [sin(theta), cos(theta)]]\nv = vector(4, 0)\n\
                    w = R(pi/4)*v\nf(A) = det(A)\nf([[1, 2], [3, 4]])\n\
                    S(a, b) = (4*cos(a)*sin(b), 4*sin(a)*sin(b), 4*cos(b))\n    plot\n";
        harness.state_mut().session.start_scene(None, |doc| document::load_script(doc, file));
        harness.run();
        let doc = harness.state().session.doc();
        let captions: Vec<Option<String>> =
            doc.entries().iter().map(|e| document::display::type_caption(doc, e.id)).collect();
        assert_eq!(captions[0].as_deref(), Some("R : ℝ → ℝ^(2×2)"));
        assert_eq!(captions[3].as_deref(), Some("f : ℝ^(n×n) → ℝ"));
        assert_eq!(captions[5].as_deref(), Some("S : ℝ² → ℝ³"));
        assert_eq!(doc.plots().count(), 1, "only the surface draws");
        let shot = shot(&mut harness, "3d_shaped_inputs", scale);
        let bluish = shot
            .pixels
            .iter()
            .filter(|[r, g, b]| *b > 120 && i32::from(*b) > i32::from(*r) + 40 && *g > *r)
            .count();
        assert!(bluish > shot.visible(2000.0), "the sphere: {bluish}");
    }
}

/// The second derivative test's picture, drawn as any function's contours are (R3d,
/// decision 5): the monkey saddle's D = -36x² - 36y² as level lines, then a D whose zero
/// is a line (D = 12x), with `bold 0` written on its line: x = 0 bold.
#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn hessdet_as_contours() {
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        run(&mut harness, &["hessdet z = x^3 - 3x*y^2 every 40", "view xy", "range x -3 3", "range y -2 2"]);
        let flat = shot(&mut harness, "2d_hessdet", scale);
        assert_all_plots_visible(&harness, &flat);
        run(&mut harness, &["remove hessdet z = x^3 - 3x*y^2", "hessdet z = x^3 - 3x + y^2 every 6 bold 0"]);
        let zero = shot(&mut harness, "2d_hessdet_zero_line", scale);
        // the bold line x = 0 runs down the view's middle, wider than the other levels
        let (_, d) = harness.state().session.doc().plots().next().expect("the hessdet");
        let middle = zero.count_in(d.color(), (0.48, 0.2, 0.52, 0.9));
        let beside = zero.count_in(d.color(), (0.38, 0.2, 0.42, 0.9));
        assert!(middle > beside + zero.visible(40.0), "x = 0 bold: {middle} against {beside}");
        run(&mut harness, &["view 3d"]);
        let shot3 = shot(&mut harness, "3d_hessdet", scale);
        let (_, plot) = harness.state().session.doc().plots().next().expect("the hessdet");
        assert!(
            shot3.count(plot.color()) > shot3.visible(100.0),
            "at their heights in 3D: {}",
            shot3.count(plot.color())
        );
    }
}

/// Front S: `critical points` under a surface: dots labelled max, min or saddle, on the
/// contours in 2D and on the surface in 3D.
#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn critical_points_on_the_surface_and_the_contours() {
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        let file = "z = x^3 - 3x + y^2\n    contour\n    critical points\n";
        harness.state_mut().session.start_scene(None, |doc| document::load_script(doc, file));
        run(&mut harness, &["view xy", "range x -3 3", "range y -2 2"]);
        let flat = shot(&mut harness, "2d_critical_points", scale);
        assert_all_plots_visible(&harness, &flat);
        run(&mut harness, &["view 3d", "range x -3 3", "range y -2 2", "range z -4 4"]);
        let shot3 = shot(&mut harness, "3d_critical_points", scale);
        assert_all_plots_visible(&harness, &shot3);
    }
}

/// Front S: `extrema on x^2 + y^2 = 1` under z = x + y: the circle on the plane z = x + y
/// in 3D and flat in 2D, a dot and max or min at the two points.
#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn extrema_on_a_constraint_curve() {
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        let file = "z = x + y\n    extrema on x^2 + y^2 = 1\n";
        harness.state_mut().session.start_scene(None, |doc| document::load_script(doc, file));
        run(&mut harness, &["view xy", "range x -2 2", "range y -2 2"]);
        let flat = shot(&mut harness, "2d_extrema", scale);
        assert_all_plots_visible(&harness, &flat);
        run(&mut harness, &["view 3d", "range x -2 2", "range y -2 2", "range z -3 3"]);
        let shot3 = shot(&mut harness, "3d_extrema", scale);
        assert_all_plots_visible(&harness, &shot3);
    }
}

/// Front S, exact points: the families of `sin(x)·sin(y)`'s critical points and of the
/// extrema of y on y + sin x = 0 are enumerated over the view (maxima and minima alternate).
#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn exact_families_are_drawn_over_the_view() {
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        let file = "z = sin(x)*sin(y)\n    contour\n    critical points\n";
        harness.state_mut().session.start_scene(None, |doc| document::load_script(doc, file));
        run(&mut harness, &["view xy", "range x -5 5", "range y -5 5"]);
        let flat = shot(&mut harness, "2d_critical_families", scale);
        assert_all_plots_visible(&harness, &flat);
        let file = "z = y + 0*x\n    extrema on y + sin(x) = 0\n";
        harness.state_mut().session.start_scene(None, |doc| document::load_script(doc, file));
        run(&mut harness, &["view xy", "range x -5 5", "range y -2 2"]);
        let flat = shot(&mut harness, "2d_extrema_family", scale);
        assert_all_plots_visible(&harness, &flat);
        run(&mut harness, &["view 3d", "range x -5 5", "range y -2 2", "range z -2 2"]);
        let shot3 = shot(&mut harness, "3d_extrema_family", scale);
        assert_all_plots_visible(&harness, &shot3);
    }
}

/// The textbook picture: level curves, and the gradient crossing them.
#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn gradient_arrows_cross_the_contours() {
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        run(
            &mut harness,
            &[
                "contour z = x^2 + y^2 every 2",
                "gradient z = x^2 + y^2",
                "view xy",
                "range x -4 4",
                "range y -3 3",
            ],
        );
        let flat = shot(&mut harness, "2d_gradient_field", scale);
        assert!(flat.count(RED) > flat.visible(400.0), "the arrows: {}", flat.count(RED));
        // and the 3D picture: on the plane z = 0 (R3d5), normed
        run(&mut harness, &["gradient z = x^2 + y^2 normed", "view 3d"]);
        let shot3 = shot(&mut harness, "3d_gradient_field_normed", scale);
        assert!(shot3.count(RED) > shot3.visible(400.0), "the arrows in 3D: {}", shot3.count(RED));
    }
}

/// Step 5b: ODE solutions from their `from` lines. Systems go in the editor, so the scene
/// is loaded as a file. In xy: the oscillator's circles (RK4 and Euler's outward spiral)
/// and one equation's solution across the view; then a 3-variable system in 3D.
#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn ode_solutions_from_their_points() {
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        let file = "x' = y, y' = -x\n    from (1, 0)\n    from (0, 2) for t from 0 to 20 method euler step 0.1\n\
                    y' = x - y\n    from (0, 3)\n";
        harness.state_mut().session.start_scene(None, |doc| document::load_script(doc, file));
        run(&mut harness, &["view xy", "range x -5 5", "range y -4 4"]);
        let flat = shot(&mut harness, "2d_ode_solutions", scale);
        assert_eq!(harness.state().session.doc().plots().count(), 3, "three from lines, three solutions");
        assert_all_plots_visible(&harness, &flat);

        let file = "x' = -y, y' = x, z' = 0.3\n    from (4, 0, -4) for t from 0 to 25\n";
        harness.state_mut().session.start_scene(None, |doc| document::load_script(doc, file));
        run(&mut harness, &["view 3d"]);
        let shot3 = shot(&mut harness, "3d_ode_helix", scale);
        assert_all_plots_visible(&harness, &shot3);
        run(&mut harness, &["view xz"]);
        let side = shot(&mut harness, "2d_ode_helix_xz", scale);
        let (_, helix) = harness.state().session.doc().plots().next().expect("the helix");
        assert_eq!(side.count(helix.color()), 0, "a 3-variable solution is 3D only");
    }
}

/// Step 5c: fields. A slope field with a solution through it (the course picture), then a
/// damped oscillator's arrows with its spiral, in xy and at z = 0 in 3D.
#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn slope_fields_and_arrows() {
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        let file = "y' = x - y\n    slopes\n    from (0, 3)\n    from (0, -1)\n";
        harness.state_mut().session.start_scene(None, |doc| document::load_script(doc, file));
        run(&mut harness, &["view xy", "range x -5 5", "range y -4 4"]);
        let slopes = shot(&mut harness, "2d_ode_slope_field", scale);
        assert_all_plots_visible(&harness, &slopes);

        let file = "x' = y, y' = -x - 0.3*y\n    arrows normed\n    from (3, 0) for t from 0 to 30\n";
        harness.state_mut().session.start_scene(None, |doc| document::load_script(doc, file));
        // a new scene starts in 3D
        run(&mut harness, &["view xy", "range x -5 5", "range y -4 4"]);
        let arrows = shot(&mut harness, "2d_ode_arrows", scale);
        assert_all_plots_visible(&harness, &arrows);
        run(&mut harness, &["view 3d"]);
        let shot3 = shot(&mut harness, "3d_ode_arrows", scale);
        assert_all_plots_visible(&harness, &shot3);
    }
}

/// The color of the first plot of `kind`: its line's, which its drawing follows.
fn color_of(harness: &Harness<'static, CalcApp>, kind: document::PlotKind) -> document::Color {
    let doc = harness.state().session.doc();
    doc.plots().find(|(_, p)| p.kind() == kind).expect("a plot of that kind").1.color()
}

/// Equilibria (docs/design/equilibria.md) on damped Duffing: a saddle at the origin and two
/// stable spirals, each a dot colored by its type with its type above it, and the list in
/// the display column; then a named field in p and q (a damped pendulum's saddles and
/// spirals, a family over the view; arrows draw only a field in x and y, R3e).
#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn equilibria_dots_and_labels() {
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        let file = "x' = y, y' = x - x^3 - 0.2y\n    arrows normed\n    equilibria\n";
        harness.state_mut().session.start_scene(None, |doc| document::load_script(doc, file));
        run(&mut harness, &["view xy", "range x -2 2", "range y -1.5 1.5"]);
        let flat = shot(&mut harness, "2d_equilibria", scale);
        assert_all_plots_visible(&harness, &flat);
        let colors = [render::meshes::SADDLE_COLOR, render::meshes::STABLE_COLOR];
        for color in colors {
            assert!(flat.count(color) > flat.visible(10.0), "a dot of {color:?}");
        }
        let file = "G(p, q) = (q, -sin(p) - q/5)\n    equilibria\n";
        harness.state_mut().session.start_scene(None, |doc| document::load_script(doc, file));
        run(&mut harness, &["view xy", "range x -7 7", "range y -4 4"]);
        let named = shot(&mut harness, "2d_equilibria_named_field", scale);
        assert_all_plots_visible(&harness, &named);
        for color in colors {
            assert!(named.count(color) > named.visible(10.0), "a dot of {color:?}");
        }
    }
}

/// Equilibria's eigenvector lines on damped Duffing (the mockup's B): through the saddle,
/// its unstable direction solid in the line's color, its stable one dashed and lighter; the
/// spirals have none.
/// Then the same in a phase plane, y'' = y - y^3 - 0.2y' (names y and y').
#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn equilibria_eigenvector_lines() {
    use document::PlotKind;
    use render::meshes::stable_shade;
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        let file = "x' = y, y' = x - x^3 - 0.2y\n    arrows normed\n    equilibria\n        eigenvectors\n";
        harness.state_mut().session.start_scene(None, |doc| document::load_script(doc, file));
        run(&mut harness, &["view xy", "range x -2 2", "range y -1.5 1.5"]);
        let flat = shot(&mut harness, "2d_equilibria_eigenvectors", scale);
        // around the saddle at the origin (the middle of the view): the line's own color,
        // solid for the unstable direction and a lighter shade for the stable one
        let row = color_of(&harness, PlotKind::Eigenvectors);
        let middle = (0.3, 0.3, 0.7, 0.7);
        assert!(flat.count_in(row, middle) > flat.visible(40.0), "the unstable line");
        assert!(flat.count_in(stable_shade(row), middle) > flat.visible(20.0), "the stable line, dashed");
        let file = "y'' = y - y^3 - 0.2y'\n    equilibria\n        eigenvectors\n";
        harness.state_mut().session.start_scene(None, |doc| document::load_script(doc, file));
        run(&mut harness, &["view xy", "range x -2 2", "range y -1.5 1.5"]);
        let phase = shot(&mut harness, "2d_equilibria_eigenvectors_phase", scale);
        let row = color_of(&harness, PlotKind::Eigenvectors);
        assert!(phase.count_in(row, middle) > phase.visible(40.0), "the unstable line");
        assert!(phase.count_in(stable_shade(row), middle) > phase.visible(20.0), "the stable line, dashed");
    }
}

/// Equilibria's separatrices on damped Duffing (the mockup's C): the saddle's unstable
/// branches (solid, the line's color) curl into the two spirals, its stable ones (dashed,
/// lighter) come in from the edges. Then a damped pendulum in p and q: a separatrix at each
/// saddle of the family.
#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn equilibria_separatrices() {
    use document::PlotKind;
    use render::meshes::stable_shade;
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        let file = "x' = y, y' = x - x^3 - 0.2y\n    arrows normed\n    equilibria\n        eigenvectors\n        \
                    separatrices\n";
        harness.state_mut().session.start_scene(None, |doc| document::load_script(doc, file));
        run(&mut harness, &["view xy", "range x -2 2", "range y -1.5 1.5"]);
        let flat = shot(&mut harness, "2d_equilibria_separatrices", scale);
        let row = color_of(&harness, PlotKind::Separatrices);
        // the unstable branches reach the spirals, near the left and right of the view
        for side in [(0.05, 0.2, 0.3, 0.8), (0.7, 0.2, 0.95, 0.8)] {
            assert!(flat.count_in(row, side) > flat.visible(40.0), "an unstable branch in {side:?}");
        }
        // the stable branches reach the top and bottom edges
        for edge in [(0.0, 0.0, 1.0, 0.15), (0.0, 0.85, 1.0, 1.0)] {
            assert!(
                flat.count_in(stable_shade(row), edge) > flat.visible(10.0),
                "a stable branch in {edge:?}"
            );
        }
        let file = "G(p, q) = (q, -sin(p) - q/5)\n    equilibria\n        separatrices\n";
        harness.state_mut().session.start_scene(None, |doc| document::load_script(doc, file));
        run(&mut harness, &["view xy", "range x -7 7", "range y -4 4"]);
        let named = shot(&mut harness, "2d_equilibria_separatrices_named", scale);
        let row = color_of(&harness, PlotKind::Separatrices);
        assert!(named.count(row) > named.visible(200.0));
        assert!(named.count(stable_shade(row)) > named.visible(100.0));
    }
}

/// Equilibria in space (the Lorenz system, s = 10, r = 28, b = 8/3): the origin a saddle
/// and C± saddle-foci, their dots and types in the 3D box, the eigenvector lines, the
/// origin's unstable manifold and the stable curves of C±; then r = 0.5, one stable node.
#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn lorenz_equilibria_in_space() {
    use document::PlotKind;
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        let lorenz = "x' = 10*(y - x), y' = x*(28 - z) - y, z' = x*y - (8/3)*z\n    equilibria\n";
        let scene = ["view 3d", "range x -30 30", "range y -30 30", "range z -5 50"];
        harness.state_mut().session.start_scene(None, |doc| document::load_script(doc, lorenz));
        run(&mut harness, &scene);
        let dots = shot(&mut harness, "3d_equilibria_lorenz", scale);
        assert!(dots.count(render::meshes::SADDLE_COLOR) > dots.visible(20.0), "the dots");
        let file = format!("{lorenz}        eigenvectors\n");
        harness.state_mut().session.start_scene(None, |doc| document::load_script(doc, &file));
        run(&mut harness, &scene);
        let lines = shot(&mut harness, "3d_equilibria_lorenz_eigenvectors", scale);
        assert!(lines.count(color_of(&harness, PlotKind::Eigenvectors)) > lines.visible(40.0));
        let file = format!("{lorenz}        separatrices\n");
        harness.state_mut().session.start_scene(None, |doc| document::load_script(doc, &file));
        run(&mut harness, &scene);
        let traced = shot(&mut harness, "3d_equilibria_lorenz_separatrices", scale);
        assert!(traced.count(color_of(&harness, PlotKind::Separatrices)) > traced.visible(200.0));
        let calm = "x' = 10*(y - x), y' = x*(0.5 - z) - y, z' = x*y - (8/3)*z\n    equilibria\n";
        harness.state_mut().session.start_scene(None, |doc| document::load_script(doc, calm));
        run(&mut harness, &["view 3d"]);
        let node = shot(&mut harness, "3d_equilibria_stable_node", scale);
        assert!(node.count(render::meshes::STABLE_COLOR) > node.visible(10.0), "the dot");
    }
}

/// Step 5d: the pendulum y'' = -sin(y) in its phase plane (y across, y' up): its field,
/// a swing that rocks back and forth (a closed curve) and one that goes over the top.
#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn a_pendulums_phase_plane() {
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        let file = "y'' = -sin(y)\n    slopes phase\n    from (0, 2, 0) phase\n    from (0, -pi, 2.2) phase\n\
                    \x20   from (0, 1, 0)\n";
        harness.state_mut().session.start_scene(None, |doc| document::load_script(doc, file));
        run(&mut harness, &["view xy", "range x -4 4", "range y -3 3"]);
        let flat = shot(&mut harness, "2d_ode_phase_pendulum", scale);
        assert_eq!(harness.state().session.doc().plots().count(), 4);
        assert_all_plots_visible(&harness, &flat);
    }
}

/// Step 5e5: the Lorenz preset, its particles stepped on the GPU. `lorenz` writes its lines
/// and fits the box, so the cloud settles onto the attractor's two lobes inside it.
#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn the_lorenz_preset_on_the_gpu() {
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        harness.state_mut().session.apply(|doc| document::actions::add_preset(doc, document::Preset::Lorenz));
        toggle_particles(&mut harness); // paused before its first frame
        let doc = harness.state().session.doc();
        assert_eq!(doc.view().bounds(), [(-30.0, 30.0), (-30.0, 30.0), (0.0, 60.0)], "the box fits it");
        // fewer particles and bigger steps, so a few frames reach the attractor
        let particles = doc.entries()[4].id;
        harness
            .state_mut()
            .session
            .apply(|doc| document::actions::set_line_text(doc, particles, "particles 20000 step 0.05"));
        play(&mut harness, 60);
        let doc = harness.state().session.doc();
        let color = doc.line(particles).unwrap().color;
        let picture = shot(&mut harness, "3d_lorenz_preset", scale);
        let left = picture.count_in(color, (0.0, 0.0, 0.5, 1.0));
        let right = picture.count_in(color, (0.5, 0.0, 1.0, 1.0));
        assert!(
            left > picture.visible(400.0) && right > picture.visible(400.0),
            "two lobes: {left}, {right}"
        );
    }
}

/// Play or pause every `particles` line's flow. A running flow repaints every frame, so a
/// test pauses it before anything that waits for the window to settle (typing a command,
/// taking a shot), and steps frames with `Harness::step` while it plays (`play`).
fn toggle_particles(harness: &mut Harness<'static, CalcApp>) {
    let ids: Vec<_> = harness
        .state()
        .session
        .doc()
        .plots()
        .filter(|(_, plot)| plot.kind() == document::PlotKind::Particles)
        .map(|(id, _)| id)
        .collect();
    for id in ids {
        harness.state_mut().viewport.flows_mut().toggle_pause(id);
    }
}

/// Step `frames` frames with the particles playing, then pause them again.
fn play(harness: &mut Harness<'static, CalcApp>, frames: usize) {
    toggle_particles(harness);
    for _ in 0..frames {
        harness.step();
    }
    toggle_particles(harness);
}

/// Step 5e3: particles under any system. A damped oscillator's particles in the xy view
/// (plain, then colored by speed with trails), and a 3-variable system's in 3D.
#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn particles_under_any_system() {
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        let file = "x' = y, y' = -x - 0.3*y\n    particles 3000 step 0.05\n";
        harness.state_mut().session.start_scene(None, |doc| document::load_script(doc, file));
        toggle_particles(&mut harness); // paused while the view is set
        run(&mut harness, &["view xy", "range x -4 4", "range y -3 3"]);
        play(&mut harness, 20);
        let doc = harness.state().session.doc();
        let (_, plot) = doc.plots().next().unwrap();
        let color = plot.color();
        let plain = shot(&mut harness, "2d_particles", scale);
        assert!(plain.count(color) > plain.visible(300.0), "{}", plain.count(color));

        let id = harness.state().session.doc().entries()[1].id;
        harness
            .state_mut()
            .session
            .apply(|doc| document::actions::set_line_text(doc, id, "particles 3000 step 0.05 speed trails"));
        play(&mut harness, 20);
        let looks = shot(&mut harness, "2d_particles_speed_trails", scale);
        assert_ne!(looks.pixels, plain.pixels, "speed and trails change how they look");

        let file = "x' = y, y' = z, z' = -x - 0.5*y - z\n    particles 5000 speed trails 24 step 0.05\n";
        harness.state_mut().session.start_scene(None, |doc| document::load_script(doc, file));
        toggle_particles(&mut harness);
        run(&mut harness, &["view 3d"]);
        play(&mut harness, 20);
        let deep = shot(&mut harness, "3d_particles", scale);
        assert!(deep.spread() > 1.0);
    }
}

/// Step 9a: a vector field's arrows fill the 3D box, colored by |F| from the colormap's
/// dark end to its yellow end; in the xy view a field of three inputs says where to look,
/// and a field of two draws flat there.
#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn a_vector_fields_arrows_in_3d() {
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        let file = "F(x, y, z) = (-y, x, 0.3*z)\n    arrows density 8\n";
        harness.state_mut().session.start_scene(None, |doc| document::load_script(doc, file));
        run(&mut harness, &["view 3d"]);
        let shot3 = shot(&mut harness, "3d_vector_field", scale);
        let dark = document::rgb(68, 1, 84);
        let yellow = document::rgb(253, 231, 37);
        assert!(shot3.count(yellow) > shot3.visible(20.0), "the longest arrows: {}", shot3.count(yellow));
        assert!(shot3.count(dark) > shot3.visible(20.0), "the shortest arrows: {}", shot3.count(dark));

        run(&mut harness, &["view xy"]);
        let flat = shot(&mut harness, "2d_vector_field_of_three", scale);
        assert_eq!(flat.count(yellow), 0, "nothing of it in the plane");
        let notes = harness.state().viewport.notes();
        assert!(notes.values().any(|n| n.contains("3D view")), "{notes:?}");

        let file = "G(x, y) = (-y, x)\n    arrows normed\n";
        harness.state_mut().session.start_scene(None, |doc| document::load_script(doc, file));
        run(&mut harness, &["view xy", "range x -4 4", "range y -3 3"]);
        let plane = shot(&mut harness, "2d_vector_field", scale);
        let (_, field) = harness.state().session.doc().plots().next().expect("the arrows");
        assert!(plane.count(field.color()) > plane.visible(400.0), "{}", plane.count(field.color()));
    }
}

/// R3c: a plain `plot` draws a value in its type's default style: `g = grad(f)` (which takes
/// f's parameters, R3b) as arrows, and a point written out (`P + v`) as a dot.
#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn a_plain_plot_is_the_types_default() {
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        let file =
            "f(x, y) = x^2 - y^2\ng = grad(f)\n    plot\nP = (1, 1)\nv = vector(1, -2)\nP + v\n    dot\n";
        harness.state_mut().session.start_scene(None, |doc| document::load_script(doc, file));
        run(&mut harness, &["view xy", "range x -4 4", "range y -3 3"]);
        let shot = shot(&mut harness, "2d_plot_by_type", scale);
        let doc = harness.state().session.doc();
        let kinds: Vec<document::PlotKind> = doc.plots().map(|(_, p)| p.kind()).collect();
        assert_eq!(kinds, [document::PlotKind::Arrows { normed: false }, document::PlotKind::Point]);
        let (_, arrows) = doc.plots().next().expect("the arrows");
        assert!(shot.count(arrows.color()) > shot.visible(400.0), "{}", shot.count(arrows.color()));
    }
}

/// R3c: a system of three equations in x, y, z with no time on the right is a field in
/// space, drawn by arrows like `F(x, y, z)` (the user's line, as typed).
#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn a_system_in_space_draws_arrows() {
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        let file = "y' = y-xy/z,x'=2z/x,z'=z-x^-1/2\n    arrows\n";
        harness.state_mut().session.start_scene(None, |doc| document::load_script(doc, file));
        run(&mut harness, &["view 3d"]);
        let shot = shot(&mut harness, "3d_system_arrows", scale);
        let dark = document::rgb(68, 1, 84);
        assert!(shot.count(dark) > shot.visible(20.0), "the shortest arrows: {}", shot.count(dark));
    }
}

/// Type a line into the editor's empty slot (so an error line can exist).
fn type_new_line(harness: &mut Harness<'static, CalcApp>, text: &str) {
    harness.get_by_label(rusty_calc::editor::SLOT_NAME).click();
    harness.run();
    harness.get_by_label(rusty_calc::editor::SLOT_NAME).type_text(text);
    harness.run();
    harness.run();
}

#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn the_rows_are_colored_and_their_messages_legible() {
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        run(&mut harness, &["a = 2", "f(x) = a*sin(x) + (x^2)/(1 + (x - 1)^2)", "plot y = f(x) + 2.5"]);
        type_new_line(&mut harness, "z = f(x, q)");
        type_new_line(&mut harness, "y = 2 + * 3");
        type_new_line(&mut harness, "# a note: ℝ ∇ ‖v‖ î");
        let shot = shot(&mut harness, "rows_colored", scale);
        assert!(shot.spread() > 0.0);
        // numbers are orange in the editor
        let image = harness.render().expect("GPU");
        let orange =
            image.pixels().filter(|p| p.0[0] > 200 && (130..190).contains(&p.0[1]) && p.0[2] < 120).count();
        assert!(orange > 0, "numbers are drawn in their color");
    }
}

#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn the_display_column_shows_each_row_as_written_by_hand() {
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        let file = "a = 2\nf(x) = 1/(1 + x^2)\nS = sum(1/n^2, n, 1, 10)\nF(x, y, z) = (-y, x, 0)\n\
                    G(x, y, z) = curl(F)\ny = taylor(e^x, x, 0, 3)\nplot y = sqrt(x) + a\nz = f(x, q)\n\
                    # a note\n";
        harness.state_mut().session.start_scene(None, |doc| document::load_script(doc, file));
        let _ = shot(&mut harness, "display_column", scale);
        // the column holds light glyphs to the right of the text boxes
        let image = harness.render().expect("GPU");
        let (width, _) = image.dimensions();
        let sidebar = (rusty_calc::app::SIDEBAR_WIDTH * scale) as u32;
        let column = (sidebar / 2)..sidebar.min(width);
        let bright = image
            .enumerate_pixels()
            .filter(|(x, y, p)| column.contains(x) && *y > 60 && *y < 420 && p.0[0] > 180 && p.0[1] > 180)
            .count();
        assert!(bright > 300, "the column draws the displays ({bright} bright pixels)");
    }
}

#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn the_legends_formulas_are_typeset() {
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        run(
            &mut harness,
            &["view xy", "a = 2", "y = x^2/4", "y = a*sin(x)", "y = 1/(1 + x^2)", "contour z = x^2 + y^2"],
        );
        let rect = harness.state().viewport.rect().expect("drawn");
        harness.hover_at(egui::pos2(rect.center().x, rect.center().y));
        let shot = shot(&mut harness, "legend_typeset", scale);
        // the panel is at the top right, its formulas drawn in light ink
        let ink = shot.count_in([0.9, 0.9, 0.9], (0.55, 0.0, 1.0, 0.3));
        assert!(ink > shot.visible(150.0), "the legend's formulas are drawn ({ink} light pixels)");
    }
}

/// Rows that work something out show the answer in the display column, in x or in any
/// other variable (`diff(sin(t)*t, t)` can't be drawn, but its derivative is still an
/// answer). The PNG is the check that matters: the column once showed d/dx x² = d/dx x².
#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn worked_out_rows_show_their_answers() {
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        let file =
            "diff(x^2, x)\ndiff(sin(t)*t, t)\nf(x) = diff(x^3, x)\nexpand((u + 1)^2)\nfactor(x^2 - 1)\n";
        harness.state_mut().session.start_scene(None, |doc| document::load_script(doc, file));
        harness.run();
        let doc = harness.state().session.doc();
        for entry in doc.entries() {
            let read = doc.reading_of(entry.id).expect("every line is read");
            assert!(!matches!(read.item, document::reading::Item::Error(_)), "{:?}", read.item);
        }
        shot(&mut harness, "editor_worked_out_rows", scale);
    }
}

/// Each typed row shows its type under its display (R3h, decision 8), small and grey:
/// `f : ℝ² → ℝ`, `P ∈ ℝ²`, `A ∈ ℝ^(2×2)`, a system's `ℝ² → ℝ²`; drawing lines show none.
/// `types off` hides them. The PNGs are the check.
#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn typed_rows_show_their_types() {
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        let file = "a = 2\nf(x, y) = x*y\ng = grad(f)\n    arrows\nP = (1, 2)\nA = [[1, 2], [3, 4]]\n\
                    x' = y, y' = -x\ny' = t*y\nz = x^2 + y^2\n(u, v, u*v)\nsin(a)\n";
        harness.state_mut().session.start_scene(None, |doc| document::load_script(doc, file));
        harness.run();
        let doc = harness.state().session.doc();
        let captions: Vec<Option<String>> =
            doc.entries().iter().map(|e| document::display::type_caption(doc, e.id)).collect();
        assert_eq!(captions[1].as_deref(), Some("f : ℝ² → ℝ"));
        assert_eq!(captions[3], None, "a drawing line shows none");
        assert_eq!(captions[6].as_deref(), Some("ℝ² → ℝ²"));
        assert_eq!(captions[10].as_deref(), Some("ℝ"), "a constant row is its value (2026-12-12)");
        harness.run();
        shot(&mut harness, "editor_types_on", scale);
        harness.state_mut().session.run_command("types off");
        harness.run();
        shot(&mut harness, "editor_types_off", scale);
    }
}

/// A long answer wraps in the display column instead of running past it: broken before a
/// `+` or `=`, the later lines indented. The PNG is the check (open it).
#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn a_long_answer_wraps_in_the_display_column() {
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        let file = "y = taylor(e^x, x, 0, 12)\nexpand((a + b + c + d)^4)\nx^2 = 4\n";
        harness.state_mut().session.start_scene(None, |doc| document::load_script(doc, file));
        harness.run();
        shot(&mut harness, "editor_long_answer_wraps", scale);
    }
}

/// A row whose value is a constant shows it in the display column (`sin θ = 0.909297`), exact
/// when it is a number (`a + 1 = 3`); a bare number shows only itself.
#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn constant_rows_show_their_values() {
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        let file = "theta = 2\nsin(theta)\na = 2\na + 1\nf(x) = x^2\nf(3)\nb = sin(a)*f(2)\n";
        harness.state_mut().session.start_scene(None, |doc| document::load_script(doc, file));
        harness.run();
        shot(&mut harness, "editor_constant_values", scale);
    }
}

/// Greek names typed spelled out (lang/greek.rs): highlighted as one name each, shown as their
/// letter alone in the display column, defined or not (`theta` is θ, never t·h·e·t·a).
#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn greek_names_show_as_their_letters() {
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        let file = "omega = 2\nr(theta) = 1 + cos(theta)\ndiff(sin(theta)^2, theta)\n\
                    alpha = 0.5\nmu = 3\ng(x) = alpha*x^2 + mu*omega\nintegrate(cos(phi), phi)\n";
        harness.state_mut().session.start_scene(None, |doc| document::load_script(doc, file));
        harness.run();
        let doc = harness.state().session.doc();
        for entry in doc.entries() {
            let read = doc.reading_of(entry.id).expect("every line is read");
            assert!(!matches!(read.item, document::reading::Item::Error(_)), "{:?}", read.item);
        }
        shot(&mut harness, "editor_greek_names", scale);
    }
}

/// `solve(…)` rows (display.md, "solve rows"): exact roots, a family with its whole number,
/// a system, a numeric answer with its range, a variable other than x, and an error. Nothing
/// is drawn in the viewport; the PNG is the check (the answers are typeset, not printed).
#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn solve_rows_show_their_answers() {
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        let file = "f(x) = x^2 - 2\nsolve(f(x) = 0, x)\nsolve(sin(x) = 1/2, x)\nsolve(t^2 = 4, t)\n\
                    solve(x + y = 3, x - y = 1, x, y)\nsolve(cos(x) = x, x)\nsolve(x^2 = 2)\n\
                    solve(a*x^2 = a, x)\nsolve(a*x = 1, x)\nsolve(a*x + y = 1, x - y = 2, x, y)\nsolve(x^3 = 2, x)\n\
                    solve(x^3 - 3x + 1 = 0, x)\nsolve(x^3 + x + 1 = 0, x)\n";
        harness.state_mut().session.start_scene(None, |doc| document::load_script(doc, file));
        harness.run();
        let doc = harness.state().session.doc();
        let errors = doc
            .entries()
            .iter()
            .filter(|e| {
                matches!(doc.reading_of(e.id).map(|r| &r.item), Some(document::reading::Item::Error(_)))
            })
            .count();
        assert_eq!(errors, 1, "only solve(x^2 = 2), with no unknown, is an error");
        shot(&mut harness, "editor_solve_rows", scale);
    }
}

// ---- matrices drawn (Steps 9e, 9f) ---------------------------------------------------

/// A scene from `file`, in the xy view over -5..5 (so a unit is a tenth of the width).
fn matrix_scene(scale: f32, file: &str, name: &str) -> (Harness<'static, CalcApp>, Shot, render::Frame) {
    let mut harness = gpu_harness(scale);
    harness.state_mut().session.start_scene(None, |doc| document::load_script(doc, file));
    run(&mut harness, &["view xy", "range x -5 5", "range y -5 5"]);
    let shot = shot(&mut harness, name, scale);
    let state = harness.state();
    let rect = state.viewport.rect().expect("drawn");
    let plan = render::frame(
        state.session.doc(),
        state.viewport.camera(),
        f64::from(rect.width()),
        f64::from(rect.height()),
    );
    (harness, shot, plan)
}

/// Whether some pixel within `radius` pixels of the world point `p` is close to `want` (a
/// thin line is antialiased, and lands between pixels).
fn drawn_at(shot: &Shot, plan: &render::Frame, p: [f64; 3], want: Color, radius: i32) -> bool {
    let (x, y) = plan.world_to_screen(p).expect("in view");
    let (cx, cy) = ((x * f64::from(shot.scale)).round() as i32, (y * f64::from(shot.scale)).round() as i32);
    let want = want.map(|v| (v * 255.0).round() as i32);
    (-radius..=radius).any(|dy| {
        (-radius..=radius).any(|dx| {
            let (px, py) = (cx + dx, cy + dy);
            let inside = px >= 0 && py >= 0 && (px as usize) < shot.width && (py as usize) < shot.height;
            inside && {
                let pixel = shot.at(px as usize, py as usize);
                (0..3).all(|k| (i32::from(pixel[k]) - want[k]).abs() < 40)
            }
        })
    })
}

fn first_plot_color(harness: &Harness<'static, CalcApp>) -> Color {
    harness.state().session.doc().plots().next().expect("a plot").1.color()
}

/// A shear moves the grid's vertical lines onto slanted ones, over the grey grid, and î and ĵ
/// land at the matrix's columns.
#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn a_shear_moves_the_grid() {
    for scale in SCALES {
        let (harness, shot, plan) =
            matrix_scene(scale, "A = [[1, 1], [0, 1]]\n    plot\n", "2d_matrix_shear");
        let color = first_plot_color(&harness);
        assert!(shot.count(color) > shot.visible(2000.0), "{}", shot.count(color));
        // the line x = 1 became the slope-1 line through (1, 0): (3, 2) is on it
        assert!(drawn_at(&shot, &plan, [3.0, 2.0, 0.0], color.map(|c| c * 0.55), 3), "the moved line x = 1");
        // î stays at (1, 0), ĵ goes to (1, 1): the arrows' tips
        assert!(drawn_at(&shot, &plan, [1.0, 1.0, 0.0], color, 3), "ĵ's tip");
    }
}

#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn a_rotation_turns_the_grid_and_a_singular_matrix_collapses_it() {
    for scale in SCALES {
        // a quarter turn: î to (0, 1), ĵ to (-1, 0); the lattice maps onto itself
        let (harness, shot, plan) =
            matrix_scene(scale, "R = [[0, -1], [1, 0]]\n    plot\n", "2d_matrix_rotation");
        let color = first_plot_color(&harness);
        assert!(drawn_at(&shot, &plan, [0.0, 0.8, 0.0], color, 3), "î's arrow");
        assert!(drawn_at(&shot, &plan, [-0.8, 0.0, 0.0], color, 3), "ĵ's arrow");
        // a rank-1 matrix: everything lands on y = 2x, and nothing on y = -x
        let (harness, shot, plan) =
            matrix_scene(scale, "S = [[1, 2], [2, 4]]\n    plot\n", "2d_matrix_singular");
        let color = first_plot_color(&harness);
        assert!(drawn_at(&shot, &plan, [1.5, 3.0, 0.0], color.map(|c| c * 0.55), 3), "the collapsed line");
        assert!(!drawn_at(&shot, &plan, [3.0, -3.0, 0.0], color, 4), "nothing off the line");
        harness.get_by_label_contains("is singular (det = 0)"); // the editor's note under the line
    }
}

#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn a_morph_is_halfway_between_the_identity_and_the_matrix() {
    for scale in SCALES {
        let file = "s = 0.5\nA = [[2, 0], [0, 4]]\n    morph s\n";
        let (harness, shot, plan) = matrix_scene(scale, file, "2d_matrix_morph_half");
        let color = first_plot_color(&harness);
        // (1 − s)I + sA at s = 1/2 is diag(1.5, 2.5): î's arrow ends at (1.5, 0), ĵ's at (0, 2.5)
        assert!(drawn_at(&shot, &plan, [1.4, 0.0, 0.0], color, 3), "î's arrow");
        assert!(drawn_at(&shot, &plan, [0.0, 2.4, 0.0], color, 3), "ĵ's arrow");
        harness.get_by_label_contains("s = 0.5"); // the note under the line says where it is
    }
}

#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn eigen_lines_are_drawn_through_the_origin_and_complex_ones_are_said() {
    for scale in SCALES {
        let (harness, shot, plan) =
            matrix_scene(scale, "A = [[2, 1], [1, 2]]\n    eigen\n", "2d_matrix_eigen");
        let color = first_plot_color(&harness);
        assert!(drawn_at(&shot, &plan, [3.0, 3.0, 0.0], color, 2), "λ = 3 along (1, 1)");
        assert!(drawn_at(&shot, &plan, [-3.0, 3.0, 0.0], color, 2), "λ = 1 along (1, -1)");
        assert!(!drawn_at(&shot, &plan, [3.0, 0.5, 0.0], color, 2), "nothing between them");
        // a rotation has no real eigenvector: nothing drawn, and the line says why
        let (harness, shot, _) =
            matrix_scene(scale, "R = [[0, -1], [1, 0]]\n    eigen\n", "2d_matrix_eigen_complex");
        assert_eq!(shot.count(first_plot_color(&harness)), 0, "no line");
        harness.get_by_label_contains("complex eigenvalues");
    }
}

/// `eigen(A)` in a row: the display column shows the eigenvalues with their vectors. The PNG
/// is the check: a typeset `λ = 1: (1, -1) …`, not the text of the call.
#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn the_display_column_shows_eigen() {
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        let file = "A = [[2, 1], [1, 2]]\neigen(A)\nR = [[0, -1], [1, 0]]\neigen(R)\neigen([[0, 0, 2], [1, 0, 0], [0, 1, 0]])\n";
        harness.state_mut().session.start_scene(None, |doc| document::load_script(doc, file));
        let _ = shot(&mut harness, "display_column_eigen", scale);
        let doc = harness.state().session.doc();
        for entry in doc.entries() {
            let read = doc.reading_of(entry.id).expect("every line is read");
            assert!(!matches!(read.item, document::reading::Item::Error(_)), "{:?}", read.item);
        }
    }
}

/// The legend's row for an ODE solution has its value at the cursor (`legend_solution_*.png`,
/// top right): u' = x − u from (0, 3) is u = x − 1 + 4e^(−x), so 1.4715 at x = 1.
#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn the_legend_reads_a_solution_at_the_cursor() {
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        let file = "u' = x - u\n    from (0, 3)\n";
        harness.state_mut().session.start_scene(None, |doc| document::load_script(doc, file));
        run(&mut harness, &["view xy", "range x -5 5", "range y -4 4"]);
        let rect = harness.state().viewport.rect().expect("drawn");
        let plan = render::frame(
            harness.state().session.doc(),
            harness.state().viewport.camera(),
            f64::from(rect.width()),
            f64::from(rect.height()),
        );
        // the cursor at x = 1, below the curve
        let (x, y) = plan.world_to_screen([1.0, -2.0, 0.0]).expect("in view");
        harness.hover_at(egui::pos2(rect.left() + x as f32, rect.top() + y as f32));
        let shot = shot(&mut harness, "legend_solution", scale);
        // the legend's dot on the curve at x = 1
        let value = 4.0 * (-1.0_f64).exp();
        let color = first_plot_color(&harness);
        assert!(drawn_at(&shot, &plan, [1.0, value, 0.0], color, 5), "a dot on the solution");
    }
}

/// A tangent row's display column shows the plane (or line) it draws, with its guards, not
/// the graph it touches (`display_column_tangent_*.png`; the check is the picture).
#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn a_tangent_rows_display_is_its_plane() {
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        let file = "tangent z = (x^2 + y^2)/8 at (2, 4) {-2 <= x <= 6}{0 <= y <= 8}\n\
                    tangent y = x^2/4 at 2\na = 1\ntangent x = y^2/4 at a\n";
        harness.state_mut().session.start_scene(None, |doc| document::load_script(doc, file));
        let _ = shot(&mut harness, "display_column_tangent", scale);
        let doc = harness.state().session.doc();
        for entry in doc.entries() {
            let read = doc.reading_of(entry.id).expect("every line is read");
            assert!(!matches!(read.item, document::reading::Item::Error(_)), "{:?}", read.item);
        }
    }
}

/// The hovered curve's crossings with a graph of the other direction and with a parametric
/// curve are ringed (`crossings_graph_*.png`: y = x over x = y²/4; `crossings_parametric_*.png`:
/// an ellipse over y = x/2 and x = y²/2 − 2; `crossings_loops_*.png`: two parametric circles).
#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn crossings_across_directions_and_of_parametric_curves_are_marked() {
    type Scene = (&'static str, &'static [&'static str], [f64; 2], &'static [[f64; 2]]);
    let scenes: [Scene; 3] = [
        ("crossings_graph", &["y = x", "x = y^2/4"], [2.0, 2.0], &[[4.0, 4.0]]),
        (
            "crossings_parametric",
            &["(3cos(t), 2sin(t))", "y = x/2", "x = y^2/2 - 2"],
            [3.0, 0.0],
            // the ellipse on the line: x = ±3/√(1 + 9/16)
            &[[2.4, 1.2], [-2.4, -1.2]],
        ),
        (
            "crossings_loops",
            &["(2cos(t), 2sin(t))", "(2 + 2cos(t), 2sin(t))"],
            [-2.0, 0.0],
            &[[1.0, 1.732_050_807_568_877_2], [1.0, -1.732_050_807_568_877_2]],
        ),
    ];
    for scale in SCALES {
        for (name, lines, on_curve, crossings) in scenes {
            let mut harness = gpu_harness(scale);
            run(&mut harness, &["view xy", "range x -6 6", "range y -5 5"]);
            run(&mut harness, lines);
            let rect = harness.state().viewport.rect().expect("drawn");
            let plan = render::frame(
                harness.state().session.doc(),
                harness.state().viewport.camera(),
                f64::from(rect.width()),
                f64::from(rect.height()),
            );
            let (x, y) = plan.world_to_screen([on_curve[0], on_curve[1], 0.0]).expect("in view");
            harness.hover_at(egui::pos2(rect.left() + x as f32, rect.top() + y as f32));
            let shot = shot(&mut harness, name, scale);
            // each ring is white round a dark middle
            for p in crossings {
                let point = [p[0], p[1], 0.0];
                assert!(drawn_at(&shot, &plan, point, [1.0, 1.0, 1.0], 8), "{name}: a ring at {p:?}");
            }
        }
    }
}

/// `critical(f)` and `extrema(f, g = c)` rows in x, y and z: their lists in the display
/// column and their points as dots, each with its word, in the 3D box.
#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn critical_and_extrema_rows_in_space() {
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        let scene = ["view 3d", "range x -3 3", "range y -3 3", "range z -3 3"];
        // the second row's points are long, so their decimals are beside them
        let file = "f(x, y, z) = x^3 - 3x + y^2 + z^2\ncritical(f) color #ff8800\n\
                    critical(x^4/4 - 3x^2/2 + x + y^2 + z^2)\n";
        harness.state_mut().session.start_scene(None, |doc| document::load_script(doc, file));
        run(&mut harness, &scene);
        let critical = shot(&mut harness, "3d_critical_row", scale);
        assert!(critical.count([1.0, 0x88 as f32 / 255.0, 0.0]) > critical.visible(20.0), "the dots");

        let file = "extrema(x + y + z, x^2 + y^2 + z^2 = 3) color #00ccff\n";
        harness.state_mut().session.start_scene(None, |doc| document::load_script(doc, file));
        run(&mut harness, &scene);
        let extrema = shot(&mut harness, "3d_extrema_row", scale);
        assert!(extrema.count([0.0, 0xcc as f32 / 255.0, 1.0]) > extrema.visible(20.0), "the dots");
    }
}

/// Numeric searches follow the camera: a `solve` row and a planar system's equilibria say
/// the range the 2D view shows, which the app tells the document.
#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn numeric_answers_say_the_range_the_view_shows() {
    use document::display::{Display, Worked};
    let mut harness = gpu_harness(1.0);
    let file = "solve(cos(x) = x/10, x)\nx' = y, y' = cos(x) - x/10\n    equilibria\n";
    harness.state_mut().session.start_scene(None, |doc| document::load_script(doc, file));
    run(&mut harness, &["view xy", "range x -3 3", "range y -2 2"]);
    let shot = shot(&mut harness, "2d_searched_rows", 1.0);
    assert!(shot.pixels.len() > 1);
    let doc = harness.state().session.doc();
    let seen = harness.state().viewport.shown_ranges(doc);
    assert!(seen[0].0 <= -3.0 && seen[0].1 >= 3.0, "{seen:?}");
    let id = doc.entries()[0].id;
    let Some(Display::Shown(shown)) = doc.display_of(id) else { panic!("the solve row answers") };
    let Some(Worked::Solved(answer)) = &shown.result else { panic!("an answer") };
    let Some(mathcore::Solved::Numeric(roots)) = answer.found() else { panic!("numeric roots") };
    assert_eq!((roots.lo, roots.hi), seen[0]);
}

/// What can't be told is an answer beside its line, with why, not a warning marker.
#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn cant_tell_answers_are_rows_with_their_reason() {
    let mut harness = gpu_harness(1.0);
    let file = "solve(x*y = 1, x + y = 3, x, y)\nsolve(floor(x) = 2, x)\n\
                extrema(x^2 + y^2 + 0*z, x^2 + y^2 + z^2 = 1)\n\
                integrate(sin(t)/sqrt(t), t)\nintegrate(e^(u^2), u)\n\
                z = (x - y)^2\n    critical points\n";
    harness.state_mut().session.start_scene(None, |doc| document::load_script(doc, file));
    run(&mut harness, &["view 3d"]);
    let shot = shot(&mut harness, "cant_tell_rows", 1.0);
    assert!(shot.pixels.len() > 1);
}

/// A long `solve` answer, a searched one's "found in" line and a point's can't tell wrap at
/// their commas, "or"s and signs, a sentence with none between its words.
#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn a_long_solve_answer_wraps() {
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        let file = "solve(cos(t) = t/10, t)\nsolve(x^4 - 10x^2 + 1 = 0, x)\n\
                    solve(u*v = 1, u + v = 3, u, v)\nu' = v, v' = cos(u) - u/10\n    equilibria\n";
        harness.state_mut().session.start_scene(None, |doc| document::load_script(doc, file));
        run(&mut harness, &["view xy"]);
        shot(&mut harness, "editor_long_solve_wraps", scale);
        // a long root with a condition, and long exact points: their decimals beside them
        let file = "solve((x^3 - 3x + 1)*a = 0, x)\np' = q, q' = p^3 - 3p + 1\n    equilibria\n";
        harness.state_mut().session.start_scene(None, |doc| document::load_script(doc, file));
        run(&mut harness, &["view xy"]);
        shot(&mut harness, "editor_long_points", scale);
    }
}

/// Iterated maps (docs/design/maps.md, Z1): the orbit of cos settling, and the logistic map
/// at r = 3.2 ending in a period of 2, as dots at (k, x_k), with the rows shown x ↦ f(x).
/// Then equilibria close together, whose names keep off each other.
#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn a_maps_orbit_is_dots() {
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        let file = "x -> cos(x)\n    from 0 steps 30\nr = 3.2\nx -> r*x*(1 - x) {0 <= x <= 1}\n    \
                    from 0.2 steps 30\nx -> 2x {x < 100}\n    from 0.01 steps 30\n";
        harness.state_mut().session.start_scene(None, |doc| document::load_script(doc, file));
        run(&mut harness, &["view xy", "range x -1 31", "range y -0.2 1.6"]);
        let orbits = shot(&mut harness, "2d_map_orbits", scale);
        assert_all_plots_visible(&harness, &orbits);
        let file = "x' = y, y' = x - x^3 - 0.2y\n    arrows normed\n    equilibria\n";
        harness.state_mut().session.start_scene(None, |doc| document::load_script(doc, file));
        run(&mut harness, &["view xy", "range x -12 12", "range y -8 8"]);
        shot(&mut harness, "2d_equilibria_close_names", scale);
    }
}

#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn a_complex_constant_has_two_sliders() {
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        run(&mut harness, &["a = 2", "c = -0.8 + 0.156i", "y = a*x", "y = |c|*x^2"]);
        harness.get_by_label("Slider a");
        harness.get_by_label("Slider Re c");
        harness.get_by_label("Slider Im c");
        let shot = shot(&mut harness, "complex_sliders", scale);
        assert_all_plots_visible(&harness, &shot);
    }
}

/// A harness that waits for a picture's run to end, which takes a few frames.
fn picture_harness(scale: f32) -> Harness<'static, CalcApp> {
    Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .with_pixels_per_point(scale)
        .with_max_steps(200)
        .wgpu_setup(common::shared_gpu())
        .build_eframe(|cc| CalcApp::new(cc))
}

/// The Mandelbrot preset: its picture, its legend with the bar, and the cursor's point.
#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn the_mandelbrot_preset_is_a_picture_with_its_bar() {
    for scale in SCALES {
        let mut harness = picture_harness(scale);
        type_command(&mut harness, "mandelbrot");
        harness.run(); // until the run is over
        let rect = harness.state().viewport.rect().expect("drawn");
        harness.event(egui::Event::PointerMoved(rect.center() + egui::vec2(40.0, 30.0)));
        let picture = shot(&mut harness, "2d_mandelbrot", scale);
        // the set is black, and the first bands aren't
        assert!(picture.count([0.0; 3]) > picture.visible(5000.0), "the set");
        assert!(picture.count(render::pictures::count_color(1, 200)) > picture.visible(1000.0), "a band");
    }
}

/// A Julia set, with its constant's two sliders.
#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn a_julia_set_has_its_picture_and_two_sliders() {
    for scale in SCALES {
        let mut harness = picture_harness(scale);
        let file = "c = -0.8 + 0.156i\np = grid(-1.6 - 1i, 1.6 + 1i, 600)\nz -> z^2 + c {|z| <= 2}\n    \
                    from p steps 200 colormap\n";
        harness.state_mut().session.start_scene(None, |doc| document::load_script(doc, file));
        run(&mut harness, &["view xy", "range x -2 2", "range y -1.5 1.5"]);
        let picture = shot(&mut harness, "2d_julia", scale);
        assert!(picture.count([0.0; 3]) > picture.visible(100.0), "what stays");
        assert!(picture.count(render::pictures::count_color(1, 200)) > picture.visible(1000.0), "a band");
    }
}

/// The bifurcation diagram of the logistic map (maps.md): a run at each point of a real grid,
/// its first 500 steps left out, drawn as small see-through dots at (r, x).
#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn a_real_grids_runs_are_the_bifurcation_diagram() {
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        let file = "r = grid(2.5, 4, 800)\nx -> r*x*(1 - x)\n    from 0.5 steps 1000 skip 500\n";
        harness.state_mut().session.start_scene(None, |doc| document::load_script(doc, file));
        run(&mut harness, &["view xy", "range x 2.4 4.1", "range y -0.05 1.05"]);
        let diagram = shot(&mut harness, "2d_bifurcation", scale);
        assert_all_plots_visible(&harness, &diagram);
        // zoomed into the window of period 3
        run(&mut harness, &["range x 3.74 3.9", "range y 0 1"]);
        shot(&mut harness, "2d_bifurcation_zoomed", scale);
    }
}

/// Domain coloring (complex.md, 8d): w = c² + 1 over a square of ℂ, each cell colored by w's
/// angle and size, with its key and the cursor's value; then zeros and poles of a quotient.
#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn a_value_over_a_grid_is_colored_by_angle_and_size() {
    for scale in SCALES {
        let mut harness = picture_harness(scale);
        let file = "c = grid(-2 - 2i, 2 + 2i, 400)\nw = c^2 + 1\n    plot colormap\n";
        harness.state_mut().session.start_scene(None, |doc| document::load_script(doc, file));
        run(&mut harness, &["view xy", "range x -3 3", "range y -2.2 2.2"]);
        let rect = harness.state().viewport.rect().expect("drawn");
        harness.event(egui::Event::PointerMoved(rect.center() + egui::vec2(60.0, 50.0)));
        // the grid's row, under the mouse, has its button that fits it to the view
        harness.get_by_label(&rusty_calc::editor::line_name(1)).click();
        harness.run();
        assert!(harness.query_by_label(&rusty_calc::editor::fit_name(1)).is_some());
        let picture = shot(&mut harness, "2d_domain_coloring", scale);
        // the zeros at ±i are black, and the pure red of w = 1 (at c = 0) shows
        assert!(picture.count([0.0; 3]) > 0, "a zero");
        assert!(picture.count(render::pictures::domain_color([1.0, 0.0])) > 0, "w = 1");
        // w = (c² − 1)/(c² + 1): zeros black, poles white
        let file = "c = grid(-2 - 2i, 2 + 2i, 400)\nw = (c^2 - 1)/(c^2 + 1)\n    plot colormap\n";
        harness.state_mut().session.start_scene(None, |doc| document::load_script(doc, file));
        run(&mut harness, &["view xy", "range x -3 3", "range y -2.2 2.2"]);
        shot(&mut harness, "2d_domain_poles", scale);
        // overflow (white), and a point with no value (grey)
        let file = "c = grid(-2 - 2i, 2 + 2i, 41)\nw = exp(100/c)\n    plot colormap\n";
        harness.state_mut().session.start_scene(None, |doc| document::load_script(doc, file));
        run(&mut harness, &["view xy", "range x -3 3", "range y -2.2 2.2"]);
        let edge = shot(&mut harness, "2d_domain_overflow", scale);
        assert!(edge.count([1.0; 3]) > edge.visible(300.0), "overflow is white");
        assert!(edge.count(render::pictures::UNDEFINED_COLOR) > 0, "no value at 0");
        // a value near f32's largest is white, not the black of a zero
        let file = "c = grid(-2 - 2i, 2 + 2i, 41)\nw = 2*10^38 + c\n    plot colormap\n";
        harness.state_mut().session.start_scene(None, |doc| document::load_script(doc, file));
        run(&mut harness, &["view xy", "range x -3 3", "range y -2.2 2.2"]);
        let huge = shot(&mut harness, "2d_domain_huge", scale);
        assert!(huge.count([1.0; 3]) > huge.visible(3000.0), "huge is white");
        // (inside the picture, clear of the legend's box: only the tick labels' outlines)
        let black = huge.count_in([0.0; 3], (0.2, 0.3, 0.8, 0.7));
        assert!(black < huge.visible(1500.0), "never black: {black}");
    }
}

/// The modulus surface (complex.md, 8e): the same `plot colormap` line in 3D, |w| up, in the
/// hue of w's angle. A polynomial with two zeros, then a quotient whose poles leave the box.
#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn a_value_over_a_grid_in_3d_is_its_modulus_surface() {
    for scale in SCALES {
        let mut harness = picture_harness(scale);
        // each with where the cursor goes from the middle, in the view's heights
        for (value, name, off) in
            [("c^2 + 1", "3d_modulus_surface", 0.0), ("(c^2 - 1)/(c^2 + 1)", "3d_modulus_poles", 0.08)]
        {
            let file = format!("c = grid(-2 - 2i, 2 + 2i, 400)\nw = {value}\n    plot colormap\n");
            harness.state_mut().session.start_scene(None, |doc| document::load_script(doc, &file));
            run(&mut harness, &["view 3d", "range x -2.5 2.5", "range y -2.5 2.5", "range z 0 5"]);
            let surface = shot(&mut harness, name, scale);
            // the hue's key, top right: cyan is its two ends, and the surfaces' shaded side
            // keeps most of its colour
            let cyan = render::pictures::domain_color([-1.0, 0.0]);
            assert!(surface.count_in(cyan, (0.5, 0.0, 1.0, 0.15)) > surface.visible(50.0), "the key");
            // under the cursor: the point, w and |w|
            let rect = harness.state().viewport.rect().expect("drawn");
            harness.event(egui::Event::PointerMoved(rect.center() + egui::vec2(-off, off) * rect.height()));
            let hovered = shot(&mut harness, &format!("{name}_hover"), scale);
            let row = |s: &Shot| s.pixels[..s.width * (s.height / 5)].to_vec();
            assert_ne!(row(&hovered), row(&surface), "the panel has its line at the cursor");
            harness.event(egui::Event::PointerGone);
        }
    }
}

/// The marks of a hovered curve whose zeros and extrema are close together: their labels keep
/// off each other.
#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn close_marks_on_a_hovered_curve_keep_off_each_other() {
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        run(&mut harness, &["y = x^3 - x", "view xy", "range x -16 16", "range y -10 10"]);
        let rect = harness.state().viewport.rect().expect("drawn");
        // on the curve at x = 2, y = 6 (32 units across, and as many points a unit up)
        let at = rect.center() + egui::vec2(2.0, -6.0) * rect.width() / 32.0;
        harness.event(egui::Event::PointerMoved(at));
        let marked = shot(&mut harness, "2d_focus_close_marks", scale);
        assert_all_plots_visible(&harness, &marked);
    }
}

/// 3D: a row per surface, and at the cursor its (x, y), each z = f(x, y)'s z and a dot on
/// the surface hovered (round 35).
#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn the_3d_legend_reads_the_surface_under_the_cursor() {
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        let file = "z = (x^2 + y^2)/8\n    plot\n    tangent at (2, 2)\nz = sqrt(x + y) - 8\n    plot\n\
                    x = y^2/8 - 9 + 0*z\n    plot\n";
        harness.state_mut().session.start_scene(None, |doc| document::load_script(doc, file));
        harness.run();
        let rect = harness.state().viewport.rect().expect("drawn");
        harness.hover_at(egui::pos2(rect.left() + 10.0, rect.bottom() + 20.0)); // off the view
        shot(&mut harness, "legend_3d", scale);
        let plan = render::frame(
            harness.state().session.doc(),
            harness.state().viewport.camera(),
            f64::from(rect.width()),
            f64::from(rect.height()),
        );
        let on = [-3.0, -4.0, 25.0 / 8.0];
        let (x, y) = plan.world_to_screen(on).expect("in view");
        harness.hover_at(egui::pos2(rect.left() + x as f32, rect.top() + y as f32));
        let shot = shot(&mut harness, "legend_3d_hover", scale);
        assert!(shot.count_in(BLUE, (0.0, 0.0, 1.0, 1.0)) > shot.visible(30.0));
    }
}

/// `dots` under solve rows (round 35): a dot at each root, and the row itself draws nothing.
#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn dots_at_a_solve_rows_roots() {
    for scale in SCALES {
        let mut harness = gpu_harness(scale);
        let file = "y = x^2/4\n    plot\ny = x/2 + 2\n    plot\nsolve(x^2/4 = x/2 + 2, x)\n    dots\n\
                    solve(sin(x) = 0, x)\n    dots\nsolve(x^2 = a, x)\n    dots\n";
        harness.state_mut().session.start_scene(None, |doc| document::load_script(doc, file));
        run(&mut harness, &["view xy", "range x -10 10", "range y -4 8"]);
        let rect = harness.state().viewport.rect().expect("drawn");
        let plan = render::frame(
            harness.state().session.doc(),
            harness.state().viewport.camera(),
            f64::from(rect.width()),
            f64::from(rect.height()),
        );
        let shot = shot(&mut harness, "dots", scale);
        let colors: Vec<Color> = harness
            .state()
            .session
            .doc()
            .plots()
            .filter(|(_, p)| p.kind() == document::PlotKind::Roots)
            .map(|(_, p)| p.color())
            .collect();
        for p in [[-2.0, 1.0, 0.0], [4.0, 4.0, 0.0]] {
            assert!(drawn_at(&shot, &plan, p, colors[0], 4), "a dot at {p:?}");
        }
        assert!(drawn_at(&shot, &plan, [std::f64::consts::PI, 0.0, 0.0], colors[1], 4));
    }
}
