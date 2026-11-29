//! The math gives the same answers as the Python version.
//!
//! `parity/cases.txt` lists derivatives, simplifications, evaluations (including integrals
//! and undefined points) and contour levels. `parity/python_results.txt` holds what the
//! Python version answered (`parity/generate.py` regenerates it). Text must match exactly;
//! numbers must match to 1e-9 (both versions integrate with 64-node Gauss–Legendre, but
//! compute the nodes differently, so the last digits can differ); errors must be errors.

use mathcore::{MAX_LEVELS, compile, contour_levels, diff, expand_calculus, parse, simplify};

/// (case, what Rust answers instead). Each one is explained in docs/python-differences.md.
const KNOWN_DIFFERENCES: [(&str, &str); 31] = [
    // wrong argument counts are parse errors in Rust, so show() can't print them back
    ("show; sin(x, 2)", "error"),
    // simplifying through the canonical form (Track C, C1d): terms collected and in a fixed
    // order, holes kept as guards; `known_differences_mean_the_same` checks each value
    ("diff; asin(x); x", "1/sqrt(-x^2 + 1)"),
    ("diff; acos(x); x", "-1/sqrt(-x^2 + 1)"),
    ("diff; atan(x); x", "1/(x^2 + 1)"),
    ("diff; tanh(x); x", "-tanh(x)^2 + 1"),
    ("diff; atanh(x); x", "-1/(x^2 - 1)"),
    ("diff; sec(x); x", "tan(x)*sec(x)"),
    ("diff; csc(x); x", "-csc(x)*cot(x)"),
    ("diff; sin(x)*cos(x); x", "-sin(x)^2 + cos(x)^2"),
    ("diff; x^x; x", "x^x*(ln(x) + 1)"),
    ("diff; 2^x; x", "ln(2)*2^x"),
    ("diff; exp(2x)/x; x", "(2*x*exp(2*x) - exp(2*x))/x^2"),
    ("diff; ln(x^2 + 1); x", "2*x/(x^2 + 1)"),
    ("diff; sin(x*y); y", "x*cos(x*y)"),
    ("diff; x/(y*z); z", "-x/(y*z^2)"),
    ("diff; -x^2; x", "-2*x"),
    ("diff; sqrt(1 - x^2); x", "-x/sqrt(-x^2 + 1)"),
    ("diff; exp(-x^2/2); x", "-x*exp(-x^2/2)"),
    ("diff; x^2*sin(y) + exp(x*y); y", "x^2*cos(y) + x*exp(x*y)"),
    ("diff; integrate(cos(t), t, x, x^2); x", "2*x*cos(x^2) - cos(x)"),
    ("diff; diff(x^4, x); x", "12*x^2"),
    ("diff; diff(x^3*y^2, x); y", "6*x^2*y"),
    ("show; x/x", "1 {x ≠ 0}"),
    ("show; 0^-1", "1/0"),
    ("show; diff(diff(x^4, x), x)", "12*x^2"),
    // no derivative at a kink (derivatives.md, decision 5): |x| and sign(x) have none at 0
    ("diff; |x|; x", "sign(x) {x ≠ 0}"),
    ("diff; sign(x); x", "0 {x ≠ 0}"),
    // antiderivatives (C3, cas/c3-integration.md): integrate(f) is ∫ f in its one variable
    ("show; integrate(x)", "x^2/2"),
    // and exact definite integrals where f and the answer are defined everywhere
    ("show; integrate(t^2, t, 0, x)", "x^3/3"),
    ("diff; integrate(t*x, t, 0, 1); x", "0.5"),
    // exact numbers up to MAX_BITS (I3a, cas/i3-risch.md): 10^400 is worked out, where a
    // float overflowed in Python and it stayed written
    ("show; 10^400", "1e400"),
];

fn rust_answer(fields: &[&str]) -> String {
    let answer = match fields {
        ["diff", f, var] => parse(f).and_then(|e| diff(&e, var)).map(|e| e.to_string()),
        ["show", expr] => parse(expr).and_then(|e| expand_calculus(&e)).map(|e| simplify(&e).to_string()),
        ["eval", expr, inputs, values] => {
            let names: Vec<&str> = if *inputs == "-" { vec![] } else { inputs.split(',').collect() };
            let point: Vec<f64> =
                if *values == "-" { vec![] } else { values.split(',').map(|v| v.parse().unwrap()).collect() };
            parse(expr).and_then(|e| compile(&e, &names)).map(|f| format!("{:?}", f.eval(&point)))
        }
        ["levels", span, interval] => {
            let span: Vec<f64> = span.split(',').map(|v| v.parse().unwrap()).collect();
            let interval = if *interval == "auto" { None } else { Some(interval.parse().unwrap()) };
            let levels = contour_levels(&span, interval, MAX_LEVELS);
            Ok(levels.iter().map(|c| format!("{c:?}")).collect::<Vec<_>>().join(","))
        }
        other => panic!("unknown case: {other:?}"),
    };
    answer.unwrap_or_else(|_| "error".to_string())
}

