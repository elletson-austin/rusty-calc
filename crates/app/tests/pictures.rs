//! A map run over a grid on the GPU (docs/design/maps.md; gpu-compute.md, G5 and rule 2): its
//! counts against a loop in f64, its complex helpers against f64, when it restarts and stops,
//! and its picture on screen. The pictures are made here by hand, since no line makes one yet.
//!
//! These need a GPU, so they only run when asked:
//!     cargo test -p rusty-calc --test pictures -- --ignored

mod common;

use common::type_command;
use document::{Document, LORENZ_SYSTEM, ObjectId, Preset};
use eframe::egui;
use eframe::egui_wgpu::RenderState;
use egui_kittest::Harness;
use mathcore::{Condition, Expr, parse, wgsl_map};
use render::pictures::{Picture, Start, count_color};
use rusty_calc::CalcApp;
use rusty_calc::viewport::run_picture_on_gpu;

/// An id for a picture made by hand: a line's, though any does.
fn some_id(n: usize) -> ObjectId {
    let _ = LORENZ_SYSTEM; // the preset's lines are only there to have ids
    let doc = document::actions::add_preset(&Document::default(), Preset::Lorenz).doc;
    doc.entries()[n].id
}

/// The app's own GPU device, through the test harness.
fn harness(scale: f32) -> (Harness<'static, CalcApp>, RenderState) {
    let mut state = None;
    let harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .with_pixels_per_point(scale)
        .with_max_steps(200) // a picture takes a few frames to finish
        .wgpu_setup(common::shared_gpu())
        .build_eframe(|cc| {
            state = cc.wgpu_render_state.clone();
            CalcApp::new(cc)
        });
    (harness, state.expect("the harness has a GPU"))
}

fn text(map: &str, condition: &str, point: &str, constants: &[&str]) -> String {
    let conditions: Vec<Condition> = if condition.is_empty() {
        Vec::new()
    } else {
        let Expr::Guarded(_, conditions) = parse(&format!("z {{{condition}}}")).unwrap() else {
            panic!("{condition} isn't a condition");
        };
        conditions
    };
    wgsl_map(&parse(map).unwrap(), &conditions, "z", point, constants).unwrap()
}

/// z² + c over the grid of c, from 0.
fn mandelbrot(lo: [f64; 2], hi: [f64; 2], across: u32, up: u32, steps: u32) -> Picture {
    let map = text("z^2 + c", "abs(z) <= 2", "c", &[]);
    Picture {
        id: some_id(0),
        map,
        constants: vec![],
        lo,
        hi,
        across,
        up,
        start: Start::Fixed([0.0; 2]),
        steps,
    }
}

/// z² + c from each point of the grid.
fn julia(c: [f64; 2], lo: [f64; 2], hi: [f64; 2], across: u32, up: u32, steps: u32) -> Picture {
    let map = text("z^2 + c", "abs(z) <= 2", "p", &["c"]);
    Picture { id: some_id(1), map, constants: vec![c], lo, hi, across, up, start: Start::Point, steps }
}

/// The reference, in f64: (steps taken while |z| ≤ 2, whether it left).
fn count(mut z: [f64; 2], c: [f64; 2], steps: u32) -> (u32, bool) {
    for k in 0..=steps {
        if z[0].hypot(z[1]) > 2.0 || !z[0].is_finite() || !z[1].is_finite() {
            return (k, true);
        }
        if k < steps {
            z = [z[0] * z[0] - z[1] * z[1] + c[0], 2.0 * z[0] * z[1] + c[1]];
        }
    }
    (steps, false)
}

/// What f64 says of the point (i, j) of `picture`.
fn reference(picture: &Picture, i: u32, j: u32) -> (u32, bool) {
    let p = picture.point(i, j);
    match picture.start {
        Start::Fixed(z) => count(z, p, picture.steps),
        Start::Point => count(p, picture.constants[0], picture.steps),
    }
}

