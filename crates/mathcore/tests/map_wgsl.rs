//! A map's rule as WGSL over complex numbers (docs/design/maps.md). That the text is valid
//! is checked by naga, and what it computes on a GPU, in the app's tests
//! (`crates/app/tests/wgsl.rs`, `pictures.rs`).

use mathcore::{Condition, Definitions, Expr, MAX_WGSL_NODES, parse, parse_definition, parse_with, wgsl_map};

fn expr(text: &str) -> Expr {
    parse(text).unwrap_or_else(|e| panic!("{text}: {e}"))
}

/// The conditions written in `text`'s braces.
fn braces(text: &str) -> Vec<Condition> {
    let Expr::Guarded(_, conditions) = expr(&format!("z {{{text}}}")) else {
        panic!("{text} isn't a condition");
    };
    conditions
}

/// The two functions, without the helpers before them.
fn functions(map: &str, conditions: &[Condition]) -> String {
    let text = wgsl_map(&expr(map), conditions, "z", "c", &["k"]).unwrap_or_else(|e| panic!("{map}: {e}"));
    let at = text.find("fn rc_map(").expect("the text defines rc_map");
    text[at..].to_string()
}

#[test]
fn the_mandelbrot_map_as_wgsl() {
    assert_eq!(
        functions("z^2 + c", &braces("abs(z) <= 2")),
        "fn rc_map(z: vec2<f32>, p: vec2<f32>) -> vec2<f32> {\n    \
             let v0 = rc_cmul(z, z);\n    \
             let v1 = v0 + p;\n    \
             return v1;\n\
         }\n\
         fn rc_goes_on(z: vec2<f32>, p: vec2<f32>) -> bool {\n    \
             let v2 = rc_cmodulus(z);\n    \
             return (rc_creal(v2) && rc_creal(vec2<f32>(2.0f, 0.0f)) && v2.x <= vec2<f32>(2.0f, 0.0f).x);\n\
         }\n"
    );
}

#[test]
fn constants_are_read_from_their_buffer_and_no_braces_always_go_on() {
    let text = functions("z*k - 1/z", &[]);
    assert!(text.contains("rc_cmul(z, rc_constants[0])"), "{text}");
    assert!(text.contains("rc_cdiv("), "{text}");
    assert!(text.ends_with("    return true;\n}\n"), "{text}");
}

#[test]
fn powers_multiply_for_small_whole_exponents() {
    assert!(functions("z^3", &[]).contains("rc_cmul(v0, z)"));
    assert!(functions("z^(-2)", &[]).contains("rc_cinv(v0)"));
    for map in ["z^5", "z^0.5", "2^z", "z^c"] {
        assert!(functions(map, &[]).contains("rc_cpow("), "{map}");
    }
}

#[test]
fn what_the_gpu_cant_compute_is_refused_by_name() {
    for (map, name) in [
        ("gamma(z)", "gamma"),
        ("erf(z)", "erf"),
        ("z!", "factorial"),
        ("besselJ(1, z)", "besselJ"),
        ("integrate(sin(t^2), t, 0, z)", "integrate"),
        ("sum(z^n, n, 0, 3)", "sum"),
    ] {
        let error = wgsl_map(&expr(map), &[], "z", "c", &[]).expect_err(map).to_string();
        assert!(error.contains(name), "{map}: {error}");
    }
    // in a condition too
    let error = wgsl_map(&expr("z"), &braces("erf(z) < 1"), "z", "c", &[]).unwrap_err().to_string();
    assert!(error.contains("erf"), "{error}");
    // and a name that is none of the inputs
    let error = wgsl_map(&expr("z + q"), &[], "z", "c", &[]).unwrap_err().to_string();
    assert!(error.contains('q'), "{error}");
}

#[test]
fn a_map_too_long_for_a_shader_is_refused() {
    let g = parse_definition("g(u) = sin(u) * cos(u) + tan(u) * exp(u)").unwrap();
    let defs = Definitions::new(&[g]).unwrap();
    let deep = |levels| (0..levels).fold("z".to_string(), |inner, _| format!("g({inner})"));
    // the two functions together, so a map near the bound leaves less for its condition
    let map = parse_with(&deep(6), &defs).unwrap();
    assert!(wgsl_map(&map, &[], "z", "c", &[]).is_ok());
    let Expr::Guarded(_, condition) = parse_with(&format!("z {{{} < 2}}", deep(5)), &defs).unwrap() else {
        panic!("a condition");
    };
    // each fits alone
    let error = wgsl_map(&map, &condition, "z", "c", &[]).unwrap_err().to_string();
    assert!(error.contains(&MAX_WGSL_NODES.to_string()) && error.contains("this map"), "{error}");
}

#[test]
fn i_is_written_as_the_unit_up() {
    let text = functions("i*z + 0.5", &[]);
    assert!(text.contains("let v0 = rc_cmul(vec2<f32>(0.0f, 1.0f), z);"), "{text}");
}
