//! A map run over a grid on the GPU (docs/design/maps.md; gpu-compute.md, G5 and rule 2): its
//! counts against a loop in f64, its complex helpers against f64, when it restarts and stops,
//! and its picture on screen. Most pictures are made here by hand, to try what no line writes;
//! the last counts check the ones the editor's lines make.
//!
//! These need a GPU, so they only run when asked:
//!     cargo test -p rusty-calc --test pictures -- --ignored

mod common;

use common::type_command;
use document::{Document, LORENZ_SYSTEM, ObjectId, Preset, actions};
use eframe::egui;
use eframe::egui_wgpu::RenderState;
use egui_kittest::Harness;
use mathcore::{Complex, Condition, Ending, Expr, compile_complex, parse, wgsl_map};
use render::pictures::{Paint, Picture, Start, count_color, pictures};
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
        paint: Paint::Counts,
    }
}

/// z² + c from each point of the grid.
fn julia(c: [f64; 2], lo: [f64; 2], hi: [f64; 2], across: u32, up: u32, steps: u32) -> Picture {
    let map = text("z^2 + c", "abs(z) <= 2", "p", &["c"]);
    Picture {
        id: some_id(1),
        map,
        constants: vec![c],
        lo,
        hi,
        across,
        up,
        start: Start::Point,
        steps,
        paint: Paint::Counts,
    }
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

/// Where f64 has the point (i, j) of `picture` after k steps of z² + c, and how far from there
/// f32 may be. With u = 2⁻²⁴, the rounding of one f32 `+` or `*` (WGSL rounds them correctly,
/// and may fuse a `*` into a `+`, which rounds less):
///
/// - a grid point is lo + i·d in f32: per part at most u·(|lo| + 2i|d| + |p|) off;
/// - a step carries the error so far by (2|z| + e)·e, takes the constant's own error, and
///   rounds: at most 3u(x² + y²) + u|c| in the real part and 2u|z|² + u|c| in the imaginary,
///   so under 4u(|z|² + |c|) together.
///
/// Only the f32 side's error is bounded: f64's is 2⁻²⁹ of it.
fn f32_orbit(picture: &Picture, i: u32, j: u32, k: u32) -> ([f64; 2], f64) {
    const U: f64 = 1.0 / (1u32 << 24) as f64;
    let p = picture.point(i, j);
    let d = picture.spacing();
    let part = |a: usize, n: u32| U * (picture.lo[a].abs() + 2.0 * f64::from(n) * d[a] + p[a].abs());
    let off_p = part(0, i).hypot(part(1, j));
    let (mut z, c, mut e, off_c) = match picture.start {
        Start::Fixed(z) => (z, p, 0.0, off_p),
        Start::Point => {
            let c = picture.constants[0];
            let off = c.map(|v| v - f64::from(v as f32));
            (p, c, off_p, off[0].hypot(off[1]))
        }
    };
    for _ in 0..k {
        let (r, cr) = (z[0].hypot(z[1]), c[0].hypot(c[1]));
        e = (2.0 * r + e) * e + off_c + 4.0 * U * ((r + e).powi(2) + cr + off_c);
        z = [z[0] * z[0] - z[1] * z[1] + c[0], 2.0 * z[0] * z[1] + c[1]];
    }
    (z, e)
}

/// Whether f32 may answer `|z_k| <= 2` either way: f64's |z_k| is within the orbit's error of
/// 2, or within that of the GPU's own |z| (a division, two squares, a sum, a root and a
/// product: under 32u near 2).
fn f32_cant_say(picture: &Picture, i: u32, j: u32, k: u32) -> bool {
    let (z, e) = f32_orbit(picture, i, j, k);
    (z[0].hypot(z[1]) - 2.0).abs() <= e + 32.0 / f64::from(1u32 << 24)
}

/// The GPU's counts against f64. Up to 20 steps: the value the GPU stopped at is within f32's
/// error of f64's, and the counts are equal, except where the test that tells them apart is
/// one f32 can't settle (`f32_cant_say`). Of all the counts, 99% are equal.
fn counts_agree(state: &RenderState, picture: &Picture) {
    let cells = run_picture_on_gpu(state, picture);
    let mut same = 0;
    let mut wrong = Vec::new();
    for j in 0..picture.up {
        for i in 0..picture.across {
            let [re, im, gpu_count, left] = cells[(j * picture.across + i) as usize];
            let gpu = (gpu_count as u32, left != 0.0);
            let cpu = reference(picture, i, j);
            if gpu.0 <= 20 {
                let (z, e) = f32_orbit(picture, i, j, gpu.0);
                let off = (f64::from(re) - z[0]).hypot(f64::from(im) - z[1]);
                assert!(off <= e, "({i}, {j}) step {}: {off:e} from f64, f32 allows {e:e}", gpu.0);
            }
            if gpu == cpu {
                same += 1;
                continue;
            }
            // the first test the two answer differently
            let k = gpu.0.min(cpu.0);
            if k <= 20 && !f32_cant_say(picture, i, j, k) {
                wrong.push((i, j, gpu, cpu));
            }
        }
    }
    let all = picture.across * picture.up;
    assert!(wrong.is_empty(), "counts up to 20 differ: {wrong:?}");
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
        paint: Paint::Counts,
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

/// `map` at (z, k), by mathcore's complex evaluator: the one home of what a value means.
fn evaluated(map: &str, z: C, k: C) -> C {
    let compiled = compile_complex(&parse(map).unwrap(), &["z", "k"]).unwrap();
    let complex = |v: C| Complex { re: v[0], im: v[1] };
    let value = compiled.eval(&[complex(z), complex(k)]);
    [value.re, value.im]
}

#[test]
#[ignore = "needs a GPU"]
fn the_complex_helpers_agree_with_the_evaluator() {
    let (_harness, state) = harness(1.0);
    let points = lattice(); // on the branch cuts and off them
    let maps = [
        "sin(z)",
        "cos(z)",
        "tan(z)",
        "sinh(z)",
        "cosh(z)",
        "tanh(z)",
        "sec(z)",
        "csc(z)",
        "cot(z)",
        "sech(z)",
        "csch(z)",
        "coth(z)",
        "asin(z)",
        "acos(z)",
        "atan(z)",
        "asinh(z)",
        "acosh(z)",
        "atanh(z)",
        "asec(z)",
        "acsc(z)",
        "acot(z)",
        "asech(z)",
        "acsch(z)",
        "acoth(z)",
        "exp(z)",
        "ln(z)",
        "sqrt(z)",
        "abs(z)",
        "cbrt(z)",
        "z^2.5",
        "z^3",
        "z^7",
        "z^(-2)",
        "1/z",
        "z^k",
        "2^z",
        "z*k + z/k - k",
    ];
    for map in maps {
        let k = if map == "z^k" { [0.5, 1.0] } else { [1.0, 0.5] };
        for (z, got) in apply(&state, map, k, &points) {
            let want = evaluated(map, z, k);
            if want.iter().any(|v| !v.is_finite() || v.abs() > 1e6) {
                // a pole or ln 0: nothing finite, or (rounding beside a pole) huge
                assert!(got.iter().any(|v| !v.is_finite() || v.abs() > 1e5), "{map} at {z:?}: {got:?}");
                continue;
            }
            assert!(close(got, want, 5e-4), "{map} at {z:?}: {got:?}, the evaluator {want:?}");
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

/// The document these lines make, four leading spaces meaning indented.
fn typed(lines: &[&str]) -> Document {
    lines.iter().fold(Document::default(), |doc, text| {
        let trimmed = text.trim_start_matches(' ');
        actions::insert_line(&doc, usize::MAX, u8::from(trimmed.len() < text.len()), trimmed).doc
    })
}

/// The GPU's counts of the picture the lines ask for, against mathcore's run over complex
/// numbers at each of its points: every count up to 20 equal, 99% of all of them.
fn lines_agree(state: &RenderState, lines: &[&str]) {
    let doc = typed(lines);
    let asked = pictures(&doc);
    assert_eq!(asked.len(), 1, "{lines:?}");
    let picture = &asked[0];
    let run = doc.plots().find_map(|(_, p)| p.orbit_of().and_then(|r| r.picture())).expect("a picture");
    let cells = run_picture_on_gpu(state, picture);
    let (mut same, mut early) = (0, 0);
    for j in 0..picture.up {
        for i in 0..picture.across {
            let [_, _, count, left] = cells[(j * picture.across + i) as usize];
            let gpu = if left != 0.0 { Ending::Left(count as usize) } else { Ending::GoesOn(count as usize) };
            let cpu = run.ending_at(picture.point(i, j));
            if gpu == cpu {
                same += 1;
            } else if [gpu, cpu].iter().any(|e| matches!(e, Ending::Left(k) if *k <= 20)) {
                early += 1;
            }
        }
    }
    let all = picture.across * picture.up;
    assert_eq!(early, 0, "counts up to 20 differ: {lines:?}");
    assert!(f64::from(same) >= 0.99 * f64::from(all), "{same} of {all}: {lines:?}");
}

#[test]
#[ignore = "needs a GPU"]
fn the_editors_own_lines_count_as_the_cpu_does() {
    let (_harness, state) = harness(1.0);
    lines_agree(
        &state,
        &["c = grid(-2 - 1.5i, 1 + 1.5i, 600)", "z -> z^2 + c {|z| <= 2}", "    from 0 steps 200 colormap"],
    );
    lines_agree(
        &state,
        &[
            "c = -0.8 + 0.156i",
            "p = grid(-1.6 - 1i, 1.6 + 1i, 400)",
            "z -> z^2 + c {|z| <= 2}",
            "    from p steps 200 colormap",
        ],
    );
    // a complex constant inside a function stays a name, and a real one too
    lines_agree(
        &state,
        &[
            "c = -0.4 + 0.6i",
            "a = 2",
            "f(w) = w^a + c",
            "p = grid(-1.5 - 1i, 1.5 + 1i, 300)",
            "z -> f(z) {|z| <= 2}",
            "    from p steps 100 colormap",
        ],
    );
}

#[test]
#[ignore = "needs a GPU"]
fn a_julia_sets_sliders_build_no_shader() {
    let (_harness, state) = harness(1.0);
    let lines = [
        "c = -0.8 + 0.156i",
        "p = grid(-1.6 - 1i, 1.6 + 1i, 100)",
        "z -> z^2 + c {|z| <= 2}",
        "    from p steps 50 colormap",
    ];
    let first = pictures(&typed(&lines)).remove(0);
    let mut moved = lines;
    moved[0] = "c = -0.4 + 0.6i";
    let second = pictures(&typed(&moved)).remove(0);
    assert_eq!(first.map, second.map);
    assert_ne!(first.constants, second.constants);
    // and the constant is what the GPU reads
    assert_ne!(run_picture_on_gpu(&state, &first), run_picture_on_gpu(&state, &second));
}

/// A coloring's values on the GPU against the CPU's (rule 2): the line's own picture, each
/// point's value to f32's rounding, and no value where the CPU has none.
#[test]
#[ignore = "needs a GPU; run with --ignored"]
fn a_colorings_values_match_the_cpus() {
    let (_harness, state) = harness(1.0);
    for formula in ["c^2 + 1", "(c - 1)/(c^2 + a)", "exp(1/c)", "sqrt(c)*ln(c)", "sin(c)^3 - i", "abs(c)"] {
        let doc = [
            "a = 0.5 + 0.25i",
            // 129 points: a spacing of 1/32, so the GPU's f32 points are exactly these
            "c = grid(-2 - 2i, 2 + 2i, 129)",
            &format!("w = {formula}"),
            "    plot colormap",
        ]
        .iter()
        .fold(Document::default(), |doc, line| {
            let text = line.trim_start();
            actions::insert_line(&doc, usize::MAX, u8::from(text.len() < line.len()), text).doc
        });
        let [picture] = &pictures(&doc)[..] else { panic!("{formula}: one picture") };
        let coloring = doc.visible_plots().find_map(|(_, p)| p.coloring_of()).expect("a coloring");
        let cells = run_picture_on_gpu(&state, picture);
        let mut apart = Vec::new();
        for j in 0..picture.up {
            for i in 0..picture.across {
                let [re, im, ..] = cells[(j * picture.across + i) as usize];
                let point = picture.point(i, j);
                let want = coloring.at(point);
                let got = [f64::from(re), f64::from(im)];
                let same = if want.iter().any(|v| v.is_nan()) {
                    got.iter().any(|v| v.is_nan())
                } else if want[0].hypot(want[1]) > 1e30 {
                    // past f32: white or grey, never a color of a finite value
                    got.iter().any(|v| !v.is_finite() || v.abs() > 1e30)
                } else {
                    let size = want[0].hypot(want[1]);
                    (got[0] - want[0]).hypot(got[1] - want[1]) <= 2e-3 * (1.0 + size)
                };
                if !same {
                    apart.push((point, got, want));
                }
            }
        }
        assert!(apart.is_empty(), "{formula}: {} apart, {:?}", apart.len(), &apart[..apart.len().min(5)]);
    }
}
