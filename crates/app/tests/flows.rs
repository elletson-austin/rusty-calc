//! The GPU steps particles as mathcore does (Step 5e2; front G, gpu-compute.md, rule 2): the
//! Euler, RK2 and RK4 formulas have two homes, `numeric/ode.rs` and the app's flow.wgsl, and
//! these compare them, within f32's precision. Also: particles only move inside the box.
//!
//! These need a GPU, so they only run when asked:
//!     cargo test -p rusty-calc --test flows -- --ignored

use eframe::egui_wgpu::RenderState;
use egui_kittest::Harness;
use mathcore::{Definitions, Method, OdeSystem, parse_ode_with};
use rusty_calc::CalcApp;
use rusty_calc::viewport::{StepParams, method_index, step_on_gpu};

/// One GPU test at a time (DX12 crashes when several create devices at once: screens.rs).
static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn gpu_turn() -> std::sync::MutexGuard<'static, ()> {
    ONE_AT_A_TIME.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The app's own GPU device, through the test harness.
fn render_state() -> (Harness<'static, CalcApp>, RenderState) {
    let mut state = None;
    let harness = Harness::builder().wgpu().build_eframe(|cc| {
        state = cc.wgpu_render_state.clone();
        CalcApp::new(cc)
    });
    (harness, state.expect("the harness has a GPU"))
}

fn ode(text: &str) -> OdeSystem {
    parse_ode_with(text, &Definitions::default()).unwrap()
}

/// A box nothing reaches.
const EVERYWHERE: ([f32; 4], [f32; 4]) = ([-1e30, -1e30, -1e30, 0.0], [1e30, 1e30, 1e30, 0.0]);

fn params(method: Method, dt: f32, steps: u32, (lo, hi): ([f32; 4], [f32; 4])) -> StepParams {
    StepParams {
        lo,
        hi,
        t: 0.0,
        dt,
        steps,
        count: 0,
        method: method_index(method),
        head: 0,
        trail: 0,
        speed: 0,
        shift: 0,
        _pad: [0; 3],
    }
}

/// `starts` stepped by `system` on the GPU, `frames × steps` steps of dt, and on the CPU by
/// `step_all` (in f64); the largest difference, relative to the state's size.
fn gpu_against_cpu(
    state: &RenderState,
    system: &OdeSystem,
    method: Method,
    starts: &[[f64; 3]],
    dt: f64,
    steps: u32,
    frames: usize,
) -> f64 {
    let rates = system.wgsl_rates().unwrap();
    rates_against_cpu(state, system, (&rates, &[]), method, starts, dt, steps, frames)
}

/// As `gpu_against_cpu`, the GPU stepping by `rates`: a text and the constants it reads.
#[allow(clippy::too_many_arguments)]
fn rates_against_cpu(
    state: &RenderState,
    system: &OdeSystem,
    (rates, constants): (&str, &[f64]),
    method: Method,
    starts: &[[f64; 3]],
    dt: f64,
    steps: u32,
    frames: usize,
) -> f64 {
    let n = system.dimension();
    let gpu_starts: Vec<[f32; 4]> =
        starts.iter().map(|s| [s[0] as f32, s[1] as f32, s[2] as f32, 1.0]).collect();
    let gpu = step_on_gpu(
        state,
        rates,
        constants,
        &gpu_starts,
        params(method, dt as f32, steps, EVERYWHERE),
        frames,
        0,
    )
    .0;

    let mut cpu: Vec<f64> = starts.iter().flat_map(|s| s[..n].to_vec()).collect();
    for k in 0..frames * steps as usize {
        system.step_all(method, k as f64 * dt, &mut cpu, dt);
    }
    let mut worst: f64 = 0.0;
    for (g, c) in gpu.iter().zip(cpu.chunks_exact(n)) {
        let size = c.iter().map(|v| v.abs()).fold(1.0, f64::max);
        for i in 0..n {
            worst = worst.max((f64::from(g[i]) - c[i]).abs() / size);
        }
    }
    worst
}

