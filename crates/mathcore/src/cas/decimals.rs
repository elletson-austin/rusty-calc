//! The decimals beside an answer's long roots (docs/design/cas/c4-solving.md, "Decimals
//! beside long roots"): `x = 2*cos(8*pi/9) ≈ -1.87939`. The exact form stays the answer;
//! the number says how big it is. Its six digits are right: they come from an interval
//! around the root (`enclose.rs`), narrowed until both ends round to the same number.

use crate::cas::enclose::{MAX_SERIES, over, series};
use crate::cas::solve::Solutions;
use crate::exact::{Interval, Precision, Rational};
use crate::lang::expr::{BinOp, Constant, Expr, children, format_number, rounded_to_six, size};
use crate::lang::verdict::Verdict;

/// A real root with this many nodes is long: every root the cubic formula writes with a cube
/// root or a cosine of a fraction of π (`2*cos(8*pi/9)` has 8), and no quadratic's
/// (`(1 + sqrt(5))/2` has 6) unless its coefficients are roots themselves.
const LONG: usize = 8;

/// The same for a root that isn't real, which is two real numbers.
const LONG_NON_REAL: usize = 2 * LONG;

/// The precisions (bits) tried in turn; roots whose digits the last can't settle get none.
const LEVELS: [u64; 4] = [32, 64, 128, 256];

/// `solutions` with the decimals of its long roots, and of those in its special cases (which
/// nest at most `MAX_LEVELS` deep).
#[must_use]
pub(crate) fn with_decimals(solutions: Solutions) -> Solutions {
    let mut decimals = beside(&solutions.roots, LONG);
    decimals.extend(beside(&solutions.non_real, LONG_NON_REAL));
    let mut cases = solutions.cases;
    for case in &mut cases {
        if let Verdict::Found(found) = &mut case.answer {
            let plain = std::mem::replace(&mut found.value, Solutions::none(&solutions.unknown));
            found.value = with_decimals(plain);
        }
    }
    Solutions { decimals, cases, ..solutions }
}

/// Each of `roots` that isn't a fraction with its decimals, when one of them is `long`: beside
/// one number the others are easier to place with theirs. None otherwise.
fn beside(roots: &[Expr], long: usize) -> Vec<(Expr, String)> {
    if !roots.iter().any(|root| size(root) >= long) {
        return Vec::new();
    }
    roots.iter().filter_map(|root| Some((root.clone(), decimal(root)?))).collect()
}

/// `e` to six significant digits, `-1.87939` or `0.341164 - 1.16154i`. `None` for one that is
/// exactly a fraction (or a + b*i of them), and for one that can't be enclosed: with a
/// parameter or a condition in it, or too costly.
fn decimal(e: &Expr) -> Option<String> {
    let real = !holds_i(e);
    if series(e) > MAX_SERIES || !(real || affine_in_i(e)) {
        return None;
    }
    LEVELS.iter().find_map(|&bits| {
        let p = Precision::new(bits);
        // a + b*i is a at i = 0, and b more at i = 1
        let at = |i: Rational| over(e, p, Constant::I.name(), &Interval::point(i)).ok();
        let a = at(Rational::ZERO)?;
        if real {
            return if is_point(&a) { None } else { rounded(&a).map(format_number) };
        }
        let b = p.sub(&at(Rational::ONE)?, &a)?;
        if is_point(&a) && is_point(&b) {
            return None;
        }
        let (a, b) = (rounded(&a)?, rounded(&b)?);
        if a == 0.0 {
            return Some(format!("{}i", format_number(b)));
        }
        let sign = if b < 0.0 { "-" } else { "+" };
        Some(format!("{} {sign} {}i", format_number(a), format_number(b.abs())))
    })
}

fn is_point(v: &Interval) -> bool {
    v.lo() == v.hi()
}

/// The number both ends of `v` round to, if it is one.
fn rounded(v: &Interval) -> Option<f64> {
    let (lo, hi) = (rounded_to_six(v.lo().to_f64()), rounded_to_six(v.hi().to_f64()));
    (lo == hi).then_some(lo)
}

fn holds_i(e: &Expr) -> bool {
    matches!(e, Expr::Const(Constant::I)) || children(e).into_iter().any(holds_i)
}

/// Whether `e` is a + b*i as it stands: i only added, subtracted, or multiplied or divided by
/// what has none.
fn affine_in_i(e: &Expr) -> bool {
    match e {
        Expr::Const(Constant::I) => true,
        Expr::Neg(a) => affine_in_i(a),
        Expr::Bin(BinOp::Add | BinOp::Sub, a, b) => affine_in_i(a) && affine_in_i(b),
        Expr::Bin(BinOp::Mul, a, b) => (affine_in_i(a) && !holds_i(b)) || (!holds_i(a) && affine_in_i(b)),
        Expr::Bin(BinOp::Div, a, b) => affine_in_i(a) && !holds_i(b),
        Expr::Bin(BinOp::Pow, ..)
        | Expr::Num(_)
        | Expr::Const(Constant::Pi | Constant::E)
        | Expr::Var(_)
        | Expr::Call(..)
        | Expr::Call2(..)
        | Expr::Diff(..)
        | Expr::Integrate { .. }
        | Expr::RootSum { .. }
        | Expr::Sum { .. }
        | Expr::Piecewise { .. }
        | Expr::Guarded(..) => !holds_i(e),
    }
}