/// The GPU's counts against f64: every count up to 20 equal, 99% of all of them.
fn counts_agree(state: &RenderState, picture: &Picture) {
    let cells = run_picture_on_gpu(state, picture);
    let mut same = 0;
    let mut early = 0;
    for j in 0..picture.up {
        for i in 0..picture.across {
            let [_, _, gpu_count, left] = cells[(j * picture.across + i) as usize];
            let gpu = (gpu_count as u32, left != 0.0);
            let cpu = reference(picture, i, j);
            if gpu == cpu {
                same += 1;
            } else if (cpu.1 && cpu.0 <= 20) || (gpu.1 && gpu.0 <= 20) {
                early += 1;
            }
        }
    }
    let all = picture.across * picture.up;
    assert_eq!(early, 0, "counts up to 20 differ");
    assert!(f64::from(same) >= 0.99 * f64::from(all), "{same} of {all}");
}

#[test]
#[ignore = "needs a GPU"]
fn the_mandelbrot_counts_are_f64s() {
    let (_harness, state) = harness(1.0);
    counts_agree(&state, &mandelbrot([-2.0, -1.5], [1.0, 1.5], 600, 600, 200));
}

#[test]
#[ignore = "needs a GPU"]
fn a_julia_sets_counts_are_f64s() {
    let (_harness, state) = harness(1.0);
    counts_agree(&state, &julia([-0.8, 0.156], [-1.6, -1.0], [1.6, 1.0], 600, 376, 200));
}

#[test]
#[ignore = "needs a GPU"]
fn a_run_of_no_steps_tests_the_start() {
    let (_harness, state) = harness(1.0);
    let cells = run_picture_on_gpu(&state, &julia([0.0; 2], [0.0, 0.0], [3.0, 0.0], 4, 1, 0));
    let found: Vec<(f32, f32)> = cells.iter().map(|c| (c[2], c[3])).collect();
    assert_eq!(found, [(0.0, 0.0), (0.0, 0.0), (0.0, 0.0), (0.0, 1.0)]);
}

// ---- the complex helpers ------------------------------------------------------------------

type C = [f64; 2];

fn mul(a: C, b: C) -> C {
    [a[0] * b[0] - a[1] * b[1], a[0] * b[1] + a[1] * b[0]]
}
fn div(a: C, b: C) -> C {
    let n = b[0] * b[0] + b[1] * b[1];
    if n == 0.0 {
        return [f64::NAN; 2];
    }
    [(a[0] * b[0] + a[1] * b[1]) / n, (a[1] * b[0] - a[0] * b[1]) / n]
}
fn exp(z: C) -> C {
    [z[0].exp() * z[1].cos(), z[0].exp() * z[1].sin()]
}
fn ln(z: C) -> C {
    // a zero imaginary part is the upper side of the cut, whichever its sign
    let im = if z[1] == 0.0 { 0.0 } else { z[1] };
    [z[0].hypot(z[1]).ln(), im.atan2(z[0])]
}
fn sin(z: C) -> C {
    [z[0].sin() * z[1].cosh(), z[0].cos() * z[1].sinh()]
}
fn cos(z: C) -> C {
    [z[0].cos() * z[1].cosh(), -z[0].sin() * z[1].sinh()]
}
fn sinh(z: C) -> C {
    [z[0].sinh() * z[1].cos(), z[0].cosh() * z[1].sin()]
}
fn cosh(z: C) -> C {
    [z[0].cosh() * z[1].cos(), z[0].sinh() * z[1].sin()]
}

/// The points the helpers are tried on: a lattice holding 0, both axes (the branch cuts) and
/// ±1, ±i.
fn lattice() -> Picture {
    Picture {
        id: some_id(2),
        map: String::new(),
        constants: vec![],
        lo: [-3.0, -3.0],
        hi: [3.0, 3.0],
        across: 13,
        up: 13,
        start: Start::Point,
        steps: 1,
    }
}

