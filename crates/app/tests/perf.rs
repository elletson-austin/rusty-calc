//! How fast flows of particles are (Step 5e4; front G's G3, docs/design/gpu-compute.md):
//! measured, not checked. Prints a table; the numbers set the per-frame budget.
//!
//!     cargo test -p rusty-calc --test perf -- --ignored --nocapture --test-threads=1
//!
//! It runs on the GPU the app gets (the discrete one, `common::shared_gpu`);
//! `WGPU_POWER_PREF=low` measures the integrated one. The results, 2026-11-25 and 26, are in
//! docs/design/odes.md ("5e4 as built").
//!
//! In a debug build on purpose: it's the one the user runs.
#![allow(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    clippy::disallowed_macros,
    reason = "measuring time and printing it is the point of these tests; nothing here is the app"
)]

mod common;

use std::time::{Duration, Instant};

use eframe::egui;
use eframe::egui_wgpu::RenderState;
use egui_kittest::Harness;
use mathcore::{
    Cloud, Definitions, Expr, Method, parse, parse_definition, parse_ode_with, seed_points, wgsl_map,
};
use render::pictures::{Paint, Picture, Start};
use rusty_calc::CalcApp;
use rusty_calc::viewport::{FlowBench, Look, PictureBench, StepParams, method_index, shift_of};

/// One GPU test at a time, so measurements don't overlap (`--test-threads=1` does the same;
/// this keeps a forgotten flag from spoiling the numbers). The device itself is shared
/// (`common::shared_gpu`, made once; DX12 crashes when several are created at once).
static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn gpu_turn() -> std::sync::MutexGuard<'static, ()> {
    ONE_AT_A_TIME.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

const LORENZ: &str = "x' = 10*(y - x), y' = x*(28 - z) - y, z' = x*y - 2.667*z";
const BOX: [(f64, f64); 3] = [(-30.0, 30.0), (-30.0, 30.0), (0.0, 60.0)];

/// The app on the GPU the app itself gets: the real one (`common::shared_gpu`: the discrete
/// GPU, the integrated one with `WGPU_POWER_PREF=low`), not egui_kittest's default, which
/// prefers a software rasterizer (Windows' "Basic Render Driver") so its snapshots match
/// everywhere. Measured on that, drawing 100,000 particles took 36 ms: the CPU drawing them
/// (5e4, found).
fn harness() -> (Harness<'static, CalcApp>, RenderState) {
    let mut state = None;
    let harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .wgpu_setup(common::shared_gpu())
        .build_eframe(|cc| {
            state = cc.wgpu_render_state.clone();
            CalcApp::new(cc)
        });
    (harness, state.expect("the harness has a GPU"))
}

fn lorenz_rates() -> String {
    parse_ode_with(LORENZ, &Definitions::default()).unwrap().wgsl_rates().unwrap()
}

