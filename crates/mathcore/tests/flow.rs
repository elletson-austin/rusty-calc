//! Flows of particles (Step 5e1, docs/design/odes.md, decisions 6–8): a system's rates as
//! WGSL text for the GPU, the seeded generator, and the clouds particles start from.
//! That the WGSL is valid is checked by naga, in the app's tests (`crates/app/tests/wgsl.rs`).

use mathcore::{
    Cloud, Definitions, MAX_PARTICLES, MAX_WGSL_NODES, OdeSystem, Random, parse_definition, parse_ode_with,
    seed_points,
};

fn ode(text: &str) -> OdeSystem {
    parse_ode_with(text, &Definitions::default()).unwrap_or_else(|e| panic!("{text}: {e}"))
}

fn wgsl(text: &str) -> String {
    ode(text).wgsl_rates().unwrap_or_else(|e| panic!("{text}: {e}"))
}

/// The `rates` function at the end of the text (after the helpers every text starts with).
fn rates_fn(text: &str) -> String {
    let all = wgsl(text);
    let at = all.find("fn rates(").expect("the text defines rates");
    all[at..].to_string()
}

#[test]
fn a_rotation_as_wgsl() {
    assert_eq!(
        rates_fn("x' = y, y' = -x"),
        "fn rates(t: f32, s: vec3<f32>) -> vec3<f32> {\n    \
             let v0 = -s.x;\n    \
             return vec3<f32>(s.y, v0, 0.0f);\n\
         }\n"
    );
}

#[test]
fn the_slots_are_the_independent_variable_then_the_state() {
    // one equation in y is in x: x is the first input, `t` in the WGSL
    let text = rates_fn("y' = x - y");
    assert!(text.contains("t - s.x"), "{text}");
    assert!(text.contains("return vec3<f32>(v0, 0.0f, 0.0f);"), "{text}");
    // three variables fill the vector
    let text = rates_fn("x' = 10*(y - x), y' = x*(28 - z) - y, z' = x*y - 8/3*z");
    assert!(text.contains("s.z"), "{text}");
    assert!(!text.contains("0.0f);"), "no padding with three: {text}");
}

#[test]
fn constants_are_f32_literals() {
    let text = rates_fn("y' = 0.25*y + pi");
    assert!(text.contains("0.25f"), "{text}");
    assert!(text.contains("3.1415927f"), "pi, rounded to f32: {text}");
    // a number too big for f32 is infinite there, not a literal naga would refuse
    let text = rates_fn("y' = 100000000000000000000000000000000000000000*y");
    assert!(text.contains("rc_inf() * s.x"), "{text}");
    assert!(!text.contains("e41"), "{text}");
}

#[test]
fn small_whole_powers_multiply() {
    // GPUs' pow is undefined below 0, and x^2 is the commonest power: it multiplies
    let text = rates_fn("y' = y^2");
    assert!(text.contains("s.x * s.x"), "{text}");
    assert!(!text.contains("rc_pow"), "{text}");
    let text = rates_fn("y' = y^(-2)");
    assert!(text.contains("1.0f / (s.x * s.x)"), "{text}");
    // anything else goes through the helper that handles a negative base
    let text = rates_fn("y' = y^1.5");
    assert!(text.contains("rc_pow(s.x, 1.5f)"), "{text}");
}

#[test]
fn functions_with_a_domain_answer_nan_outside_it() {
    // WGSL leaves log(−1), sqrt(−1), asin(2) undefined; the helpers make them NaN
    for (rate, helper) in [
        ("ln(y)", "rc_log("),
        ("log(y)", "rc_log("),
        ("sqrt(y)", "rc_sqrt("),
        ("asin(y)", "rc_asin("),
        ("acos(y)", "rc_acos("),
        ("acosh(y)", "rc_acosh("),
        ("atanh(y)", "rc_atanh("),
        ("cbrt(y)", "rc_cbrt("),
        ("min(y, 1)", "rc_min("),
        ("max(y, 1)", "rc_max("),
    ] {
        let text = rates_fn(&format!("y' = {rate}"));
        assert!(text.contains(helper), "{rate}: {text}");
    }
}

#[test]
fn a_guard_selects_nan() {
    let text = rates_fn("y' = y {y > 0}");
    assert!(text.contains("select(rc_nan(), s.x, (rc_ordered(s.x, 0.0f) && s.x > 0.0f))"), "{text}");
    let text = rates_fn("y' = y {y ≠ 1}");
    assert!(text.contains("rc_finite("), "{text}");
}