/// `map` applied once to each point of `points`, with the constant k.
fn apply(state: &RenderState, map: &str, k: C, points: &Picture) -> Vec<(C, C)> {
    let picture = Picture { map: text(map, "", "p", &["k"]), constants: vec![k], ..points.clone() };
    let cells = run_picture_on_gpu(state, &picture);
    let mut pairs = Vec::new();
    for j in 0..picture.up {
        for i in 0..picture.across {
            let cell = cells[(j * picture.across + i) as usize];
            pairs.push((picture.point(i, j), [f64::from(cell[0]), f64::from(cell[1])]));
        }
    }
    pairs
}

fn close(a: C, b: C, tolerance: f64) -> bool {
    let size = b[0].hypot(b[1]).max(1.0);
    (a[0] - b[0]).hypot(a[1] - b[1]) <= tolerance * size
}

#[test]
#[ignore = "needs a GPU"]
fn the_complex_helpers_agree_with_f64() {
    let (_harness, state) = harness(1.0);
    let points = lattice();
    let one: C = [1.0, 0.0];
    type Reference = fn(C) -> C;
    let forward: &[(&str, Reference)] = &[
        ("sin(z)", sin),
        ("cos(z)", cos),
        ("tan(z)", |z| div(sin(z), cos(z))),
        ("sinh(z)", sinh),
        ("cosh(z)", cosh),
        ("tanh(z)", |z| div(sinh(z), cosh(z))),
        ("sec(z)", |z| div([1.0, 0.0], cos(z))),
        ("csc(z)", |z| div([1.0, 0.0], sin(z))),
        ("cot(z)", |z| div(cos(z), sin(z))),
        ("sech(z)", |z| div([1.0, 0.0], cosh(z))),
        ("csch(z)", |z| div([1.0, 0.0], sinh(z))),
        ("coth(z)", |z| div(cosh(z), sinh(z))),
        ("exp(z)", exp),
        ("ln(z)", ln),
        ("sqrt(z)", |z| if z == [0.0; 2] { z } else { exp(mul([0.5, 0.0], ln(z))) }),
        ("abs(z)", |z| [z[0].hypot(z[1]), 0.0]),
        ("cbrt(z)", |z| if z[1] == 0.0 { [z[0].cbrt(), 0.0] } else { exp(mul([1.0 / 3.0, 0.0], ln(z))) }),
        ("z^2.5", |z| if z == [0.0; 2] { z } else { exp(mul([2.5, 0.0], ln(z))) }),
        ("z^3", |z| mul(z, mul(z, z))),
        ("z^7", |z| mul(mul(mul(z, mul(z, z)), mul(z, mul(z, z))), z)),
        ("z^(-2)", |z| div([1.0, 0.0], mul(z, z))),
        ("1/z", |z| div([1.0, 0.0], z)),
        ("z^k", |z| if z == [0.0; 2] { z } else { exp(mul([0.5, 1.0], ln(z))) }),
        ("2^z", |z| exp(mul(z, [std::f64::consts::LN_2, 0.0]))),
    ];
    for (map, f) in forward {
        let k = if *map == "z^k" { [0.5, 1.0] } else { one };
        for (z, got) in apply(&state, map, k, &points) {
            let want = f(z);
            if want.iter().any(|v| !v.is_finite() || v.abs() > 1e6) {
                // a pole or ln 0: nothing finite, or (rounding beside a pole) huge
                assert!(got.iter().any(|v| !v.is_finite() || v.abs() > 1e5), "{map} at {z:?}: {got:?}");
                continue;
            }
            assert!(close(got, want, 2e-4), "{map} at {z:?}: {got:?}, f64 {want:?}");
        }
    }
    // inverses: the function takes each back to z, and lands where the principal branch is
    let inverses: &[(&str, Reference)] = &[
        ("asin(z)", sin),
        ("acos(z)", cos),
        ("atan(z)", |w| div(sin(w), cos(w))),
        ("asinh(z)", sinh),
        ("acosh(z)", cosh),
        ("atanh(z)", |w| div(sinh(w), cosh(w))),
        ("asec(z)", |w| div([1.0, 0.0], cos(w))),
        ("acsc(z)", |w| div([1.0, 0.0], sin(w))),
        ("acot(z)", |w| div(cos(w), sin(w))),
        ("asech(z)", |w| div([1.0, 0.0], cosh(w))),
        ("acsch(z)", |w| div([1.0, 0.0], sinh(w))),
        ("acoth(z)", |w| div(cosh(w), sinh(w))),
    ];
    for (map, back) in inverses {
        for (z, w) in apply(&state, map, one, &points) {
            if w.iter().any(|v| !v.is_finite()) {
                // only where there's no value: atan ±i, atanh ±1, asec 0, …
                let singular = [[0.0, 0.0], [0.0, 1.0], [0.0, -1.0], [1.0, 0.0], [-1.0, 0.0]];
                assert!(singular.contains(&z), "{map} at {z:?}: {w:?}");
                continue;
            }
            // acot 0 is π/2, and cot there is 0 only to the rounding of π/2
            assert!(close(back(w), z, 1e-3), "{map} at {z:?}: {w:?} goes back to {:?}", back(w));
            let half_pi = std::f64::consts::FRAC_PI_2 + 1e-5;
            match *map {
                "asin(z)" | "atan(z)" => assert!(w[0].abs() <= half_pi, "{map} at {z:?}: {w:?}"),
                "acos(z)" => assert!((-1e-5..=2.0 * half_pi).contains(&w[0]), "{map} at {z:?}: {w:?}"),
                "acosh(z)" => assert!(w[0] >= -1e-5, "{map} at {z:?}: {w:?}"),
                _ => {}
            }
        }
    }
}