fn starts(n: usize) -> Vec<[f32; 4]> {
    let points = seed_points(1, n, &Cloud::Uniform(BOX.to_vec())).unwrap();
    points.as_chunks::<3>().0.iter().map(|[x, y, z]| [*x as f32, *y as f32, *z as f32, 1.0]).collect()
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

/// The average time of `f` over `runs` runs, after `warmup` unmeasured ones.
fn average(warmup: usize, runs: usize, mut f: impl FnMut()) -> Duration {
    for _ in 0..warmup {
        f();
    }
    let start = Instant::now();
    for _ in 0..runs {
        f();
    }
    start.elapsed() / runs as u32
}

#[test]
#[ignore = "needs a GPU; prints measurements"]
fn stepping_on_the_gpu() {
    let _turn = gpu_turn();
    let (_harness, state) = harness();
    let rates = lorenz_rates();
    let (lo, hi) = ([-30.0, -30.0, 0.0, 0.0], [30.0, 30.0, 60.0, 0.0]);
    println!("\nstepping Lorenz on the GPU (RK4, one frame submitted and waited for):");
    println!("{:>10} {:>6} {:>6} {:>6} {:>10}", "particles", "steps", "trail", "speed", "ms/frame");
    for (n, steps, trail, speed) in [
        (100_000, 1, 0, 0),
        (100_000, 5, 0, 0),
        (100_000, 1, 16, 1),
        (1_000_000, 1, 0, 0),
        (1_000_000, 5, 0, 0),
        (1_000_000, 1, 4, 1),
        (1_000_000, 50, 0, 0),
    ] {
        let bench = FlowBench::new(&state, &rates, &starts(n), trail);
        let mut frame = 0u64;
        let per_frame = average(3, 20, || {
            frame += 1;
            bench.step(StepParams {
                lo,
                hi,
                t: 0.0,
                dt: 0.005,
                steps,
                count: 0,
                method: method_index(Method::Rk4),
                head: (frame % u64::from(trail.max(1))) as u32,
                trail: 0,
                speed,
                shift: shift_of(frame),
                _pad: [0; 3],
            });
            bench.wait();
        });
        println!("{n:>10} {steps:>6} {trail:>6} {speed:>6} {:>10.2}", ms(per_frame));
    }
}

#[test]
#[ignore = "needs a GPU; prints measurements"]
fn a_new_shader_when_a_slider_moves() {
    let _turn = gpu_turn();
    let (_harness, state) = harness();
    let lorenz = lorenz_rates();
    // the longest rates there are (tests/flow.rs in mathcore): g six deep, 9 555 lets
    let defs =
        Definitions::new(&[parse_definition("g(u) = sin(u) * cos(u) + tan(u) * exp(u)").unwrap()]).unwrap();
    let deep = (0..6).fold("y".to_string(), |inner, _| format!("g({inner})"));
    let longest = parse_ode_with(&format!("y' = {deep}"), &defs).unwrap().wgsl_rates().unwrap();
    let mut bench = FlowBench::new(&state, &lorenz, &starts(1000), 0);
    println!("\na new compute pipeline (what each tick of a slider drag costs today):");
    // alternate two texts, so no cache can hand back the last one
    let other = lorenz.replace("28.0f", "27.0f");
    let mut flip = false;
    let lorenz_ms = ms(average(2, 10, || {
        flip = !flip;
        bench.set_rates(if flip { &other } else { &lorenz });
        bench.wait();
    }));
    println!("  Lorenz ({} bytes of WGSL): {lorenz_ms:.1} ms", lorenz.len());
    let longest_ms = ms(average(1, 3, || {
        bench.set_rates(&longest);
        bench.wait();
    }));
    println!("  the longest rates ({} bytes): {longest_ms:.1} ms", longest.len());
}

#[test]
#[ignore = "needs a GPU; prints measurements"]
fn a_slider_tick_in_the_app() {
    // G4: the Lorenz preset playing, ρ moved every frame, against frames that move nothing.
    // The constants are written to a buffer: the shader isn't compiled again.
    let _turn = gpu_turn();
    println!("\na slider tick in the app, the Lorenz preset playing (100,000 particles):");
    let (mut harness, _state) = harness();
    harness.state_mut().session.apply(|doc| document::actions::add_preset(doc, document::Preset::Lorenz));
    let (rho, _) = harness.state().session.doc().definition_named("rho").unwrap();
    let still = average(5, 30, || {
        harness.step();
    });
    let mut value = 28.0;
    let sliding = average(5, 30, || {
        value = if value > 28.0 { 27.0 } else { 29.0 };
        harness.state_mut().session.apply(|doc| document::actions::slide(doc, rho, value));
        harness.step();
    });
    println!("  {:>7.2} ms a frame still, {:>7.2} ms a frame sliding ρ", ms(still), ms(sliding));
}

#[test]
#[ignore = "needs a GPU; prints measurements"]
fn whole_frames_of_the_app() {
    // the egui UI, the viewport's meshes, stepping and drawing particles: what you see
    let _turn = gpu_turn();
    println!("\nwhole frames of the app, 1280 × 800, the Lorenz preset playing:");
    for count in [0, 100_000, 1_000_000] {
        let (mut harness, _state) = harness();
        harness.state_mut().session.apply(|doc| document::actions::add_preset(doc, document::Preset::Lorenz));
        let doc = harness.state().session.doc();
        let particles = doc.entries()[4].id;
        let text = format!("particles {count} step 0.005");
        harness.state_mut().session.apply(|doc| document::actions::set_line_text(doc, particles, &text));
        let per_frame = average(5, 30, || {
            harness.step();
        });
        // and the GPU catching up with what those frames submitted
        let start = Instant::now();
        let _ = harness.render();
        println!(
            "  {count:>9} particles: {:>7.2} ms a frame (then {:.1} ms to render and read one back)",
            ms(per_frame),
            ms(start.elapsed())
        );
    }
}

#[test]
#[ignore = "prints measurements"]
fn starting_points_on_the_cpu() {
    // every restart (a new count, seed or box) seeds on the CPU, in mathcore
    println!("\nseed_points on the CPU (each restart):");
    for n in [100_000, 1_000_000] {
        for (name, cloud) in [
            ("uniform", Cloud::Uniform(BOX.to_vec())),
            ("normal", Cloud::Normal { sigma: 8.0, within: BOX.to_vec() }),
        ] {
            let t = average(0, 1, || {
                let _ = seed_points(0, n, &cloud).unwrap();
            });
            println!("  {n:>9} {name:>8}: {:.0} ms", ms(t));
        }
    }
}

#[test]
#[ignore = "needs a GPU; prints measurements"]
fn drawing_particles() {
    // the viewport's size on the 1.5× monitor, particles 1.5 points across, 4× multisampled
    let _turn = gpu_turn();
    let (_harness, state) = harness();
    let rates = lorenz_rates();
    let size = [1350, 1160];
    let step = StepParams {
        lo: [-30.0, -30.0, 0.0, 0.0],
        hi: [30.0, 30.0, 60.0, 0.0],
        t: 0.0,
        dt: 0.005,
        steps: 1,
        count: 0,
        method: method_index(Method::Rk4),
        head: 0,
        trail: 0,
        speed: 0,
        shift: 0,
        _pad: [0; 3],
    };
    println!("\nframes drawn and waited for, {} × {} pixels:", size[0], size[1]);
    println!("{:>10} {:>6} {:>6} {:>10} {:>12}", "particles", "trail", "speed", "draw ms", "step+draw ms");
    for (n, trail, speed) in
        [(0, 0, 0), (100_000, 0, 0), (100_000, 16, 1), (1_000_000, 0, 0), (1_000_000, 4, 1)]
    {
        let mut bench = FlowBench::new(&state, &rates, &starts(n), trail);
        let look = Look {
            color: [0.4, 0.6, 1.0, 1.0],
            size: 2.25,
            speed,
            trail: 0,
            head: 0,
            scale: 10.0,
            _pad: [0.0; 3],
        };
        let draw = average(3, 15, || bench.draw(size, None, look));
        let mut frame = 0u64;
        let both = average(3, 15, || {
            frame += 1;
            let head = (frame % u64::from(trail.max(1))) as u32;
            let s = StepParams { head, speed, shift: shift_of(frame), ..step };
            bench.draw(size, Some(s), Look { head, ..look });
        });
        println!("{n:>10} {trail:>6} {speed:>6} {:>10.2} {:>12.2}", ms(draw), ms(both));
    }
}

#[test]
#[ignore = "needs a GPU; prints measurements"]
fn which_gpu() {
    let _turn = gpu_turn();
    let (_harness, state) = harness();
    let info = state.adapter.get_info();
    println!(
        "\nadapter: {} ({:?}, {:?}, driver {} {})",
        info.name, info.device_type, info.backend, info.driver, info.driver_info
    );
}

#[test]
#[ignore = "needs a GPU; prints measurements"]
fn every_adapter() {
    let instance = eframe::egui_wgpu::wgpu::Instance::default();
    let adapters = adapters_now(&instance);
    for info in adapters {
        println!("adapter: {} ({:?}, {:?})", info.name, info.device_type, info.backend);
    }
}

fn adapters_now(instance: &eframe::egui_wgpu::wgpu::Instance) -> Vec<eframe::egui_wgpu::wgpu::AdapterInfo> {
    let backends = eframe::egui_wgpu::wgpu::Backends::all();
    let future = instance.enumerate_adapters(backends);
    // the future is ready at once on native
    let waker = std::task::Waker::noop();
    let mut cx = std::task::Context::from_waker(waker);
    let mut future = std::pin::pin!(future);
    match future.as_mut().poll(&mut cx) {
        std::task::Poll::Ready(adapters) => adapters.iter().map(|a| a.get_info()).collect(),
        std::task::Poll::Pending => panic!("enumerating adapters didn't finish at once"),
    }
}

#[test]
#[ignore = "needs a GPU; prints measurements"]
fn cost_grows_with_the_rates() {
    // g(u) = sin(u)·cos(u) + tan(u)·exp(u) nested k deep: 7, 35, 147, 595, 2387, 9555 lets
    let _turn = gpu_turn();
    let (_harness, state) = harness();
    let defs =
        Definitions::new(&[parse_definition("g(u) = sin(u) * cos(u) + tan(u) * exp(u)").unwrap()]).unwrap();
    let (lo, hi) = ([-1e30, -1e30, -1e30, 0.0], [1e30, 1e30, 1e30, 0.0]);
    println!("\nrates of growing length: compiling, and one RK4 step of n particles (ms):");
    println!("{:>6} {:>9} {:>10} {:>10} {:>10}", "lets", "compile", "10k", "100k", "1M");
    for depth in 1..=6 {
        let deep = (0..depth).fold("y".to_string(), |inner, _| format!("g({inner})"));
        let rates = parse_ode_with(&format!("y' = 0.001*{deep}"), &defs).unwrap().wgsl_rates().unwrap();
        let lets = rates.matches("let v").count();
        let start = Instant::now();
        let mut bench = FlowBench::new(&state, &rates, &starts(1), 0);
        bench.wait();
        let compile = ms(start.elapsed());
        let mut row = format!("{lets:>6} {compile:>9.1}");
        for n in [10_000, 100_000, 1_000_000] {
            bench = FlowBench::new(&state, &rates, &starts(n), 0);
            let step = StepParams {
                lo,
                hi,
                t: 0.0,
                dt: 0.001,
                steps: 1,
                count: 0,
                method: method_index(Method::Rk4),
                head: 0,
                trail: 0,
                speed: 0,
                shift: 0,
                _pad: [0; 3],
            };
            // stop before a frame long enough for Windows to reset the GPU
            let t = average(1, 3, || {
                bench.step(step);
                bench.wait();
            });
            row.push_str(&format!(" {:>10.2}", ms(t)));
            if ms(t) > 300.0 {
                break;
            }
        }
        println!("{row}");
    }
}

// ---- D2: the two paths of every derivative operation (docs/design/derivatives.md) ----
//
//     cargo test --release -p rusty-calc --test perf -- --ignored --nocapture derivative_paths --test-threads=1
//
// Each row of `mathcore::path` cites the numbers this prints.

/// Component `i` of an n-variable field: `terms` products of a sine, an exponential and a
/// power, mixing the variables (a few hundred nodes at 8 terms).
fn component(i: usize, n: usize, terms: usize) -> String {
    let var = |k: usize| ["x", "y", "z", "w", "u"][k % n];
    (0..terms)
        .map(|t| {
            format!(
                "sin({}*{} + {t})*exp({}/3) + {}^{}",
                var(i + t),
                var(i + t + 1),
                var(i + 2 * t),
                var(i + t),
                t % 3 + 2
            )
        })
        .collect::<Vec<_>>()
        .join(" + ")
}

fn field(n: usize, terms: usize) -> (Vec<mathcore::Expr>, Vec<String>) {
    let names: Vec<String> = ["x", "y", "z", "w", "u"][..n].iter().map(ToString::to_string).collect();
    let parts = (0..n).map(|i| mathcore::parse(&component(i, n, terms)).unwrap()).collect();
    (parts, names)
}

/// Microseconds per call, the average of `runs` after a warm-up.
fn micros(runs: u32, mut f: impl FnMut()) -> f64 {
    f();
    let start = Instant::now();
    for _ in 0..runs {
        f();
    }
    start.elapsed().as_secs_f64() * 1e6 / f64::from(runs)
}

#[test]
#[ignore = "prints measurements"]
fn derivative_paths() {
    use mathcore::Path::{Direct, Jacobian};
    println!(
        "\nD2: microseconds per call, Direct | Jacobian (ratio J/D). {}",
        if cfg!(debug_assertions) { "DEBUG" } else { "release" }
    );
    let ratio = |d: f64, j: f64| format!("{d:>10.1} | {j:>10.1}  ({:.2}x)", j / d);
    for &(n, terms) in &[(2usize, 2usize), (2, 8), (3, 2), (3, 8), (4, 4)] {
        let (parts, names) = field(n, terms);
        let vars: Vec<&str> = names.iter().map(String::as_str).collect();
        let point: Vec<f64> = (0..n).map(|k| 0.3 + 0.2 * k as f64).collect();
        let u: Vec<f64> = (0..n).map(|k| 1.0 - 0.3 * k as f64).collect();
        let nodes: usize = parts.iter().map(mathcore::size).sum();
        println!("--- n = {n}, {terms} terms per component, {nodes} nodes in F");
        let f = &parts[0];
        let runs = if nodes > 800 { 5 } else { 20 };
        let row = |label: &str, d: f64, j: f64| println!("{label:<24} {}", ratio(d, j));
        // formulas
        row(
            "gradient formula",
            micros(runs, || drop(mathcore::gradient_formula(f, &names, Direct))),
            micros(runs, || drop(mathcore::gradient_formula(f, &names, Jacobian))),
        );
        row(
            "divergence formula",
            micros(runs, || drop(mathcore::divergence_formula(&parts, &names, Direct))),
            micros(runs, || drop(mathcore::divergence_formula(&parts, &names, Jacobian))),
        );
        if n == 2 || n == 3 {
            row(
                "curl formula",
                micros(runs, || drop(mathcore::curl_formula(&parts, &names, Direct))),
                micros(runs, || drop(mathcore::curl_formula(&parts, &names, Jacobian))),
            );
        }
        row(
            "hessian formula",
            micros(runs, || drop(mathcore::hessian_formula(f, &names, Direct))),
            micros(runs, || drop(mathcore::hessian_formula(f, &names, Jacobian))),
        );
        if n >= 2 {
            row(
                "hessdet formula",
                micros(runs, || drop(mathcore::hessian_det_formula(f, "x", "y", Direct))),
                micros(runs, || drop(mathcore::hessian_det_formula(f, "x", "y", Jacobian))),
            );
        }
        // values at one point (build and evaluate), then at 1000 points
        row(
            "gradient at 1 point",
            micros(runs, || drop(mathcore::gradient_at(f, &vars, &point, Direct))),
            micros(runs, || drop(mathcore::gradient_at(f, &vars, &point, Jacobian))),
        );
        row(
            "directional at 1 point",
            micros(runs, || drop(mathcore::directional_at(f, &vars, &point, &u, Direct))),
            micros(runs, || drop(mathcore::directional_at(f, &vars, &point, &u, Jacobian))),
        );
        row(
            "tangent at 1 point",
            micros(runs, || drop(mathcore::tangent_at(f, &vars, &point, Direct))),
            micros(runs, || drop(mathcore::tangent_at(f, &vars, &point, Jacobian))),
        );
        row(
            "divergence at 1 point",
            micros(runs, || drop(mathcore::divergence_at(&parts, &vars, &point, Direct))),
            micros(runs, || drop(mathcore::divergence_at(&parts, &vars, &point, Jacobian))),
        );
        if n == 2 || n == 3 {
            row(
                "curl at 1 point",
                micros(runs, || drop(mathcore::curl_at(&parts, &vars, &point, Direct))),
                micros(runs, || drop(mathcore::curl_at(&parts, &vars, &point, Jacobian))),
            );
        }
        // an arrow grid: the whole cost, building (diff + compile, or compile) and N points
        for count in [1usize, 10, 100, 1000, 10000] {
            let grid: Vec<Vec<f64>> =
                (0..count).map(|k| point.iter().map(|p| p + k as f64 * 1e-4).collect()).collect();
            row(
                &format!("gradient, {count} points"),
                micros(runs, || {
                    let compiled = mathcore::CompiledPartials::new(f, &vars).unwrap();
                    for p in &grid {
                        std::hint::black_box(compiled.at(p));
                    }
                }),
                micros(runs, || {
                    let by_duals = mathcore::compile(f, &vars).unwrap();
                    for p in &grid {
                        std::hint::black_box(by_duals.gradient_at(p));
                    }
                }),
            );
            // div and curl: compiled partials built once (Direct) against duals (J: each
            // output compiled once, then its whole row of J(p) per point)
            let by_duals = || -> Vec<mathcore::Compiled> {
                parts.iter().map(|part| mathcore::compile(part, &vars).unwrap()).collect()
            };
            row(
                &format!("divergence, {count} points"),
                micros(runs, || {
                    let compiled = mathcore::CompiledPartials::divergence(&parts, &vars).unwrap();
                    for p in &grid {
                        std::hint::black_box(compiled.at(p));
                    }
                }),
                micros(runs, || {
                    let rows = by_duals();
                    for p in &grid {
                        std::hint::black_box(rows.iter().map(|r| r.gradient_at(p)).collect::<Vec<_>>());
                    }
                }),
            );
            if n == 2 || n == 3 {
                row(
                    &format!("curl, {count} points"),
                    micros(runs, || {
                        let compiled = mathcore::CompiledPartials::curl(&parts, &vars).unwrap();
                        for p in &grid {
                            std::hint::black_box(compiled.at(p));
                        }
                    }),
                    micros(runs, || {
                        let rows = by_duals();
                        for p in &grid {
                            std::hint::black_box(rows.iter().map(|r| r.gradient_at(p)).collect::<Vec<_>>());
                        }
                    }),
                );
            }
        }
    }
}

#[test]
#[ignore = "needs a GPU; prints measurements"]
fn a_picture_on_the_gpu() {
    let _turn = gpu_turn();
    let (_harness, state) = harness();
    let id = document::actions::add_preset(&document::Document::default(), document::Preset::Lorenz)
        .doc
        .entries()[0]
        .id;
    let picture = |map: &str, lo: [f64; 2], hi: [f64; 2], across: u32| {
        let Expr::Guarded(_, condition) = parse("z {abs(z) <= 10}").unwrap() else { panic!("a condition") };
        let map = wgsl_map(&parse(map).unwrap(), &condition, "z", "c", &[]).unwrap();
        let start = Start::Fixed([0.0; 2]);
        Picture {
            id,
            map,
            constants: vec![],
            lo,
            hi,
            across,
            up: across,
            start,
            steps: 200,
            paint: Paint::Counts,
        }
    };
    println!("\na picture's frame (all points running; then a whole run of 200 steps):");
    println!("{:>24} {:>9} {:>7} {:>10} {:>12}", "map", "points", "rounds", "ms/frame", "ms/200 steps");
    // inside the set nothing leaves: every round is every point's
    for (map, lo, hi) in
        [("z^2 + c", [-0.2, -0.2], [0.2, 0.2]), ("exp(z)/(z^2 + 4) + c", [-0.2, -0.2], [0.2, 0.2])]
    {
        for across in [600, 1000] {
            let bench = PictureBench::new(&state, &picture(map, lo, hi, across));
            for rounds in [8, 16, 32, 64] {
                let frame = average(3, 20, || {
                    bench.step(0, rounds);
                    bench.wait();
                });
                let whole = average(1, 5, || {
                    let mut done = 0;
                    while done < 201 {
                        let k = rounds.min(201 - done);
                        bench.step(done, k);
                        done += k;
                    }
                    bench.wait();
                });
                let points = across * across;
                println!("{map:>24} {points:>9} {rounds:>7} {:>10.2} {:>12.1}", ms(frame), ms(whole));
            }
        }
    }
}

/// A bifurcation diagram (maps.md): what a tick of a slider costs (the map run again over the
/// grid and its dots uploaded), and what a panned frame costs (the dots drawn again).
#[test]
#[ignore = "a measurement: run with --ignored --nocapture"]
fn a_diagrams_dots() {
    let _turn = gpu_turn();
    let (mut harness, state) = harness();
    let finish = |harness: &mut Harness<'static, CalcApp>| {
        harness.step();
        state.device.poll(eframe::egui_wgpu::wgpu::PollType::wait_indefinitely()).expect("the GPU finishes");
    };
    println!(
        "\n{:>8} {:>7} {:>6} {:>8} {:>11} {:>11}",
        "points", "steps", "skip", "dots", "ms/tick", "ms/panned"
    );
    for (n, steps, skip) in [(800, 300, 150), (800, 1000, 500), (800, 2000, 1000), (1600, 1000, 500)] {
        let file = format!(
            "a = 3.9\nr = grid(2.5, a, {n})\nx -> r*x*(1 - x)\n    from 0.5 steps {steps} skip {skip}\n"
        );
        harness.state_mut().session.start_scene(None, |doc| document::load_script(doc, &file));
        for line in ["view xy", "range x 2.4 4.1", "range y 0 1"] {
            harness.state_mut().session.run_command(line);
        }
        finish(&mut harness);
        finish(&mut harness);
        let mut tick = 0;
        let ticked = average(2, 10, || {
            tick += 1;
            let line = format!("a = {}", 3.9 + 0.001 * f64::from(tick));
            harness.state_mut().session.run_command(&line);
            finish(&mut harness);
        });
        let panned = average(2, 20, || {
            tick += 1;
            let line = format!("range x {} 4.1", 2.4 - 0.001 * f64::from(tick));
            harness.state_mut().session.run_command(&line);
            finish(&mut harness);
        });
        let dots = n * (steps + 1 - skip);
        println!("{n:>8} {steps:>7} {skip:>6} {dots:>8} {:>11.1} {:>11.1}", ms(ticked), ms(panned));
    }
}