#[test]
fn what_the_gpu_cannot_run_is_refused() {
    for (rate, name) in [
        ("gamma(y)", "gamma"),
        ("erf(y)", "erf"),
        ("y!", "factorial"),
        ("besselJ(1, y)", "besselJ"),
        ("polygamma(1, y)", "polygamma"),
        ("beta(y, 2)", "beta"),
        // exp(s²) has no antiderivative, so the integral stays one
        ("integrate(exp(s^2)*y, s, 0, 1)", "integrate"),
    ] {
        let error = ode(&format!("y' = {rate}")).wgsl_rates().expect_err(rate).to_string();
        assert!(error.contains(name), "{rate}: {error}");
        assert!(error.contains("GPU"), "{rate}: {error}");
    }
}

#[test]
fn a_rate_too_long_for_the_gpu_is_refused() {
    // definitions written out are the longest rates there are: g six deep is the most
    // MAX_SIZE allows, 9 555 lets, which fits; two of them don't
    let defs =
        Definitions::new(&[parse_definition("g(u) = sin(u) * cos(u) + tan(u) * exp(u)").unwrap()]).unwrap();
    let deep = |v: &str| (0..6).fold(v.to_string(), |inner, _| format!("g({inner})"));
    let one = parse_ode_with(&format!("y' = {}", deep("y")), &defs).unwrap();
    assert!(one.wgsl_rates().is_ok());
    let two = parse_ode_with(&format!("x' = {}, y' = {}", deep("x"), deep("y")), &defs).unwrap();
    let error = two.wgsl_rates().expect_err("too long").to_string();
    assert!(error.contains("too long"), "{error}");
    const { assert!(MAX_WGSL_NODES < 2 * 9555) };
}

#[test]
fn splitmix_gives_the_reference_values() {
    // SplitMix64 from seed 0: the published reference outputs
    let mut random = Random::new(0);
    assert_eq!(random.next_u64(), 0xE220_A839_7B1D_CDAF);
    assert_eq!(random.next_u64(), 0x6E78_9E6A_A1B9_65F4);
    assert_eq!(random.next_u64(), 0x06C4_5D18_8009_454F);
}

#[test]
fn uniform_and_normal_samples() {
    let mut random = Random::new(7);
    let uniform: Vec<f64> = (0..100_000).map(|_| random.uniform()).collect();
    assert!(uniform.iter().all(|u| (0.0..1.0).contains(u)));
    let mean = uniform.iter().sum::<f64>() / uniform.len() as f64;
    assert!((mean - 0.5).abs() < 0.01, "{mean}");

    let normal: Vec<f64> = (0..100_000).map(|_| random.normal()).collect();
    assert!(normal.iter().all(|v| v.is_finite()));
    let mean = normal.iter().sum::<f64>() / normal.len() as f64;
    let spread = (normal.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / normal.len() as f64).sqrt();
    assert!(mean.abs() < 0.02, "{mean}");
    assert!((spread - 1.0).abs() < 0.02, "{spread}");
}

#[test]
fn a_seed_gives_the_same_cloud() {
    // Python's Lorenz cloud: normal about the origin, spread 8; a box it nearly all fits in
    let lorenz = Cloud::Normal { sigma: 8.0, within: vec![(-100.0, 100.0); 3] };
    let a = seed_points(5, 1000, &lorenz).unwrap();
    assert_eq!(a.len(), 3000);
    assert_eq!(a, seed_points(5, 1000, &lorenz).unwrap());
    assert_ne!(a, seed_points(6, 1000, &lorenz).unwrap());
    let spread = (a.iter().map(|v| v * v).sum::<f64>() / a.len() as f64).sqrt();
    assert!((spread - 8.0).abs() < 0.5, "{spread}");
}

