//! Hostile inputs for everything between typing and the GPU: commands, meshes, the grid,
//! the readout and the cameras. Nothing may crash or hang, and whatever reaches the GPU must
//! be finite. Cases run on a 1 MB stack with a timeout (see mathcore's tests/stress.rs).
#![allow(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "tests run cases on a small-stack thread with a timeout"
)]

use std::sync::mpsc;
use std::time::Duration;

use document::{Document, MAX_LOG, Plane, Plot, PlotKind, Session};
use mathcore::parse_equation;
use render::focus::{MAX_CROSSING_CURVES, MAX_MARKS_PER_KIND, focus_marks};
use render::meshes::MAX_GRID_LINES;
use render::{Camera2D, Camera3D, DEFAULT_BOUNDS, Mesh, Region, Shape, grid_mesh, plot_mesh, readout};

fn on_small_stack<T: Send + 'static>(seconds: u64, work: impl FnOnce() -> T + Send + 'static) -> T {
    let (tx, rx) = mpsc::channel();
    std::thread::Builder::new()
        .stack_size(1 << 20)
        .spawn(move || {
            let _ = tx.send(work());
        })
        .expect("spawn a test thread");
    rx.recv_timeout(Duration::from_secs(seconds)).expect("finished in time (no hang, no crash)")
}

fn assert_finite(mesh: &Mesh, what: &str) {
    let finite = match &mesh.shape {
        Shape::Lines(v) => v.iter().all(|v| v.position.iter().all(|c| c.is_finite())),
        Shape::Triangles(v) => v.iter().all(|v| v.position.iter().chain(&v.normal).all(|c| c.is_finite())),
        Shape::Grid(v) => v.iter().all(|v| v.position.iter().all(|c| c.is_finite())),
        Shape::Dots(v) => v.iter().all(|v| v.position.iter().all(|c| c.is_finite())),
    } && mesh.labels.iter().all(|l| l.anchor.iter().all(|c| c.is_finite()));
    assert!(finite, "{what}: a vertex the GPU can't draw");
}

/// Every region a plot can be drawn in: 3D, and each plane at a few zooms.
fn regions() -> Vec<Region> {
    let mut regions = vec![Region::ThreeD(DEFAULT_BOUNDS)];
    for plane in Plane::ALL {
        for (h, v) in
            [((-10.0, 10.0), (-6.0, 6.0)), ((-1e6, 1e6), (0.0, 1e-3)), ((1e5, 1e5 + 1.0), (-1.0, 1.0))]
        {
            regions.push(Region::Plane { plane, h_range: h, v_range: v });
        }
    }
    regions
}

/// Draw and read out every plot in the document, everywhere: what the viewport does.
fn draw_everything(doc: &Document) {
    for (_, plot) in doc.plots() {
        for region in regions() {
            if let Some(mesh) = plot_mesh(plot, region) {
                assert_finite(&mesh, plot.text());
            }
        }
    }
    let plots: Vec<&Plot> = doc.plots().map(|(_, p)| p).collect();
    for plane in Plane::ALL {
        for (point, step) in [((0.5, 0.25), 0.01), ((1e300, -1e300), 1e290), ((0.0, 0.0), 1e-300)] {
            let lines = readout(plots.iter().copied(), plane, point, step);
            assert!(!lines.is_empty());
        }
    }
}

