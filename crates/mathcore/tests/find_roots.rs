//! 7c: numeric real roots over a range (`find_roots`), the fallback of `solve`.

mod common;

use common::p;
use mathcore::{MAX_ROOTS, compile, find_roots};

fn roots(text: &str, lo: f64, hi: f64) -> Vec<f64> {
    let f = compile(&p(text), &["x"]).unwrap();
    find_roots(&f, lo, hi).unwrap().roots
}

#[test]
fn simple_roots() {
    let r = roots("cos(x) - x", -10.0, 10.0);
    assert_eq!(r.len(), 1);
    assert!((r[0] - 0.739_085_133_215_160_6).abs() < 1e-14, "{r:?}");
    assert_eq!(roots("sin(x)", -10.0, 10.0).len(), 7);
    // the ends of the range are in it
    assert_eq!(roots("x", 0.0, 1.0), [0.0]);
    assert_eq!(roots("x - 1", 0.0, 1.0), [1.0]);
}

#[test]
fn touching_and_close_roots() {
    let r = roots("x^2", -1.0, 1.0);
    assert!(r.len() == 1 && r[0].abs() < 1e-7, "{r:?}");
    let r = roots("(x - 1)^2 * (x + 2)", -5.0, 5.0);
    assert!(r.len() == 2 && (r[0] + 2.0).abs() < 1e-12 && (r[1] - 1.0).abs() < 1e-7, "{r:?}");
    // two simple roots closer than a grid step, found from the dip between them
    let r = roots("(x - 1)*(x - 1.001)", 0.0, 2.0);
    assert_eq!(r.len(), 2, "{r:?}");
    // near-misses that never reach zero are not roots
    assert!(roots("x^2 + 0.001", -1.0, 1.0).is_empty());
}

#[test]
fn poles_and_jumps_are_not_roots() {
    assert!(roots("1/x", -1.0, 1.0).is_empty());
    assert_eq!(roots("tan(x)", -1.0, 1.0).len(), 1);
    assert!(roots("floor(x) - 0.5", -3.0, 3.0).is_empty());
}

#[test]
fn the_count_is_capped() {
    let f = compile(&p("sin(x)"), &["x"]).unwrap();
    let scan = find_roots(&f, 0.0, 1000.0).unwrap();
    assert_eq!(scan.roots.len(), MAX_ROOTS);
    assert!(scan.truncated);
}

#[test]
fn a_bad_range_is_none() {
    let f = compile(&p("x"), &["x"]).unwrap();
    assert!(find_roots(&f, 1.0, 1.0).is_none());
    assert!(find_roots(&f, 2.0, 1.0).is_none());
    assert!(find_roots(&f, 0.0, f64::INFINITY).is_none());
}

/// A stretch where f is 0 is told apart from roots: its samples aren't listed, the isolated
/// roots beside it are, and a root of high order (small, but sloping) is still one.
#[test]
fn an_interval_of_roots_is_said_not_listed() {
    let scan = |text: &str| {
        let f = compile(&p(text), &["x"]).unwrap();
        find_roots(&f, -10.0, 10.0).unwrap()
    };
    for text in ["floor(x) - 2", "abs(x - 1) + abs(x + 1) - 2", "max(x, 0)"] {
        let found = scan(text);
        assert!(found.interval && found.roots.is_empty(), "{text}: {found:?}");
    }
    let mixed = scan("(floor(x) - 2)*(x + 5)");
    assert!(mixed.interval && mixed.roots == [-5.0], "{mixed:?}");
    for text in ["(cos(x) - x)^10", "x^20", "sin(5x)", "floor(x) - 0.5"] {
        assert!(!scan(text).interval, "{text}");
    }
}