#[test]
fn a_normal_cloud_stays_in_its_box() {
    // the default 3D box is −10..10: points beyond it are drawn again
    let cloud = Cloud::Normal { sigma: 8.0, within: vec![(-10.0, 10.0); 3] };
    let points = seed_points(2, 5000, &cloud).unwrap();
    assert!(points.iter().all(|v| (-10.0..=10.0).contains(v)));
    let spread = (points.iter().map(|v| v * v).sum::<f64>() / points.len() as f64).sqrt();
    assert!(spread > 4.0 && spread < 8.0, "still about the origin, cut at the walls: {spread}");
    // a box the normal cloud almost never reaches fills uniformly instead
    let far = Cloud::Normal { sigma: 1.0, within: vec![(100.0, 101.0), (0.0, 1.0)] };
    let points = seed_points(3, 1000, &far).unwrap();
    let (pairs, _) = points.as_chunks::<2>();
    assert!(pairs.iter().all(|[x, y]| (100.0..=101.0).contains(x) && (0.0..=1.0).contains(y)));
}

#[test]
fn a_uniform_cloud_fills_its_box() {
    let cloud = Cloud::Uniform(vec![(-2.0, 2.0), (10.0, 11.0)]);
    let points = seed_points(1, 5000, &cloud).unwrap();
    assert_eq!(points.len(), 10_000);
    let (pairs, _) = points.as_chunks::<2>();
    for [x, y] in pairs {
        assert!((-2.0..2.0).contains(x) && (10.0..11.0).contains(y), "{x}, {y}");
    }
    let (lo, hi) = pairs.iter().fold((f64::MAX, f64::MIN), |(lo, hi), [x, _]| (lo.min(*x), hi.max(*x)));
    assert!(lo < -1.99 && hi > 1.99, "reaches both ends: {lo}, {hi}");
}

#[test]
fn what_a_cloud_refuses() {
    let normal = |sigma: f64, within: Vec<(f64, f64)>| Cloud::Normal { sigma, within };
    let unit = vec![(0.0, 1.0); 3];
    for (count, cloud, says) in [
        (MAX_PARTICLES + 1, normal(8.0, unit.clone()), "particles"),
        (10, normal(8.0, vec![]), "1 to 3"),
        (10, normal(8.0, vec![(0.0, 1.0); 4]), "1 to 3"),
        (10, normal(-1.0, unit.clone()), "spread"),
        (10, normal(f64::NAN, unit.clone()), "spread"),
        (10, normal(8.0, vec![(1.0, 0.0)]), "range"),
        (10, Cloud::Uniform(vec![]), "1 to 3"),
        (10, Cloud::Uniform(vec![(0.0, 1.0); 4]), "1 to 3"),
        (10, Cloud::Uniform(vec![(1.0, 0.0)]), "range"),
        (10, Cloud::Uniform(vec![(0.0, f64::INFINITY)]), "range"),
    ] {
        let error = seed_points(0, count, &cloud).expect_err(says).to_string();
        assert!(error.contains(says), "{cloud:?}: {error}");
    }
    assert_eq!(seed_points(0, 0, &normal(1.0, unit)).unwrap(), Vec::<f64>::new());
}

// ---- particle flows: what a `particles` line moves (Step 5e3) ---------------------------

use mathcore::particle_flow;

#[test]
fn a_system_flows_by_its_own_rates() {
    // two or three variables; t is fine, since every particle shares the time
    for (text, dimension) in
        [("x' = y, y' = -x", 2), ("x' = y, y' = -x + sin(t)", 2), ("x' = y, y' = z, z' = -x", 3)]
    {
        let system = ode(text);
        let flow = particle_flow(&system, false).unwrap_or_else(|e| panic!("{text}: {e}"));
        assert_eq!(flow.dimension(), dimension, "{text}");
        assert!(!flow.is_phase());
        assert_eq!(flow.wgsl_rates(), system.wgsl_rates().unwrap(), "{text}");
    }
}

#[test]
fn one_equation_flows_in_the_plane_with_x_moving() {
    // y' = f(x, y): each particle is (x, y), with x' = 1 and y' = f
    let flow = particle_flow(&ode("y' = x - y"), false).unwrap();
    assert_eq!(flow.dimension(), 2);
    let text = flow.wgsl_rates();
    let rates = &text[text.find("fn rates(").unwrap()..];
    assert!(rates.contains("s.x - s.y"), "x is the particle's own: {rates}");
    assert!(rates.contains("return vec3<f32>(1.0f, v0, 0.0f);"), "{rates}");
    assert!(!rates.contains(" t "), "{rates}");
}

#[test]
fn a_second_order_equation_flows_in_its_phase_plane() {
    let flow = particle_flow(&ode("y'' = -sin(y) - 0.2*y'"), true).unwrap();
    assert!(flow.is_phase());
    assert_eq!(flow.dimension(), 2);
    assert_eq!(flow.wgsl_rates(), ode("y'' = -sin(y) - 0.2*y'").wgsl_rates().unwrap());
}