#[test]
fn hostile_commands_never_crash_and_what_they_make_can_be_drawn() {
    let long_sum = vec!["x"; 99].join("+");
    let commands: Vec<String> = [
        "",
        "   ",
        "\t",
        "\0",
        "plot",
        "plot   ",
        "remove",
        "remove contour",
        "remove lorenz",
        "add",
        "add lorenz lorenz",
        "show",
        "view",
        "view 2d 3d",
        "view XY",
        "view ZY",
        "range",
        "range x",
        "range x 1",
        "range x 1 2 3",
        "range x 0 1e-300",
        "range x -1e308 1e308",
        "range x 1e308 1.7e308",
        "range x 5 5",
        "range x nan 1",
        "range x 1000000 1000000.0001",
        "range auto",
        "view 3d",
        "y = θ",
        "y = 😀",
        "y = x²",
        "Y = x",
        "y = 1e400",
        "show 1e400",
        "show 1/0",
        "show 0/0",
        "show (-8)^(1/3)",
        "y = 1e300*x",
        "y = 1e38*x",
        "z = 1e30*x*y",
        "contour z = 1e300*x*y",
        "y = exp(x^2)",
        "y = tan(x)",
        "y = 1/x",
        "y = sqrt(-1)",
        "z = 0",
        "contour z = 5",
        "contour z = x*y every 1e-300",
        "contour z = x*y every 0",
        "contour z = x*y every -1",
        "contour z = x*y every nan",
        "contour z = x*y every inf",
        "contour x*y every 1e300",
        "y = integrate(integrate(integrate(a*b*c*x, a, 0, 1), b, 0, 1), c, 0, 1)",
        "z = integrate(integrate(s*t*x*y, s, 0, 1), t, 0, 1)",
        "show integrate(integrate(integrate(integrate(a, a, 0, 1), b, 0, 1), c, 0, 1), d, 0, 1)",
        "show diff(diff(diff(diff(diff(diff(diff(diff(diff(diff(x^x*sin(x)))))))))))",
        &long_sum,
        &"x+".repeat(5_000),
        &"(".repeat(20_000),
        // special functions
        "y = gamma(x)",
        "y = gamma(1e300*x)",
        "y = polygamma(50, x)",
        "y = polygamma(x, x)",
        "show diff(diff(diff(diff(gamma(x)))))",
        "show polygamma(1e9, 1)",
        "show gamma(-1e300)",
        "y = erf(1e300*x)",
        "y = erfc(-x)",
        "y = beta(x, -x)",
        "y = beta(1e300*x, x)",
        "show beta(-1e300, 0.5)",
        "show diff(diff(diff(beta(x, x))))",
        "y = besselJ(1000, x)",
        "y = besselJ(x, x)",
        "y = besselJ(2, 1e300*x)",
        "show besselJ(1e9, 1)",
        "show diff(diff(diff(besselJ(1000, x))))",
        "show 170!",
        "show 171!",
        "y = x!!",
        "y = x!",
        "show diff(diff(diff(x!)))",
        &format!("y = {}x{}", "(".repeat(150), ")!".repeat(150)),
        &format!("y = {}x{}", "(".repeat(5_000), ")!".repeat(5_000)),
        // tangent lines and planes
        "tangent z = x^2 + y^2 at (1e300, 1)",
        "tangent z = x^2 + y^2 at (1e154, 1e154)",
        "tangent z = y/x at (0, 1)",
        "tangent z = x*y at (1, 2) at (3, 4)",
        "tangent z = x*y at ()",
        "tangent z = integrate(integrate(s*t*x*y, s, 0, 1), t, 0, 1) at (1, 1)",
        "y = tangent(tangent(x^2, 1)^2, 2)",
        "show tangent(x^x, 1e-300)",
        &format!("y = {}x{}", "tangent(".repeat(150), ", 1)".repeat(150)),
        // parametric curves
        "(cos(t), sin(t), t/4)",
        "(t, tan(t)) for t from -1e300 to 1e300",
        "(1e300*t, t) for t from 0 to 1",
        "(t, t) for t from 0 to 1e400",
        "(t, t) for t from 1e308 to 1.7e308",
        "(sqrt(-1), sqrt(-1), sqrt(-1))",
        "(t, integrate(integrate(integrate(a*b*c*t, a, 0, 1), b, 0, 1), c, 0, 1))",
        &format!("({})", vec!["t"; 5_000].join(",")),
        &format!("{}t, t{}", "(".repeat(5_000), ")".repeat(5_000)),
        &format!("(t, {}t{})", "(".repeat(150), ")".repeat(150)),
        "undo",
        "undo",
        "redo",
        "redo",
        "redo",
        "clear",
        "undo",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();

    let mut session = Session::new();
    for command in commands {
        let doc = on_small_stack(60, move || {
            session.run_command(&command);
            draw_everything(session.doc());
            session
        });
        session = doc;
    }
    assert!(session.log().len() <= MAX_LOG);
}

#[test]
fn hundreds_of_plots_then_undo_them_all() {
    on_small_stack(60, || {
        let mut session = Session::new();
        for i in 0..300 {
            session.run_command(&format!("y = x + {i}"));
        }
        assert_eq!(session.doc().plots().count(), 300);
        while session.can_undo() {
            session.undo();
        }
        assert_eq!(session.doc().plots().count(), 300 - document::MAX_HISTORY);
        assert!(session.log().len() <= MAX_LOG);
    });
}

#[test]
fn plots_too_slow_to_draw_are_refused_with_a_reason() {
    let mut session = Session::new();
    // sin(a²bcxy) has no elementary antiderivative in a, so all three stay numeric (C3; since
    // round 20, √a·b·c·x·y would be exact too, x*y/6: √a is defined on [0, 1])
    session.run_command("z = integrate(integrate(integrate(sin(a^2*b*c*x*y), a, 0, 1), b, 0, 1), c, 0, 1)");
    assert_eq!(session.doc().plots().count(), 0);
    assert!(session.log().last().unwrap().text.contains("too slow to draw"));
    // the same expression as a single value is fine
    session.run_command("show integrate(integrate(integrate(a*b*c, a, 0, 1), b, 0, 1), c, 0, 1)");
    assert!(
        session.log().last().unwrap().text.ends_with("= 0.125"),
        "{}",
        session.log().last().unwrap().text
    );
}

#[test]
fn ranges_that_would_draw_garbage_are_refused() {
    let mut session = Session::new();
    session.run_command("view xy");
    for (command, reason) in [
        ("range x -1e308 1e308", "too wide"),
        ("range x 1000000 1000000.0001", "too narrow"),
        ("range x 0 1e-300", "too narrow"),
        ("range x -1e300 1e300", "too wide"),
    ] {
        session.run_command(command);
        assert!(session.log().last().unwrap().text.contains(reason), "{command}");
    }
    assert_eq!(session.doc().view().range_of(mathcore::Axis::X), None);
    session.run_command("range x 0 0.001"); // narrow, but near 0: fine
    assert!(session.doc().view().range_of(mathcore::Axis::X).is_some());
}

#[test]
fn grids_stay_small_for_any_ranges() {
    let ranges = [
        ((-1e6, 1e6), (0.0, 1e-3)),
        ((0.0, 1e-300), (0.0, 1e-300)),
        ((-1e300, 1e300), (0.0, 1.0)),
        ((1e15, 1e15 + 1.0), (-1.0, 1.0)),
        ((-1e-9, 1e-9), (-1e9, 1e9)),
        ((0.0, 1.0), (0.0, 1.0)),
    ];
    for (h, v) in ranges {
        let mesh = on_small_stack(60, move || grid_mesh(Plane::Xy, h, v, (600.0, 600.0)));
        let most = 2 * 2 * (MAX_GRID_LINES + 3); // two axes, two vertices per line
        assert!(mesh.vertex_count() <= most, "{h:?} × {v:?}: {} vertices", mesh.vertex_count());
        assert!(mesh.labels.len() <= most, "{h:?} × {v:?}: {} labels", mesh.labels.len());
        assert_finite(&mesh, &format!("grid {h:?} × {v:?}"));
    }
}

#[test]
fn values_beyond_f32_are_left_out_not_sent_as_infinity() {
    let plot = |text: &str| Plot::graph(parse_equation(text).unwrap(), [1.0; 3]).unwrap();
    // 1e300*x is finite as f64 but not as f32: nothing of it can be drawn
    assert_eq!(plot_mesh(&plot("y = 1e300*x"), Region::ThreeD(DEFAULT_BOUNDS)), None);
    // 1e37*x fits until |x| gets large: the part that fits is drawn
    let Some(mesh) = plot_mesh(&plot("y = 1e37*x"), Region::ThreeD(DEFAULT_BOUNDS)) else {
        panic!("partly drawable")
    };
    assert_finite(&mesh, "1e37*x");
    // 1e300*x*y spans ±1e302, but its levels are picked inside the box's height (±10): every
    // vertex is finite and within the walls
    let contour = Plot::new(
        parse_equation("z = 1e300*x*y").unwrap(),
        [1.0; 3],
        PlotKind::Contour { interval: None, bold: None },
    );
    let Some(Mesh { shape: Shape::Lines(vertices), .. }) =
        plot_mesh(&contour.unwrap(), Region::ThreeD(DEFAULT_BOUNDS))
    else {
        panic!("levels inside the box are drawn")
    };
    assert!(vertices.iter().all(|v| v.position[2].abs() < 10.0 && v.position.iter().all(|c| c.is_finite())));
}

#[test]
fn cameras_at_extremes_dont_panic() {
    let flat =
        Camera2D::new(Plane::Xy).fitted((0.0, 1e-300), (0.0, 1e-300)).zoomed(0.0).panned(1e9, -1e9, 1.0, 1.0);
    let _ = (flat.view_matrix(), flat.projection_matrix(0.0, 0.0, None), flat.visible_ranges(1.0, 0.0));
    let orbit = Camera3D::default().orbited(1e12, -1e12).zoomed(1e300).moved(1e300, -1e300);
    let _ = (orbit.view_matrix(), orbit.projection_matrix(1.0, 0.0), orbit.position());
    assert!((-89.0..=89.0).contains(&orbit.pitch) && (0.0..360.0).contains(&orbit.yaw));
}

#[test]
fn odes_draw_everywhere_and_slow_fields_are_refused() {
    // Step 5b–5d: solutions and fields at every hostile range, on the small stack
    let file = "x' = y, y' = -x\n    from (1, 0)\n    arrows\n    arrows normed\n    slopes\n\
                y' = 1/x + exp(y)\n    from (1, 0)\n    slopes\n    arrows\n\
                x' = 1e300*y, y' = -1e300*x\n    arrows\n    slopes\n    from (1e300, 0) step 1e-3\n\
                y'' = -y\n    from (0, 1, 0)\n\
                y'' = -sin(y) - 1e300*y'\n    from (0, 2, 0) phase\n    arrows normed phase\n    slopes phase\n\
                x' = y, y' = z, z' = -x\n    from (1, 0, 0)\n";
    let doc = on_small_stack(60, move || {
        let doc = document::load_script(&Document::default(), file).doc;
        draw_everything(&doc);
        doc
    });
    assert!(doc.plots().count() >= 15, "{} plots", doc.plots().count());
    // a field whose rates are too slow to evaluate on its grid
    let slow = "integrate(integrate(integrate(sin(a^2*b*c*x*y), a, 0, 1), b, 0, 1), c, 0, 1)";
    let file = format!("x' = {slow}, y' = 1\n    arrows\n");
    let doc = on_small_stack(60, move || document::load_script(&Document::default(), &file).doc);
    let items: Vec<_> = doc.entries().iter().filter_map(|e| doc.reading_of(e.id)).map(|r| &r.item).collect();
    assert!(
        items.iter().any(|item| matches!(item, document::reading::Item::Error(e) if e.contains("too slow"))),
        "{items:?}"
    );
}

/// `critical points` under hostile surfaces: huge, NaN-heavy, wild; drawn in every region,
/// whatever reaches the GPU is finite, and the search is bounded.
#[test]
fn critical_points_of_hostile_surfaces_draw_finite_dots() {
    let file = "z = 1e300*x^2 + 1e300*y^2\n    critical points\nz = x^2/0 + y\n    critical points\nz = sqrt(x) + sqrt(y)\n    critical points\nz = tan(x*100)*tan(y*100)\n    critical points\nz = abs(x) + abs(y)\n    critical points\nz = 1/(x^2 + y^2)\n    critical points\nz = sin(x)*sin(y)\n    critical points\nz = gamma(x)*gamma(y)\n    critical points\n";
    let doc = on_small_stack(120, move || {
        let doc = document::load_script(&Document::default(), file).doc;
        draw_everything(&doc);
        doc
    });
    assert!(doc.plots().filter(|(_, p)| p.kind() == PlotKind::Critical).count() >= 6);
}

/// Crossing the deepest and most repetitive curves: the walked curve is copied into the other,
/// which is refused past a size and a depth, and coinciding curves give no flood of marks.
#[test]
fn crossings_of_hostile_curves_are_bounded() {
    on_small_stack(120, || {
        let deep = |v: &str| format!("{}{v}{}", "sin(".repeat(90), ")".repeat(90));
        let wide = |v: &str| vec![v; 400].join("+");
        let lines = [
            format!("y = {}", deep("x")),
            format!("x = {}", deep("y")),
            format!("y = {}", wide("x")),
            format!("x = {}", wide("y")),
            format!("({}, {})", deep("t"), wide("t")),
            "(cos(500t), sin(499t))".to_string(),
            "(cos(499t), sin(500t))".to_string(),
            "y = sin(1/x)".to_string(),
        ];
        let doc = lines
            .iter()
            .fold(Document::default(), |doc, line| document::actions::add_plot(&doc, line, None).doc);
        let plots: Vec<Plot> = doc.plots().map(|(_, p)| p.clone()).collect();
        assert!(plots.len() >= 5, "{} drawn", plots.len());
        for (i, target) in plots.iter().enumerate() {
            let others = plots.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, p)| p);
            let marks = focus_marks(target, others, Plane::Xy, (-10.0, 10.0), (-6.0, 6.0));
            assert!(marks.len() <= (3 + MAX_CROSSING_CURVES) * MAX_MARKS_PER_KIND * 2, "{}", marks.len());
        }
    });
}

