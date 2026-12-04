//! Hostile inputs for the display: deep and huge trees. Nothing may crash, hang or blow a
//! 1 MB stack; past the caps the display says "too big to show". Cases run on a 1 MB stack
//! with a timeout (see mathcore's tests/stress.rs).
#![allow(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "tests run cases on a small-stack thread with a timeout"
)]

use std::collections::BTreeSet;
use std::sync::mpsc;
use std::time::Duration;

use mathcore::{BinOp, Expr, MAX_DEPTH, read_syntax};
use typeset::{AtomKind, MAX_ATOMS, Math, Metrics, from_expr, from_syntax, layout};

fn on_small_stack<T: Send + 'static>(seconds: u64, work: impl FnOnce() -> T + Send + 'static) -> T {
    let (tx, rx) = mpsc::channel();
    std::thread::Builder::new()
        .stack_size(1 << 20)
        .spawn(move || {
            let _ = tx.send(work());
        })
        .expect("spawn a test thread");
    rx.recv_timeout(Duration::from_secs(seconds)).expect("finished in time (no hang, no crash)")
}

fn show(text: &str) -> Math {
    let syntax = read_syntax(text, &BTreeSet::new(), &BTreeSet::new()).expect("reads");
    from_syntax(&syntax, &BTreeSet::new())
}

fn laid_out(math: &Math) {
    let l = layout(math, 14.0, &Metrics::FIXED);
    assert!(l.width.is_finite() && l.ascent.is_finite() && l.descent.is_finite());
}

#[test]
fn deepest_nesting_of_every_kind() {
    on_small_stack(60, || {
        let n = MAX_DEPTH - 5;
        let cases = [
            format!("{}x{}", "(".repeat(n), ")".repeat(n)),
            format!("{}x{}", "sqrt(".repeat(n), ")".repeat(n)),
            format!("{}x{}", "sin(".repeat(n), ")".repeat(n)),
            format!("{}x{}", "1/(".repeat(n), ")".repeat(n)),
            format!("{}x{}", "e^(".repeat(n), ")".repeat(n)),
            format!("{}x{}", "div(".repeat(n), ")".repeat(n)),
            format!("{}1{}", "sum(".repeat(n / 4), ", n, 1, 2)".repeat(n / 4)),
            "|x|".to_string(),
        ];
        for text in cases {
            if let Ok(syntax) = read_syntax(&text, &BTreeSet::new(), &BTreeSet::new()) {
                let math = from_syntax(&syntax, &BTreeSet::new());
                laid_out(&math);
            }
        }
    });
}

#[test]
fn a_hand_built_expression_deeper_than_the_cap_is_too_big() {
    on_small_stack(60, || {
        let mut e = Expr::var("x");
        for _ in 0..(MAX_DEPTH + 50) {
            e = Expr::bin(BinOp::Add, e, Expr::int(1));
        }
        let math = from_expr(&e, &BTreeSet::new());
        assert_eq!(math, Math::TooBig);
        laid_out(&math);
        std::mem::forget(e); // dropping a tree this deep is not what's tested
    });
}

#[test]
fn a_wide_sum_is_too_big_not_slow() {
    on_small_stack(60, || {
        // balanced, so shallow: 2^12 leaves is far past the atom cap, 2^8 is fine
        fn balanced(levels: u32) -> Expr {
            if levels == 0 {
                Expr::var("x")
            } else {
                Expr::bin(BinOp::Add, balanced(levels - 1), balanced(levels - 1))
            }
        }
        assert_eq!(from_expr(&balanced(12), &BTreeSet::new()), Math::TooBig);
        let math = from_expr(&balanced(8), &BTreeSet::new());
        assert!(math.atom_count() <= MAX_ATOMS && math != Math::TooBig);
        laid_out(&math);
    });
}

#[test]
fn a_hand_built_math_past_the_caps_lays_out_as_too_big() {
    on_small_stack(60, || {
        let wide = Math::Row((0..MAX_ATOMS + 10).map(|_| Math::atom(AtomKind::Ident, "x")).collect());
        let l = layout(&wide, 14.0, &Metrics::FIXED);
        assert!(l.items.len() < 30, "one short message, not {} glyphs", l.items.len());
        let mut deep = Math::atom(AtomKind::Ident, "x");
        for _ in 0..400 {
            deep = Math::fenced(typeset::Fence::Paren, deep);
        }
        let l = layout(&deep, 14.0, &Metrics::FIXED);
        assert!(l.items.len() < 30);
        std::mem::forget(deep);
    });
}

#[test]
fn huge_matrices_and_odd_sizes_do_not_panic() {
    on_small_stack(60, || {
        let row: Vec<Math> = (0..60).map(|_| Math::atom(AtomKind::Number, "1")).collect();
        let m = Math::Matrix((0..60).map(|_| row.clone()).collect());
        laid_out(&m);
        laid_out(&Math::Matrix(vec![]));
        laid_out(&Math::Matrix(vec![vec![], vec![Math::TooBig]]));
        laid_out(&Math::Cases(vec![]));
        for size in [0.0, -3.0, f32::NAN, f32::INFINITY, 1e-30, 1e30] {
            let l = layout(&show("sqrt(x)/2 + sum(1/n^2, n, 1, x)"), size, &Metrics::FIXED);
            assert!(!l.items.is_empty());
        }
    });
}