#[test]
fn what_a_particle_flow_refuses() {
    for (text, phase, says) in [
        ("y'' = -y", false, "particles phase"),
        ("y'' = -y + x", true, "uses x"),
        ("y''' = -y", false, "order 3"),
        ("y' = -y", true, "phase draws"),
        ("x' = y, y' = -x", true, "phase draws"),
        ("y' = gamma(y)", false, "gamma"),
    ] {
        let error = particle_flow(&ode(text), phase).expect_err(text).to_string();
        assert!(error.contains(says), "{text}: {error}");
    }
}

// ---- constants as inputs: a slider's drag doesn't change the text (G4) -----------------

fn defs(lines: &[&str]) -> Definitions {
    let parsed: Vec<_> = lines.iter().map(|l| parse_definition(l).unwrap()).collect();
    Definitions::new(&parsed).unwrap()
}

/// `system`'s particle flow with `defs`: its text and its constants' values.
fn flow_with(system: &str, defs: &Definitions) -> (String, Vec<f64>) {
    let system = parse_ode_with(system, defs).unwrap_or_else(|e| panic!("{system}: {e}"));
    let flow = particle_flow(&system, false).unwrap_or_else(|e| panic!("{e}"));
    (flow.wgsl_rates(), flow.constants().to_vec())
}

#[test]
fn a_constant_is_read_from_the_constants_not_pasted_in() {
    let (text, values) = flow_with("x' = a*y, y' = -x", &defs(&["a = 2.5"]));
    let rates = &text[text.find("fn rates(").unwrap()..];
    assert!(rates.contains("rc_constants[0] * s.y"), "{rates}");
    assert!(!rates.contains("2.5f"), "{rates}");
    assert_eq!(values, [2.5]);
}

#[test]
fn a_new_value_keeps_the_text() {
    // what a slider drag does: the same names, other values
    let lorenz = "x' = sigma*(y - x), y' = x*(rho - z) - y, z' = x*y - b*z";
    let (before, old) = flow_with(lorenz, &defs(&["sigma = 10", "rho = 28", "b = 8/3"]));
    let (after, new) = flow_with(lorenz, &defs(&["sigma = 10", "rho = 99.5", "b = 8/3"]));
    assert_eq!(before, after);
    // in name order: b, rho, sigma
    assert_eq!(old, [8.0 / 3.0, 28.0, 10.0]);
    assert_eq!(new, [8.0 / 3.0, 99.5, 10.0]);
}

#[test]
fn constants_inside_functions_and_other_constants_are_inputs_too() {
    // f's body uses a; k is worked out from a, and is an input with its own value
    let rates = |a: &str| flow_with("x' = f(y), y' = -k*x", &defs(&[a, "k = 2*a", "f(u) = a*u + 1"]));
    let (text, values) = rates("a = 3");
    assert_eq!(values, [3.0, 6.0], "a, then k");
    assert!(text.contains("rc_constants[0]") && text.contains("rc_constants[1]"), "{text}");
    assert_eq!(rates("a = -0.5"), (text, vec![-0.5, -1.0]));
}

#[test]
fn constants_follow_a_flow_in_the_plane() {
    // one equation: the inputs are (x, y), then the constants
    let (text, values) = flow_with("y' = c*x - y", &defs(&["c = 4"]));
    let rates = &text[text.find("fn rates(").unwrap()..];
    assert!(rates.contains("rc_constants[0] * s.x"), "{rates}");
    assert_eq!(values, [4.0]);
    // a constant the rates don't use isn't an input
    let (_, values) = flow_with("y' = -y", &defs(&["c = 4"]));
    assert!(values.is_empty());
}

#[test]
fn rates_that_grow_too_much_with_names_keep_the_values() {
    // with values, (y + a + b + c + d)^12 expands in y alone; with names, in five atoms,
    // past expand's limit: the flow still runs, with the values in its text
    let defs = defs(&["a = 1", "b = 2", "c = 3", "d = 4"]);
    let system = parse_ode_with("y' = expand((y + a + b + c + d)^12)", &defs).unwrap();
    let flow = particle_flow(&system, false).unwrap();
    assert!(flow.constants().is_empty());
    assert!(!flow.wgsl_rates().contains("rc_constants"));
}