/// Bifurcation diagrams (maps.md) at their most: the most dots, values past `f32`, a deep
/// rule, and runs that all end at once. Every dot the GPU gets is finite, and at most
/// `MAX_DIAGRAM_DOTS`.
#[test]
fn hostile_diagrams_are_bounded_and_finite() {
    on_small_stack(300, || {
        let deep = format!("x -> {}x*r{}", "sin(".repeat(90), ")".repeat(90));
        let mut drawn = 0;
        for (rows, from) in [
            (vec!["r = grid(2.5, 4, 1000)", "x -> r*x*(1 - x)"], "from 0.5 steps 999"),
            (vec!["r = grid(1, 10^30, 100)", "x -> r*x"], "from 1 steps 100"),
            (vec!["r = grid(0, 1, 50)", deep.as_str()], "from 0.5 steps 100"),
            (vec!["r = grid(0, 1, 1000000)", "x -> r/x"], "from 0 steps 1"),
        ] {
            let text = format!("{}\n    {from}\n", rows.join("\n"));
            let doc = document::load_script(&Document::default(), &text).doc;
            for (_, plot) in doc.plots() {
                for region in [Region::ThreeD(DEFAULT_BOUNDS), regions()[1]] {
                    if let Some(mesh) = plot_mesh(plot, region) {
                        drawn += 1;
                        assert_finite(&mesh, from);
                        assert!(mesh.vertex_count() as u64 <= mathcore::MAX_DIAGRAM_DOTS);
                    }
                }
            }
        }
        // all but the last, which has too many dots, in both regions
        assert_eq!(drawn, 6);
    });
}