#[test]
#[ignore = "needs a GPU"]
fn every_method_steps_as_mathcore_does() {
    let _turn = gpu_turn();
    let (_harness, state) = render_state();
    let oscillator = ode("x' = y, y' = -x");
    let starts: Vec<[f64; 3]> =
        (0..1000).map(|i| [(i as f64 * 0.37).sin() * 3.0, (i as f64 * 0.11).cos(), 0.0]).collect();
    for method in Method::ALL {
        // a quarter turn, 157 steps of 0.01 in 10 frames
        let worst = gpu_against_cpu(&state, &oscillator, method, &starts, 0.01, 16, 10);
        assert!(worst < 1e-4, "{method:?}: {worst}");
    }
    // with t in the rates, and one equation (padded to three on the GPU)
    let forced = ode("x' = y, y' = -x + sin(2*t)");
    let worst = gpu_against_cpu(&state, &forced, Method::Rk4, &starts, 0.01, 50, 4);
    assert!(worst < 1e-4, "forced: {worst}");
    let one = ode("y' = x - y");
    let worst = gpu_against_cpu(&state, &one, Method::Rk2, &starts, 0.01, 50, 4);
    assert!(worst < 1e-4, "one equation: {worst}");
}

#[test]
#[ignore = "needs a GPU"]
fn lorenz_steps_as_mathcore_does_until_chaos_parts_them() {
    let _turn = gpu_turn();
    let (_harness, state) = render_state();
    let lorenz = ode("x' = 10*(y - x), y' = x*(28 - z) - y, z' = x*y - 2.667*z");
    let starts: Vec<[f64; 3]> = (0..512).map(|i| [1.0 + i as f64 * 0.01, 1.0, 20.0]).collect();
    // 0.5 time units (500 RK4 steps of 0.001): f32 and f64 agree closely this early...
    let worst = gpu_against_cpu(&state, &lorenz, Method::Rk4, &starts, 0.001, 5, 100);
    assert!(worst < 1e-3, "{worst}");
}

#[test]
#[ignore = "needs a GPU"]
fn constants_read_from_their_buffer_step_as_their_values_do() {
    // G4: a particles line's rates read the sliders from a buffer; the CPU has them inlined
    let _turn = gpu_turn();
    let (_harness, state) = render_state();
    let lorenz = "x' = sigma*(y - x), y' = x*(rho - z) - y, z' = x*y - f(z)";
    let starts: Vec<[f64; 3]> = (0..512).map(|i| [1.0 + i as f64 * 0.01, 1.0, 20.0]).collect();
    let mut texts = Vec::new();
    for rho in ["28", "15.5"] {
        let lines = ["sigma = 10".to_string(), format!("rho = {rho}"), "b = 8/3".into(), "f(u) = b*u".into()];
        let parsed: Vec<_> = lines.iter().map(|l| mathcore::parse_definition(l).unwrap()).collect();
        let defs = Definitions::new(&parsed).unwrap();
        let system = parse_ode_with(lorenz, &defs).unwrap();
        let flow = mathcore::particle_flow(&system, false).unwrap();
        assert_eq!(flow.constants().len(), 3, "b, rho, sigma");
        let rates = flow.wgsl_rates();
        let worst = rates_against_cpu(
            &state,
            &system,
            (&rates, flow.constants()),
            Method::Rk4,
            &starts,
            0.001,
            5,
            100,
        );
        assert!(worst < 1e-3, "rho = {rho}: {worst}");
        texts.push(rates);
    }
    assert_eq!(texts[0], texts[1], "a new value is the same text");
}

#[test]
#[ignore = "needs a GPU"]
fn a_particle_leaving_the_box_starts_again() {
    let _turn = gpu_turn();
    let (_harness, state) = render_state();
    // x' = 1: from x = 0 in the box −1..1, it leaves after 1 time unit
    let rates = ode("x' = 1, y' = 0").wgsl_rates().unwrap();
    let starts = [[0.0, 0.5, 0.0, 1.0], [0.9, 0.0, 0.0, 1.0]];
    let unit = ([-1.0, -1.0, -1.0, 0.0], [1.0, 1.0, 1.0, 0.0]);
    // 5 steps of 0.1: the first moves to 0.5; the second passes 1 and starts again at
    // another particle's start (the only other one: the first's, (0, 0.5))
    let moved = step_on_gpu(&state, &rates, &[], &starts, params(Method::Euler, 0.1, 5, unit), 1, 0).0;
    assert!((moved[0][0] - 0.5).abs() < 1e-5, "{moved:?}");
    assert_eq!((moved[1][0], moved[1][1]), (0.0, 0.5), "{moved:?}");
    // a state that stops being finite starts again too: y' = y² from 1 blows up at t = 1
    let rates = ode("x' = 0, y' = y^2").wgsl_rates().unwrap();
    let blown = step_on_gpu(
        &state,
        &rates,
        &[],
        &[[0.0, 1.0, 0.0, 1.0]],
        params(Method::Rk4, 0.01, 200, EVERYWHERE),
        1,
        0,
    )
    .0;
    assert_eq!(blown[0][1], 1.0, "{blown:?}");
}