#[test]
#[ignore = "needs a GPU"]
fn the_branch_cuts_zero_infinity_and_nan() {
    let (_harness, state) = harness(1.0);
    let one_point = Picture { across: 1, up: 1, lo: [0.0; 2], hi: [0.0; 2], ..lattice() };
    let at = |map: &str, k: C| apply(&state, map, k, &one_point)[0].1;
    let pi = std::f64::consts::PI;
    let holds = |map: &str, k: C, want: C| {
        let got = at(map, k);
        assert!(close(got, want, 1e-5), "{map} with k = {k:?}: {got:?}, not {want:?}");
    };
    let nan = |map: &str, k: C| {
        let got = at(map, k);
        assert!(got.iter().any(|v| v.is_nan()), "{map} with k = {k:?}: {got:?} is a value");
    };
    // the cuts, from above
    holds("sqrt(k)", [-4.0, 0.0], [0.0, 2.0]);
    holds("sqrt(k)", [-4.0, -0.0], [0.0, 2.0]);
    holds("sqrt(-4 + z)", [0.0; 2], [0.0, 2.0]);
    holds("ln(k)", [-1.0, 0.0], [0.0, pi]);
    holds("ln(k)", [-1.0, -1e-6], [0.0, -pi]);
    holds("cbrt(k)", [-8.0, 0.0], [-2.0, 0.0]);
    holds("k^(1/3)", [-8.0, 0.0], [1.0, 3f64.sqrt()]);
    // real arguments in a real function's domain give real values
    holds("asin(k)", [1.0, 0.0], [pi / 2.0, 0.0]);
    assert_eq!(at("acos(k)", [0.5, 0.0])[1], 0.0);
    assert_eq!(at("k^2.5", [4.0, 0.0]), [32.0, 0.0]);
    assert_eq!(at("floor(k)", [2.5, 0.0]), [2.0, 0.0]);
    assert_eq!(at("min(k, 1)", [2.5, 0.0]), [1.0, 0.0]);
    // 0
    holds("k^0", [0.0; 2], [1.0, 0.0]);
    holds("k^0.5", [0.0; 2], [0.0, 0.0]);
    holds("sqrt(k)", [0.0; 2], [0.0, 0.0]);
    nan("1/k", [0.0; 2]);
    nan("k^(-1)", [0.0; 2]);
    nan("k^(0 - 0.5)", [0.0; 2]);
    let log = at("ln(k)", [0.0; 2]);
    assert!(log[0].is_infinite() && log[0] < 0.0, "{log:?}");
    // what needs a real number
    for map in ["floor(k)", "ceil(k)", "sign(k)", "min(k, 1)", "max(1, k)"] {
        nan(map, [1.0, 1.0]);
    }
    // no value in, none out; an infinity doesn't become a finite value
    for map in
        ["sin(k)", "exp(k)", "ln(k)", "sqrt(k)", "abs(k)", "k*2", "1/k", "atan(k)", "k^2.5", "floor(k)"]
    {
        nan(map, [f64::NAN, 0.0]);
    }
    assert!(at("abs(k)", [f64::INFINITY, 0.0])[0].is_infinite());
    assert!(at("exp(k)", [1000.0, 0.0])[0].is_infinite());
    holds("1/k", [1e30, 1e30], [5e-31, -5e-31]);
    holds("abs(k)/10^30", [3e30, 4e30], [5.0, 0.0]);
}