#[test]
fn names_among_thousands_of_dots_are_placed_quickly() {
    on_small_stack(30, || {
        let labels: Vec<render::Label> = (0..20_000)
            .map(|i| {
                let at = [f64::from(i % 200) * 3.0, f64::from(i / 200) * 5.0, 0.0];
                let place = if i % 10 == 0 { render::Place::AboveLeft } else { render::Place::Dot };
                render::Label { text: "stable spiral".to_string(), anchor: at, color: [1.0; 3], place }
            })
            .collect();
        let all: Vec<&render::Label> = labels.iter().collect();
        let corners = render::label_corners(&all, |a| Some((a[0], a[1])), |_| 91.0, (600.0, 500.0));
        assert_eq!(corners.len(), labels.len());
        assert!(corners.iter().any(Option::is_none), "a crowd this thick drops some");
    });
}

#[test]
fn a_modulus_surface_of_a_wild_value_is_bounded() {
    on_small_stack(60, || {
        // crossing the ceiling and the floor everywhere, no values at some points, and a
        // formula as deep as the parser takes
        let deep = format!("{}c{}", "exp(".repeat(150), ")".repeat(150));
        for value in ["exp(100/c)", "c^1000000", "1/c - 1/c", "exp(exp(exp(c)))", &deep] {
            let file = format!("c = grid(-2 - 2i, 2 + 2i, 1000)\nw = {value}\n    plot colormap\n");
            let doc = document::load_script(&Document::default(), &file).doc;
            for (_, plot) in doc.plots() {
                let region = Region::ThreeD([(-10.0, 10.0), (-10.0, 10.0), (0.5, 1.5)]);
                if let Some(mesh) = plot_mesh(plot, region) {
                    assert_finite(&mesh, value);
                    // two triangles a cell, each cut into at most three by the two planes
                    assert!(mesh.vertex_count() <= 99 * 99 * 2 * 9, "{value}: {}", mesh.vertex_count());
                }
            }
        }
    });
}

#[test]
fn reading_under_the_cursor_of_a_wild_modulus_surface_is_bounded() {
    on_small_stack(60, || {
        let deep = format!("{}c{}", "exp(".repeat(150), ")".repeat(150));
        // a value too slow to read at the cursor, a grid of 4 points that draws it anyway
        let long = vec!["sin(c)"; 120].join(" + ");
        for (value, points) in [("exp(100/c)", 1000), ("1/c - 1/c", 1000), (&*deep, 1000), (&*long, 2)] {
            let file = format!("c = grid(-2 - 2i, 2 + 2i, {points})\nw = {value}\n    plot colormap\n");
            let doc = document::load_script(&Document::default(), &file).doc;
            let plan = render::frame(&doc, render::Camera::ThreeD(Camera3D::default()), 800.0, 600.0);
            for x in 0..20 {
                let screen = (200.0 + 20.0 * f64::from(x), 300.0);
                if let Some(point) = render::picking::value_under(doc.visible_plots(), &plan, screen) {
                    assert!(point.on[0].is_finite() && point.on[1].is_finite(), "{value}");
                }
            }
        }
    });
}
