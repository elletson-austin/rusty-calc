//! The math's answers to a fixed list of cases stay the same.
//!
//! `regression/cases.txt` lists derivatives, simplifications, evaluations (including
//! integrals and undefined points) and contour levels. `regression/expected.txt` holds one
//! answer per case. These began as a comparison with the old Python version, retired on
//! 2026-12-04 (docs/design/organization.md, O8i); the answers are what Rust gives today,
//! including the places it changed on purpose (docs/python-differences.md, now history).
//! Text must match exactly; numbers must match to 1e-9 (integrals use 64-node
//! Gauss–Legendre, whose last digits can differ); errors must be errors.
//!
//! When an answer changes on purpose, edit its line in `expected.txt` (one line per case,
//! in order, comments and blank lines of `cases.txt` skipped) and say why in the commit.

use mathcore::{
    Definitions, MAX_LEVELS, compile, contour_levels, diff, expand_calculus, parse, simplify, solve_with,
};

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
        ["solve", args] => {
            solve_with(&format!("solve({args})"), &Definitions::default()).map(|a| a.to_string())
        }
        other => panic!("unknown case: {other:?}"),
    };
    answer.unwrap_or_else(|_| "error".to_string())
}

/// Numbers within 1e-9 (relative) count as the same; nan and the infinities must match exactly.
fn same_number(actual: &str, expected: &str) -> bool {
    match (actual.parse::<f64>(), expected.parse::<f64>()) {
        (Ok(a), Ok(b)) if a.is_nan() || b.is_nan() => a.is_nan() && b.is_nan(),
        (Ok(a), Ok(b)) if a.is_infinite() || b.is_infinite() => a == b,
        (Ok(a), Ok(b)) => (a - b).abs() <= 1e-12 + 1e-9 * b.abs(),
        _ => false,
    }
}

#[test]
fn math_answers_stay_the_same() {
    let cases: Vec<&str> = include_str!("regression/cases.txt")
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .collect();
    let expected_all: Vec<&str> = include_str!("regression/expected.txt").lines().collect();
    assert_eq!(cases.len(), expected_all.len(), "one line of expected.txt per case");

    let mut mismatches = Vec::new();
    for (case, expected) in cases.iter().zip(&expected_all) {
        let fields: Vec<&str> = case.split(';').map(str::trim).collect();
        let actual = rust_answer(&fields);
        let same = match fields[0] {
            "eval" => actual == *expected || same_number(&actual, expected),
            "levels" => {
                let (a, e): (Vec<&str>, Vec<&str>) =
                    (actual.split(',').collect(), expected.split(',').collect());
                a.len() == e.len()
                    && a.iter().zip(&e).all(|(a, b)| a.is_empty() && b.is_empty() || same_number(a, b))
            }
            _ => actual == *expected,
        };
        if !same {
            mismatches.push(format!("{case}\n    now:      {actual}\n    expected: {expected}"));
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