#[test]
#[ignore = "needs a GPU"]
fn conditions_on_values_that_arent_real_are_false() {
    let (_harness, state) = harness(1.0);
    for (condition, left) in [("z <= 2", 1.0), ("abs(z) <= 2", 0.0), ("z != 0", 0.0)] {
        let map = text("z", condition, "p", &[]);
        let picture =
            Picture { map, ..Picture { across: 1, up: 1, lo: [1.0, 1.0], hi: [1.0, 1.0], ..lattice() } };
        let cells = run_picture_on_gpu(&state, &picture);
        assert_eq!(cells[0][3], left, "{condition}");
    }
}

// ---- in the app ---------------------------------------------------------------------------

fn run_frames(harness: &mut Harness<'static, CalcApp>) -> u64 {
    harness.run()
}

#[test]
#[ignore = "needs a GPU"]
fn a_run_stops_and_a_changed_constant_builds_nothing() {
    let (mut harness, _state) = harness(1.0);
    type_command(&mut harness, "view xy");
    let built = |h: &Harness<'static, CalcApp>| h.state().viewport.picture_pipelines_built();
    let first = julia([-0.8, 0.156], [-1.6, -1.0], [1.6, 1.0], 320, 200, 400);
    harness.state_mut().viewport.hand_pictures(vec![first.clone()]);
    // `run` returns only when nothing asks for another frame: the run is over
    let frames = run_frames(&mut harness);
    assert!(frames >= 401 / 32, "{frames} frames for 401 rounds");
    assert_eq!(built(&harness), 1);
    let before = harness.render().unwrap();
    assert_eq!(run_frames(&mut harness), 1, "a finished run asks for no frame");

    // a slider's drag: the same text, new constants: run again, no new shader
    let moved = julia([-0.4, 0.6], [-1.6, -1.0], [1.6, 1.0], 320, 200, 400);
    harness.state_mut().viewport.hand_pictures(vec![moved.clone()]);
    assert!(run_frames(&mut harness) >= 401 / 32);
    assert_eq!(built(&harness), 1);
    assert!(before.as_raw() != harness.render().unwrap().as_raw(), "another picture");

    // a new size: new buffers, the same shader; a new map: a new one
    let smaller = julia([-0.4, 0.6], [-1.6, -1.0], [1.6, 1.0], 160, 100, 400);
    harness.state_mut().viewport.hand_pictures(vec![smaller.clone()]);
    run_frames(&mut harness);
    assert_eq!(built(&harness), 1);
    let cubed = Picture { map: text("z^3 + c", "abs(z) <= 2", "p", &["c"]), ..smaller };
    harness.state_mut().viewport.hand_pictures(vec![cubed]);
    run_frames(&mut harness);
    assert_eq!(built(&harness), 2);

    // not in another view
    type_command(&mut harness, "view xz");
    harness.state_mut().viewport.hand_pictures(vec![first]);
    assert_eq!(run_frames(&mut harness), 1);
}

