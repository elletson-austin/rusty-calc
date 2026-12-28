//! Dual numbers: a value and its derivative in one direction (D1, docs/design/derivatives.md).
//!
//! A dual number is a + bε with ε² = 0. Evaluating f at x + uε gives f(x) + (J(x)·u)ε: the
//! value, and the derivative in direction u, exactly (to float precision), by the chain
//! rule applied as the evaluator goes. `Compiled::eval_jvp` seeds the inputs and reads both
//! parts off.
//!
//! The rules come from `diff` (decision 4): each function's derivative f′(u) is the
//! symbolic `diff(f(u), u)`, compiled once, so the calculus has one home, in
//! `cas/calculus.rs`. Written here: only what `diff` doesn't say, the jumps of `floor` and
//! `ceil`, and `min`/`max`, which `diff` refuses.

use std::collections::BTreeMap;
use std::ops::{Add, Div, Mul, Neg, Sub};
use std::sync::LazyLock;

use crate::cas::calculus::diff;
use crate::lang::expr::{Expr, Func, Func2};
use crate::numeric::compile::{Compiled, Evaluate, compile, eval_node};
use crate::numeric::scalar::{Scalar, apply, apply2};

/// a + bε: `re` the value, `du` the derivative in the direction the inputs were seeded with.
/// `moves`: whether it depends on an input that moves in that direction at all. A du of 0
/// can mean either "nothing here moves" or "it moves, at rate 0 here" (x² + y² at the
/// origin), and only the first makes a rate × du of 0 safe to drop.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Dual {
    pub(crate) re: f64,
    pub(crate) du: f64,
    moves: bool,
}

impl Dual {
    /// An input at `x`, moving at rate `u` in the direction asked for.
    pub(crate) fn seeded(x: f64, u: f64) -> Dual {
        Dual { re: x, du: u, moves: u != 0.0 }
    }

    fn of(re: f64, du: f64, moves: bool) -> Dual {
        Dual { re, du, moves }
    }
}

/// `rate · d.du`, except that what doesn't move changes nothing: 0 when `d` depends on no
/// moving input, even where the rate has no value (∂/∂y of |x| + y at x = 0 is 1, not
/// NaN). When it does move, an infinite or missing rate stays in: √ of x² + y² at the
/// origin is ∞·0, NaN, the tip of a cone, with no tangent plane.
fn moved(rate: f64, d: Dual) -> f64 {
    if d.moves { rate * d.du } else { 0.0 }
}

impl Compiled {
    /// The value at `args` and the derivative there in `direction`: (f(p), J(p)·u), by dual
    /// numbers (D1, docs/design/derivatives.md), exact to float precision. A direction of
    /// one 1 and the rest 0 gives that input's partial derivative. The derivative is NaN
    /// where there is none (a kink, a jump), or ±∞ where it's infinite (√x at 0).
    ///
    /// Panics if `args` or `direction` has the wrong length: a bug in the caller.
    #[must_use]
    pub fn eval_jvp(&self, args: &[f64], direction: &[f64]) -> (f64, f64) {
        assert_eq!(
            args.len(),
            self.inputs.len(),
            "expected {} argument(s) {:?}",
            self.inputs.len(),
            self.inputs
        );
        assert_eq!(direction.len(), args.len(), "one direction component per input");
        let mut slots = vec![Dual::constant(0.0); self.slot_count];
        for (slot, (&x, &u)) in slots.iter_mut().zip(args.iter().zip(direction)) {
            *slot = Dual::seeded(x, u);
        }
        let result = eval_node(&self.root, &mut slots);
        (result.re, result.du)
    }

    /// Every partial derivative at `args`, in input order: one `eval_jvp` per input, each
    /// along that input's axis (∇f at a point, or the row of J(p) for this output).
    #[must_use]
    pub fn gradient_at(&self, args: &[f64]) -> Vec<f64> {
        let n = self.inputs.len();
        (0..n)
            .map(|i| {
                let axis: Vec<f64> = (0..n).map(|k| if k == i { 1.0 } else { 0.0 }).collect();
                self.eval_jvp(args, &axis).1
            })
            .collect()
    }
}

impl Add for Dual {
    type Output = Dual;
    fn add(self, other: Dual) -> Dual {
        Dual::of(self.re + other.re, self.du + other.du, self.moves || other.moves)
    }
}

impl Sub for Dual {
    type Output = Dual;
    fn sub(self, other: Dual) -> Dual {
        Dual::of(self.re - other.re, self.du - other.du, self.moves || other.moves)
    }
}

impl Mul for Dual {
    type Output = Dual;
    fn mul(self, other: Dual) -> Dual {
        let du = moved(self.re, other) + moved(other.re, self);
        Dual::of(self.re * other.re, du, self.moves || other.moves)
    }
}

impl Div for Dual {
    type Output = Dual;
    fn div(self, other: Dual) -> Dual {
        let re = self.re / other.re;
        let du = moved(1.0 / other.re, self) - moved(re / other.re, other);
        Dual::of(re, du, self.moves || other.moves)
    }
}

