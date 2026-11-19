//! The math gives the same answers as the Python version.
//!
//! `parity/cases.txt` lists derivatives, simplifications, evaluations (including integrals
//! and undefined points) and contour levels. `parity/python_results.txt` holds what the
//! Python version answered (`parity/generate.py` regenerates it). Text must match exactly;
//! numbers must match to 1e-9 (both versions integrate with 64-node Gauss–Legendre, but
//! compute the nodes differently, so the last digits can differ); errors must be errors.

use mathcore::{MAX_LEVELS, compile, contour_levels, diff, expand_calculus, parse, simplify};

/// (case, what Rust answers instead). Each one is explained in ROADMAP.md.
const KNOWN_DIFFERENCES: [(&str, &str); 1] = [
    // wrong argument counts are parse errors in Rust, so show() can't print them back
    ("show; sin(x, 2)", "error"),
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