/// Numbers within 1e-9 (relative) count as the same; nan and the infinities must match exactly.
fn same_number(rust: &str, python: &str) -> bool {
    match (rust.parse::<f64>(), python.parse::<f64>()) {
        (Ok(a), Ok(b)) if a.is_nan() || b.is_nan() => a.is_nan() && b.is_nan(),
        (Ok(a), Ok(b)) if a.is_infinite() || b.is_infinite() => a == b,
        (Ok(a), Ok(b)) => (a - b).abs() <= 1e-12 + 1e-9 * b.abs(),
        _ => false,
    }
}

#[test]
fn math_matches_the_python_version() {
    let cases: Vec<&str> = include_str!("parity/cases.txt")
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .collect();
    let python: Vec<&str> = include_str!("parity/python_results.txt").lines().collect();
    assert_eq!(cases.len(), python.len(), "regenerate python_results.txt with generate.py");

    let mut mismatches = Vec::new();
    for (case, python) in cases.iter().zip(&python) {
        let fields: Vec<&str> = case.split(';').map(str::trim).collect();
        let rust = rust_answer(&fields);
        let expected = KNOWN_DIFFERENCES.iter().find(|(c, _)| c == case).map_or(*python, |(_, r)| *r);
        let same = match fields[0] {
            "eval" => rust == expected || same_number(&rust, expected),
            "levels" => {
                let (r, p): (Vec<&str>, Vec<&str>) =
                    (rust.split(',').collect(), expected.split(',').collect());
                r.len() == p.len()
                    && r.iter().zip(&p).all(|(a, b)| a.is_empty() && b.is_empty() || same_number(a, b))
            }
            _ => rust == expected,
        };
        if !same {
            mismatches.push(format!("{case}\n    rust:   {rust}\n    python: {expected}"));
        }
    }
    assert!(
        mismatches.is_empty(),
        "{} of {} cases differ:\n{}",
        mismatches.len(),
        cases.len(),
        mismatches.join("\n")
    );
}

/// Each text that changed on purpose means the same as Python's (the oracle): equal at
/// every point of a grid where both are numbers. A result's guards are left off: they're
/// conditions, not part of the value (`1 {x ≠ 0}` against `x/x`).
#[test]
fn known_differences_mean_the_same() {
    let cases =
        include_str!("parity/cases.txt").lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#'));
    let python: Vec<&str> = include_str!("parity/python_results.txt").lines().collect();
    let python_for = |case: &str| cases.clone().position(|c| c == case).map(|i| python[i]);
    let grid = [-0.7, 0.3, 1.3, 2.1];
    for (case, rust) in KNOWN_DIFFERENCES {
        let expected = python_for(case).unwrap_or_else(|| panic!("{case} is a case in cases.txt"));
        if !(case.starts_with("diff;") || case.starts_with("show;")) || rust == "error" || expected == "error"
        {
            continue;
        }
        let rust_value = rust.split(" {").next().expect("split gives a first part");
        let (a, b) = (parse(rust_value).unwrap(), parse(expected).unwrap());
        let names: Vec<String> = mathcore::free_vars(&a).union(&mathcore::free_vars(&b)).cloned().collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let (f, g) = (compile(&a, &names).unwrap(), compile(&b, &names).unwrap());
        let mut compared = 0;
        for i in 0..grid.len().pow(names.len() as u32) {
            let point: Vec<f64> =
                (0..names.len()).map(|k| grid[i / grid.len().pow(k as u32) % grid.len()]).collect();
            let (x, y) = (f.eval(&point), g.eval(&point));
            if x.is_finite() && y.is_finite() {
                assert!(
                    (x - y).abs() <= 1e-9 * (1.0 + y.abs()),
                    "{case}: {rust} is {x}, {expected} is {y} at {point:?}"
                );
                compared += 1;
            }
        }
        if compared == 0 && case != "show; 0^-1" {
            // past f64 everywhere (10^400 since I3a): then the same exact number
            assert_eq!(simplify(&a).expr, simplify(&b).expr, "{case}: never a number on the grid");
        }
    }
}