impl Neg for Dual {
    type Output = Dual;
    fn neg(self) -> Dual {
        Dual::of(-self.re, -self.du, self.moves)
    }
}

impl Evaluate for Dual {}

impl Scalar for Dual {
    fn constant(x: f64) -> Dual {
        Dual::of(x, 0.0, false)
    }

    fn undefined() -> Dual {
        Dual::of(f64::NAN, f64::NAN, true)
    }

    fn value(self) -> f64 {
        self.re
    }

    /// a^b. With only a moving, b·a^(b−1)·a′, so a negative base works ((−2)^3); with b
    /// moving too, a^b·(b′·ln a + b·a′/a).
    fn pow(self, exponent: Dual) -> Dual {
        let (a, b) = (self, exponent);
        let re = a.re.powf(b.re);
        let moves = a.moves || b.moves;
        if !b.moves {
            // a^0 is 1 everywhere it's defined: it doesn't move, even at a = 0, so ∞·x⁰
            // changes nothing (e⁷²⁹·x⁰ once had NaN for a derivative, where `diff` has 0)
            if b.re == 0.0 {
                return Dual::of(re, 0.0, false);
            }
            return Dual::of(re, moved(b.re * a.re.powf(b.re - 1.0), a), moves);
        }
        Dual::of(re, moved(re * a.re.ln(), b) + moved(re * b.re / a.re, a), moves)
    }

    fn apply(func: Func, u: Dual) -> Dual {
        let re = apply(func, u.re);
        if !u.moves {
            return Dual::of(re, 0.0, false);
        }
        let rate = match func {
            // 0 between whole numbers; at a jump, none (decision 5; `diff` can't say it)
            Func::Floor | Func::Ceil if u.re == u.re.floor() => f64::NAN,
            _ => DERIVATIVES.of(func).eval(&[u.re]),
        };
        Dual::of(re, rate * u.du, true)
    }

    fn apply2(func: Func2, a: Dual, b: Dual) -> Dual {
        let re = apply2(func, a.re, b.re);
        let du = match func {
            Func2::Min | Func2::Max => {
                let first = if func == Func2::Min { a.re < b.re } else { a.re > b.re };
                if a.re == b.re {
                    // a tie: the common derivative if there is one, otherwise a kink
                    if a.du == b.du { a.du } else { f64::NAN }
                } else if first {
                    a.du
                } else {
                    b.du
                }
            }
            Func2::Polygamma | Func2::Beta | Func2::BesselJ => {
                let [in_a, in_b] = DERIVATIVES.of2(func);
                let rate =
                    |partial: &Option<Compiled>| partial.as_ref().map_or(f64::NAN, |p| p.eval(&[a.re, b.re]));
                moved(rate(in_a), a) + moved(rate(in_b), b)
            }
        };
        Dual::of(re, du, a.moves || b.moves)
    }
}

/// Whether a two-argument function's dual rule is its `diff` partials (true) or written in
/// `apply2` (false: `min` and `max`, which `diff` refuses). A new `Func2` must say which.
fn by_diff(func: Func2) -> bool {
    match func {
        Func2::Min | Func2::Max => false,
        Func2::Polygamma | Func2::Beta | Func2::BesselJ => true,
    }
}

/// Each function's derivative, from `diff`, compiled once. A constant table, not state,
/// like the quadrature rule.
static DERIVATIVES: LazyLock<Derivatives> = LazyLock::new(Derivatives::new);

struct Derivatives {
    /// f′(u) for each one-argument function, a function of `u`.
    one: BTreeMap<Func, Compiled>,
    /// ∂f/∂a and ∂f/∂b for each two-argument function `diff` can differentiate, functions of
    /// (a, b); `None` where it can't (polygamma and besselJ in their order).
    two: BTreeMap<Func2, [Option<Compiled>; 2]>,
}

impl Derivatives {
    fn new() -> Derivatives {
        let rate = |f: &Expr, var: &str, inputs: &[&str]| diff(f, var).and_then(|d| compile(&d, inputs)).ok();
        let one = Func::ALL
            .iter()
            .map(|&func| {
                let f = Expr::call(func, Expr::var("u"));
                let compiled = rate(&f, "u", &["u"]);
                (
                    func,
                    compiled
                        .unwrap_or_else(|| panic!("diff knows every one-argument function; not {func:?}")),
                )
            })
            .collect();
        let two = Func2::ALL
            .into_iter()
            .filter(|&func| by_diff(func))
            .map(|func| {
                let f = Expr::call2(func, Expr::var("a"), Expr::var("b"));
                (func, [rate(&f, "a", &["a", "b"]), rate(&f, "b", &["a", "b"])])
            })
            .collect();
        Derivatives { one, two }
    }

    fn of(&self, func: Func) -> &Compiled {
        self.one.get(&func).expect("the table has every Func::ALL")
    }

    fn of2(&self, func: Func2) -> &[Option<Compiled>; 2] {
        self.two.get(&func).expect("the table has every function diff can take")
    }
}