/// The pixels of the window where the picture's points are, against what f64 counts there.
fn on_screen(picture: &Picture, name: &str, scale: f32) {
    let (mut harness, _state) = harness(scale);
    type_command(&mut harness, "view xy");
    type_command(&mut harness, "range x -2.5 2");
    type_command(&mut harness, "range y -1.5 2");
    harness.state_mut().viewport.hand_pictures(vec![picture.clone()]);
    harness.run();
    let image = harness.render().expect("rendering needs a GPU");
    let folder = format!("{}/tests/output", env!("CARGO_MANIFEST_DIR"));
    std::fs::create_dir_all(&folder).expect("tests/output can be made");
    image.save(format!("{folder}/{name}_{scale}x.png")).expect("tests/output is writable");

    let rect = harness.state().viewport.rect().expect("drawn");
    let plan = render::frame(
        harness.state().session.doc(),
        harness.state().viewport.camera(),
        f64::from(rect.width()),
        f64::from(rect.height()),
    );
    let (mut tried, mut matched, mut inside) = (0, 0, 0);
    let around = 4;
    for j in (around..picture.up - around).step_by(11) {
        for i in (around..picture.across - around).step_by(11) {
            let here = reference(picture, i, j);
            // only well inside a band, where a pixel can't be of the next one
            let flat = [(0, around), (2 * around, around), (around, 0), (around, 2 * around)]
                .iter()
                .all(|(a, b)| reference(picture, i + a - around, j + b - around) == here);
            // and away from the grid's lines (every 0.2) and the y axis's numbers
            let [x, y] = picture.point(i, j);
            let on_a_line = |v: f64| (v - (v * 5.0).round() / 5.0).abs() < 0.025;
            if !flat || on_a_line(x) || on_a_line(y) || x.abs() < 0.2 {
                continue;
            }
            let (sx, sy) = plan.world_to_screen([x, y, 0.0]).expect("in view");
            let px = ((f64::from(rect.left()) + sx) * f64::from(scale)) as u32;
            let py = ((f64::from(rect.top()) + sy) * f64::from(scale)) as u32;
            // the legend's corner
            if sx > f64::from(rect.width()) - 220.0 && sy < 80.0 {
                continue;
            }
            let want = if here.1 { count_color(here.0, picture.steps) } else { [0.0; 3] };
            let got = image.get_pixel(px, py).0;
            tried += 1;
            inside += usize::from(!here.1);
            let ok = (0..3).all(|c| (f32::from(got[c]) - want[c] * 255.0).abs() <= 22.0);
            matched += usize::from(ok);
        }
    }
    assert!(tried > 200 && inside > 10, "{tried} points, {inside} black");
    assert!(matched * 100 >= tried * 97, "{matched} of {tried}");
}

#[test]
#[ignore = "needs a GPU"]
fn the_pictures_are_on_screen_the_right_way_up() {
    // neither rectangle is its own mirror image, up to down or left to right
    let set = mandelbrot([-2.0, -1.0], [1.0, 1.5], 600, 501, 200);
    let filled = julia([-0.123, 0.745], [-1.6, -1.0], [1.6, 1.4], 600, 451, 200); // the rabbit
    for scale in [1.0, 1.5] {
        on_screen(&set, "picture_mandelbrot", scale);
        on_screen(&filled, "picture_julia", scale);
    }
}
