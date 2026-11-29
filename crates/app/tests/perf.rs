//! How fast flows of particles are (Step 5e4; front G's G3, docs/design/gpu-compute.md):
//! measured, not checked. Prints a table; the numbers set the per-frame budget.
//!
//!     cargo test -p rusty-calc --test perf -- --ignored --nocapture --test-threads=1
//!
//! It runs on the GPU the app gets (the discrete one); `WGPU_POWER_PREF=low` measures the
//! integrated one. The results, 2026-11-25 and 26, are in docs/design/odes.md ("5e4 as
//! built").
//!
//! In a debug build on purpose: it's the one the user runs.
#![allow(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    clippy::disallowed_macros,
    reason = "measuring time and printing it is the point of these tests; nothing here is the app"
)]

use std::time::{Duration, Instant};

use eframe::egui;
use eframe::egui_wgpu::RenderState;
use egui_kittest::Harness;
use mathcore::{Cloud, Definitions, Method, parse_definition, parse_ode_with, seed_points};
use rusty_calc::CalcApp;
use rusty_calc::viewport::{FlowBench, Look, StepParams, method_index, shift_of};

/// One GPU test at a time (DX12 crashes when several create devices at once: screens.rs).
static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn gpu_turn() -> std::sync::MutexGuard<'static, ()> {
    ONE_AT_A_TIME.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

const LORENZ: &str = "x' = 10*(y - x), y' = x*(28 - z) - y, z' = x*y - 2.667*z";
const BOX: [(f64, f64); 3] = [(-30.0, 30.0), (-30.0, 30.0), (0.0, 60.0)];

/// The app on the GPU the app itself gets: eframe's setup (high performance, the discrete
/// GPU), not egui_kittest's default, which prefers a software rasterizer (Windows' "Basic
/// Render Driver") so its snapshots match everywhere. Measured on that, drawing 100,000
/// particles took 36 ms: the CPU drawing them (5e4, found).
fn harness() -> (Harness<'static, CalcApp>, RenderState) {
    let mut state = None;
    let setup = eframe::egui_wgpu::WgpuSetup::CreateNew(
        eframe::egui_wgpu::WgpuSetupCreateNew::without_display_handle(),
    );
    let harness =
        Harness::builder().with_size(egui::vec2(1280.0, 800.0)).wgpu_setup(setup).build_eframe(|cc| {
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
