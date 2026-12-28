//! Whether the identities have anything to do, asked in one walk before any canonical form
//! is made: of a whole expression (`has_work`) and of one sum in it (`has_work_here`).

use super::{cube_radicand, has_minus, has_parity, radicand, whole_power};
use crate::lang::expr::{BinOp, Expr, Func, children};

/// Whether there's anything an identity could apply to. A function of a Pythagorean pair
/// that can be squared once multiplied out (two calls, or one under a power), a root
/// likewise or of a power, parity's minus, or two logs of numbers to combine. A necessary
/// condition, found in one walk: a deep nest of ln x has none, and costs nothing more than
/// before.
pub(crate) fn has_work(e: &Expr) -> bool {
    let mut seen = Seen::default();
    let _ = seen.scan(e, false); // whether it has a variable: only logs' arguments ask
    seen.negated || seen.inverted || seen.meets()
}

/// `has_work` for one sum by itself, as `site` looks at it: only what's in its terms counts,
/// not what's inside a call or an exponent, which `walk` has been to already. Asked of the
/// whole nest instead, every level of `sin(sin(…))` was worked out again for nothing.
pub(super) fn has_work_here(e: &Expr) -> bool {
    let mut seen = Seen::default();
    seen.scan_here(e, false);
    seen.meets()
}

fn has_variable(e: &Expr) -> bool {
    matches!(e, Expr::Var(_)) || children(e).into_iter().any(has_variable)
}

/// The functions counted one by one: they meet only their own pair.
const COUNTED_ALONE: [Func; 6] = [Func::Tan, Func::Sec, Func::Cot, Func::Csc, Func::Sinh, Func::Cosh];

/// What `has_work` counts.
#[derive(Default)]
struct Seen {
    /// Sines and cosines, counted together: a double angle makes one of the other.
    trig: usize,
    others: [usize; COUNTED_ALONE.len()],
    /// A function with parity, of an argument with a minus in it.
    negated: bool,
    /// A function of a Pythagorean pair under a power, with no call in between.
    powered: bool,
    roots: usize,
    /// A root under a power, or of a power that comes out of it.
    root_powered: bool,
    number_logs: usize,
    /// sin, cos or tan of something with an inverse of one in it: written out it has a root,
    /// whose square the guards must be compared by.
    inverted: bool,
    /// asin, acos and atan calls.
    inverses: usize,
}

impl Seen {
    /// Whether two of what's counted can meet, or one be squared. Parity's minus isn't in it.
    fn meets(&self) -> bool {
        self.trig >= 2
            || self.others.iter().any(|&n| n >= 2)
            || self.powered
            || self.roots >= 2
            || self.root_powered
            || self.number_logs >= 2
    }

    /// Counts what's in `e`'s own terms: the calls and roots they're products of, with what's
    /// under a whole power, which multiplies out.
    fn scan_here(&mut self, e: &Expr, under_power: bool) {
        match e {
            Expr::Neg(a) => self.scan_here(a, under_power),
            Expr::Bin(BinOp::Pow, base, k) => {
                if radicand(e).or_else(|| cube_radicand(e)).is_some() {
                    self.root(base, under_power);
                } else if matches!(&**k, Expr::Num(n) if n.exact_integer().is_some()) {
                    self.scan_here(base, true);
                }
            }
            Expr::Bin(BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div, a, b) => {
                self.scan_here(a, under_power);
                self.scan_here(b, under_power);
            }
            Expr::Call(f, a) => {
                self.call(*f, a, under_power);
                if matches!(f, Func::Ln | Func::Log) && !has_variable(a) {
                    self.number_logs += 1;
                }
            }
            Expr::Num(_)
            | Expr::Const(_)
            | Expr::Var(_)
            | Expr::Call2(..)
            | Expr::Diff(..)
            | Expr::Integrate { .. }
            | Expr::RootSum { .. }
            | Expr::Sum { .. }
            | Expr::Piecewise { .. }
            | Expr::Guarded(..) => {}
        }
    }

    /// A root of `a`.
    fn root(&mut self, a: &Expr, under_power: bool) {
        self.roots += 1;
        self.root_powered |= under_power || whole_power(a).is_some_and(|(_, m)| m >= 2);
    }

