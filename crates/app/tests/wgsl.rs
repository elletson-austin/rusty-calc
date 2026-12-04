//! The WGSL mathcore writes for particles (Step 5e1, docs/design/odes.md) is valid: naga,
//! the validator wgpu itself runs, accepts every text. Here rather than in mathcore, which
//! has no dependencies; the app already has naga through wgpu.

use mathcore::{Definitions, Func, Func2, parse_definition, parse_ode_with};

/// naga's verdict on a whole module.
fn validate(text: &str) -> Result<(), String> {
    let module = naga::front::wgsl::parse_str(text).map_err(|e| e.emit_to_string(text))?;
    naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::empty())
        .validate(&module)
        .map_err(|e| format!("{e:?}"))?;
    Ok(())
}

/// The rates' WGSL for `system`, which must be accepted by naga.
fn check(system: &str, defs: &Definitions) {
    let text = parse_ode_with(system, defs)
        .unwrap_or_else(|e| panic!("{system}: {e}"))
        .wgsl_rates()
        .unwrap_or_else(|e| panic!("{system}: {e}"));
    if let Err(error) = validate(&text) {
        panic!("{system}: naga refused the text:\n{error}\n{text}");
    }
}

#[test]
fn every_function_the_gpu_has_is_valid_wgsl() {
    let mut refused = Vec::new();
    for func in Func::ALL {
        let system = format!("y' = {}(y + 0.5)", func.name());
        match parse_ode_with(&system, &Definitions::default()).and_then(|s| s.wgsl_rates()) {
            Ok(_) => check(&system, &Definitions::default()),
            Err(_) => refused.push(func.name()),
        }
    }
    assert_eq!(refused, ["gamma", "lgamma", "digamma", "factorial", "erf", "erfc"]);
    for func in Func2::ALL {
        let system = format!("y' = {}(2, y)", func.name());
        match parse_ode_with(&system, &Definitions::default()).and_then(|s| s.wgsl_rates()) {
            Ok(_) => check(&system, &Definitions::default()),
            Err(error) => {
                assert!(matches!(func, Func2::Polygamma | Func2::Beta | Func2::BesselJ), "{system}: {error}")
            }
        }
    }
}

#[test]
fn systems_powers_guards_and_constants_are_valid_wgsl() {
    let none = Definitions::default();
    for system in [
        "x' = y, y' = -x",
        "y' = x - y",
        "x' = 10*(y - x), y' = x*(28 - z) - y, z' = x*y - 8/3*z",
        "y'' = -sin(y) - 0.5*y'",
        "x' = y*t, y' = -x + t^2",
        "y' = y^2 + y^3 + y^(-1) + y^(-4) + y^0 + y^1",
        "y' = y^1.5 + 2^y + y^y",
        "y' = y {y > 0}",
        "y' = y {0 < y ≤ 1}",
        "y' = y {y ≠ 1}",
        "y' = {y < 0: -y, y > 5: 5, y}",
        "y' = {y < 0: 1}",
        "y' = -2.5*y + pi - e + 0.000001",
        "y' = 100000000000000000000000000000000000000000*y",
        "y' = -100000000000000000000000000000000000000000*y",
        "y' = 0*y",
        "y' = abs(y) + floor(y) + ceil(y) + sign(y)",
        "y' = diff(sin(y)*cos(y)*exp(y), y)",
    ] {
        check(system, &none);
    }
}

#[test]
fn the_longest_rate_is_valid_wgsl() {
    // g six deep is the longest rate definitions allow (9 555 lets; tests/flow.rs)
    let defs =
        Definitions::new(&[parse_definition("g(u) = sin(u) * cos(u) + tan(u) * exp(u)").unwrap()]).unwrap();
    let deep = (0..6).fold("y".to_string(), |inner, _| format!("g({inner})"));
    check(&format!("y' = {deep}"), &defs);
}

#[test]
fn the_stepping_template_with_rates_is_valid_wgsl() {
    // what the GPU compiles for a flow (5e2): mathcore's rates, then the app's flow.wgsl
    let template = include_str!("../src/viewport/flow.wgsl");
    for system in [
        "x' = y, y' = -x",
        "y' = x - y",
        "y'' = -sin(y)",
        "x' = 10*(y - x), y' = x*(28 - z) - y, z' = x*y - 2.667*z", // Lorenz
    ] {
        let rates = parse_ode_with(system, &Definitions::default()).unwrap().wgsl_rates().unwrap();
        let text = format!("{rates}\n{template}");
        if let Err(error) = validate(&text) {
            panic!("{system}: naga refused the stepping module:\n{error}");
        }
    }
    // and the viewport's own shaders, particles among them
    validate(include_str!("../src/viewport/shaders.wgsl")).unwrap();
}

#[test]
fn rates_reading_constants_are_valid_with_the_template() {
    // G4: a particles line's rates read defined constants from `rc_constants`, which the
    // template declares; directly, through a function, in the plane and in a guard
    let template = include_str!("../src/viewport/flow.wgsl");
    let lines = ["a = 2", "k = 3*a", "f(u) = a*u^2 - k"];
    let parsed: Vec<_> = lines.iter().map(|l| parse_definition(l).unwrap()).collect();
    let defs = Definitions::new(&parsed).unwrap();
    for system in ["x' = a*y, y' = -k*x", "x' = f(y), y' = -x, z' = a", "y' = a*x - f(y) {y < k}"] {
        let flow = mathcore::particle_flow(&parse_ode_with(system, &defs).unwrap(), false).unwrap();
        assert!(!flow.constants().is_empty(), "{system}");
        let rates = flow.wgsl_rates();
        assert!(rates.contains("rc_constants["), "{system}: {rates}");
        if let Err(error) = validate(&format!("{rates}\n{template}")) {
            panic!("{system}: naga refused the stepping module:\n{error}\n{rates}");
        }
    }
}

#[test]
fn naga_refuses_what_it_should() {
    // the check can fail: a literal too big for f32 (what `rc_inf()` stands in for), and an
    // unknown name
    assert!(validate("fn f() -> f32 { return 1e41f; }").is_err());
    assert!(validate("fn f() -> f32 { return nope(1.0f); }").is_err());
    assert!(validate("fn f() -> f32 { return 1.0f; }").is_ok());
}