#[test]
#[ignore = "needs a GPU"]
fn speed_and_trails() {
    // Step 5e3: with `speed`, a particle's w is its speed; `trails` keep its last positions
    let _turn = gpu_turn();
    let (_harness, state) = render_state();
    let rates = ode("x' = y, y' = -x").wgsl_rates().unwrap();
    let starts = [[3.0, 0.0, 0.0, 1.0], [0.0, 0.5, 0.0, 1.0]];
    let step = StepParams { speed: 1, ..params(Method::Rk4, 0.01, 10, EVERYWHERE) };
    let (states, _) = step_on_gpu(&state, &rates, &[], &starts, step, 3, 0);
    // on a circle of radius r the speed is r
    assert!((states[0][3] - 3.0).abs() < 1e-3, "{states:?}");
    assert!((states[1][3] - 0.5).abs() < 1e-3, "{states:?}");

    // x' = 1 from 0, a step of 0.1 a frame, a trail of 4: after 3 frames the ring holds the
    // start (slot 0) and each frame's position in the slot after it
    let rates = ode("x' = 1, y' = 0").wgsl_rates().unwrap();
    let wide = ([-10.0, -10.0, -10.0, 0.0], [10.0, 10.0, 10.0, 0.0]);
    let (_, trails) =
        step_on_gpu(&state, &rates, &[], &[[0.0, 0.0, 0.0, 1.0]], params(Method::Euler, 0.1, 1, wide), 3, 4);
    let xs: Vec<f32> = trails.iter().map(|p| p[0]).collect();
    for (got, want) in xs.iter().zip([0.0, 0.1, 0.2, 0.3]) {
        assert!((got - want).abs() < 1e-6, "{xs:?}");
    }
    // a particle that starts again collapses its whole trail to its start
    let narrow = ([-1.0, -1.0, -1.0, 0.0], [0.15, 1.0, 1.0, 0.0]);
    let (_, trails) = step_on_gpu(
        &state,
        &rates,
        &[],
        &[[0.0, 0.0, 0.0, 1.0]],
        params(Method::Euler, 0.1, 1, narrow),
        3,
        4,
    );
    assert!(trails.iter().all(|p| p[0] == 0.0 || (p[0] - 0.1).abs() < 1e-6), "{trails:?}");
}

#[test]
#[ignore = "needs a GPU"]
fn a_start_the_flow_leaves_at_once_doesnt_hold_a_particle_still() {
    // Particle 3 starts at x = 0.95 in a box to 1, with x' = 1 and a frame of 0.1: from its
    // own start it leaves within every frame. Back at its own start each time, it sat still
    // (2.7% of the Lorenz preset's particles did); now it takes another start, a different
    // one each frame, and moves.
    let _turn = gpu_turn();
    let (_harness, state) = render_state();
    let rates = ode("x' = 1, y' = 0").wgsl_rates().unwrap();
    let starts = [[0.0, 0.0, 0.0, 1.0], [0.2, 0.1, 0.0, 1.0], [0.95, 0.2, 0.0, 1.0]];
    let unit = ([-1.0, -1.0, -1.0, 0.0], [1.0, 1.0, 1.0, 0.0]);
    let mut seen = Vec::new();
    for frames in 1..=4 {
        let states =
            step_on_gpu(&state, &rates, &[], &starts, params(Method::Euler, 0.1, 1, unit), frames, 0).0;
        seen.push((states[2][0], states[2][1]));
    }
    assert!(seen.iter().all(|&(x, _)| x != 0.95), "never back at its own start: {seen:?}");
    assert!(seen.windows(2).any(|w| w[0] != w[1]), "it moves: {seen:?}");
}