    /// Counts what's in `e`; whether it has a variable.
    fn scan(&mut self, e: &Expr, under_power: bool) -> bool {
        match e {
            Expr::Var(_) => true,
            Expr::Bin(op, a, b) => {
                // √u and ∛u written as powers count as the calls do
                if let Some(u) = radicand(e).or_else(|| cube_radicand(e)) {
                    self.root(u, under_power);
                }
                let base = self.scan(a, under_power || *op == BinOp::Pow);
                let other = self.scan(b, under_power && *op != BinOp::Pow);
                base || other
            }
            Expr::Neg(a) => self.scan(a, under_power),
            Expr::Call(f, a) => {
                let before = self.inverses;
                let variable = self.scan(a, false);
                self.call(*f, a, under_power);
                self.inverted |= matches!(f, Func::Sin | Func::Cos | Func::Tan) && self.inverses > before;
                self.inverses += usize::from(matches!(f, Func::Asin | Func::Acos | Func::Atan));
                if matches!(f, Func::Ln | Func::Log) && !variable {
                    self.number_logs += 1;
                }
                variable
            }
            Expr::Num(_)
            | Expr::Const(_)
            | Expr::Call2(..)
            | Expr::Diff(..)
            | Expr::Integrate { .. }
            | Expr::RootSum { .. }
            | Expr::Sum { .. }
            | Expr::Piecewise { .. }
            | Expr::Guarded(..) => {
                // every child counted: no `any`, which would stop at the first variable
                children(e).into_iter().fold(false, |found, child| self.scan(child, false) | found)
            }
        }
    }

    fn call(&mut self, f: Func, a: &Expr, under_power: bool) {
        self.negated |= has_parity(f) && has_minus(a);
        if matches!(f, Func::Sin | Func::Cos) {
            self.trig += 1;
            self.powered |= under_power;
        }
        if let Some(i) = COUNTED_ALONE.iter().position(|&g| g == f) {
            self.others[i] += 1;
            self.powered |= under_power;
        }
        if matches!(f, Func::Sqrt | Func::Cbrt) {
            self.root(a, under_power);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exact::Rational;
    use crate::lang::number::Number;

    // trees built directly: parsing is the top's, and `cas/` may not use it (tests/layers.rs)
    fn x() -> Expr {
        Expr::var("x")
    }

    fn to_the_one_over(a: Expr, n: i128) -> Expr {
        let exponent = Number::Exact(Rational::new(1, n).expect("n isn't 0"));
        Expr::bin(BinOp::Pow, a, Expr::Num(exponent))
    }

    #[test]
    fn only_what_is_in_the_sum_itself_counts() {
        let one_plus = |a: Expr| Expr::bin(BinOp::Add, Expr::int(1), a);
        let squared = |a: Expr| Expr::bin(BinOp::Pow, a, Expr::int(2));
        let sin = |a: Expr| Expr::call(Func::Sin, a);
        let ln = |k: i64| Expr::call(Func::Ln, Expr::int(k));

        // the whole nest has two of a kind, each level only one
        for f in [Func::Sin, Func::Tan, Func::Sqrt, Func::Ln] {
            let nest = one_plus(Expr::call(f, one_plus(Expr::call(f, Expr::int(2)))));
            assert!(has_work(&nest) && !has_work_here(&nest), "{nest}");
        }
        let inside = Expr::call(Func::Cos, squared(sin(x())));
        assert!(!has_work_here(&inside), "{inside}");

        for work in [
            one_plus(squared(sin(x()))),
            Expr::bin(BinOp::Mul, x(), squared(one_plus(Expr::call(Func::Cosh, x())))),
            Expr::bin(BinOp::Div, sin(one_plus(x())), Expr::Neg(Box::new(sin(x())))),
            Expr::bin(BinOp::Sub, ln(2), ln(3)),
            squared(Expr::call(Func::Sqrt, x())),
            Expr::call(Func::Cbrt, squared(x())),
            to_the_one_over(squared(x()), 2),
            to_the_one_over(squared(x()), 3),
        ] {
            assert!(has_work_here(&work), "{work}");
        }
    }
}
