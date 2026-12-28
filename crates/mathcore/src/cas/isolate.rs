//! Solving by undoing (C4d, docs/design/cas/c4-solving.md): an equation where the unknown
//! occurs once is solved by undoing its outermost operation, then the next, down to x.
//!
//! ```text
//! e^(2x + 1) = 5      2x + 1 = ln(5)      2x = ln(5) − 1       x = (ln(5) − 1)/2
//! sqrt(x) = -1        needs −1 ≥ 0, which fails                no solutions
//! sin(x) = 1/2        x = π/6 + 2πn or x = 5π/6 + 2πn          n ∈ ℤ
//! ```
//!
//! Each step says what the other side t must satisfy for a real answer: sqrt's t ≥ 0,
//! sin's −1 ≤ t ≤ 1, asin's −π/2 ≤ t ≤ π/2. It's decided exactly where it can be
//! (`decided`): when it fails the case is dropped, and when it can't be decided it stays on
//! the answer in braces. Those conditions also make every operation on the way to x
//! defined at the answer (sqrt(u) = t with t ≥ 0 gives u = t² ≥ 0), so `solve.rs` only
//! checks the equation's domain for what lies off the way: the constants, and guards
//! written in braces on the way (`Isolated::guards`).
//!
//! sin, cos and tan (and sec, csc, cot) give families in a whole number n (decision 4), as
//! (−1)^u = ±1 does:
//! one such step per equation (a second would need a second whole number). The textbook
//! angles are exact both ways (`sines`, `tangents`): asin(1/2) = π/6, sin(π/6) = 1/2.

mod angles;
pub(crate) mod coefficients;
mod exponential;
mod inverses;
mod pieces;
mod power;
mod steps;
mod undoing;

pub(crate) use angles::{acos_of, atan_of, cosine_at, multiple_of_pi, sine_at};
use angles::{asin_of, cos_of, sin_of, tan_of, tangent_at};
use exponential::{every_other, exact_log, log_to_base, negative_base, turned_over};
pub(crate) use pieces::pi_times;
use pieces::{add, between, compare, div, exact, exp_of, fold, ln_of, mul, number, pi, sign, sub};
use power::power;
use steps::{Needs, apply, plus_or_minus};
use undoing::undoing;

use crate::lang::error::Result;
use crate::lang::expr::{Condition, Expr, children, depth};

/// At most this many cases at once: each ± and each pair of families doubles them.
pub(crate) const MAX_CASES: usize = 64;

/// The largest whole power undone: u^k = t for |k| up to this (a bigger one is left).
const MAX_POWER: i64 = 1 << 16;

/// The largest other side worked out after each step (`fold`), in nodes.
const MAX_FOLDED: usize = 40;

/// What undoing found: the cases x = root, each where its conditions hold.
#[derive(Debug, Clone)]
pub(crate) struct Isolated {
    pub cases: Vec<Case>,
    /// The whole number the roots are families in (`n`, or `k` when the unknown is n), when
    /// a step needed one.
    pub integer: Option<String>,
    /// The conditions written in braces on the way to x (`x {x > 3}`, at the top of a side):
    /// they have x in them, to be checked at each root.
    pub guards: Vec<Condition>,
    /// Whether a case was dropped only because its answer would have to be non-real
    /// (sin(u) = 2, e^u = −1): roots in ℂ may exist, and weren't looked for.
    pub not_real: bool,
    /// Whether a power u^k = t (|k| ≥ 3) was undone: it has k roots in ℂ and undoing gives
    /// the real ones, so the answer must say the rest exist (non-real, not listed).
    pub unlisted_non_real: bool,
    /// What a step divided by that may be 0, a parameter's: with no case left, "none" is
    /// only for the values where it isn't (`a·2^x = 0` holds for every x at a = 0).
    pub divisors: Vec<Expr>,
    /// The roots in ℂ that aren't real, which are listed for the cube roots of a number
    /// (r·(−1 ± √3i)/2: `power`) and carried through the plain steps after it.
    pub non_real: Vec<Case>,
}

/// x = `root`, where `conditions` hold (those that couldn't be decided). `root` has the
/// whole number in it when the roots are families.
#[derive(Debug, Clone)]
pub(crate) struct Case {
    pub root: Expr,
    pub conditions: Vec<Condition>,
}

/// lhs = rhs solved for x by undoing, when x occurs once in it and every operation on the
/// way can be undone; `Ok(None)` when not.
pub(crate) fn isolate(lhs: &Expr, rhs: &Expr, x: &str) -> Result<Option<Isolated>> {
    let counts = (occurrences(lhs, x), occurrences(rhs, x));
    let (mut node, other) = if counts == (1, 0) {
        (lhs, rhs)
    } else if counts == (0, 1) {
        (rhs, lhs)
    } else {
        return Ok(None);
    };
    let mut found = Isolated {
        cases: vec![Case { root: other.clone(), conditions: Vec::new() }],
        integer: None,
        guards: Vec::new(),
        not_real: false,
        unlisted_non_real: false,
        divisors: Vec::new(),
        non_real: Vec::new(),
    };
    // each step goes one level down the tree: at most as many steps as it has levels
    for _ in 0..depth(node) {
        if let Expr::Var(name) = node
            && name == x
        {
            // a guard in braces on the way would have to be checked at each non-real root
            if !found.guards.is_empty() && !found.non_real.is_empty() {
                found.non_real.clear();
                found.unlisted_non_real = true;
            }
            return Ok(Some(found));
        }
        let Some((undos, next)) = undoing(node, x, &mut found.guards) else { return Ok(None) };
        for undo in &undos {
            if !apply(&mut found, undo, x)? {
                return Ok(None);
            }
        }
        node = next;
    }
    panic!("isolate: x wasn't reached in as many steps as the tree has levels");
}

/// How many times `x` appears in `expr`'s value: a guard's conditions don't count (they're
/// checked at the root, not undone). A loop, not a recursion.
pub(crate) fn occurrences(expr: &Expr, x: &str) -> usize {
    let mut count = 0;
    let mut stack = vec![expr];
    while let Some(e) = stack.pop() {
        if let Expr::Guarded(value, _) = e {
            stack.push(value);
        } else if let Expr::Var(name) = e
            && name == x
        {
            count += 1;
        } else {
            stack.extend(children(e));
        }
    }
    count
}
