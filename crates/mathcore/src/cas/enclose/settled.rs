//! Whether finer precision could change what an interval said of a condition. A condition
//! over a range of t that is false fails by the range's own width, at every precision; only
//! one that fails by rounding (a cancellation, a bound very near a point) needs more bits.
//! So the two coarsest levels are compared, node by node: where every part has stayed where
//! it was, 128 and 256 bits would say the same, and they cost most of the time.

use super::{Env, Fail, LEVELS, arithmetic, call, call2, value};
use crate::exact::{Interval, Precision, Rational};
use crate::lang::expr::{Condition, Expr, Func};

/// An interval, or a failure that the finer level agrees with.
type Both = Result<(Interval, Interval), Fail>;

/// `false` for "can't say": then the finer levels are tried.
pub(super) fn settled(c: &Condition, t: &str, lo: &Expr, hi: &Expr) -> bool {
    let [first, second, ..] = LEVELS;
    let (p, q) = (Precision::new(first), Precision::new(second));
    let (Some(at_p), Some(at_q)) = (super::range_of(lo, hi, p), super::range_of(lo, hi, q)) else {
        return false;
    };
    if !agree(&at_p, &at_q) {
        return false;
    }
    let two = Two { p, q, env_p: Some((t, &at_p)), env_q: Some((t, &at_q)) };
    // `None`: a part moved
    let same = |e: &Expr| two.of(e).is_some();
    match c {
        Condition::NonZero(e) | Condition::Defined(e) => same(e),
        // how near a whole number isn't measured by the size of the ends
        Condition::NotInteger(_) | Condition::Integer(_) => false,
        Condition::Compare { sides, .. } => sides.windows(2).all(|pair| {
            let (Some(a), Some(b)) = (two.of(&pair[0]), two.of(&pair[1])) else { return false };
            let (Ok((a_p, a_q)), Ok((b_p, b_q))) = (a, b) else { return true };
            // the sides may cancel where neither moved
            p.sub(&a_p, &b_p).zip(q.sub(&a_q, &b_q)).is_some_and(|(x, y)| agree(&x, &y))
        }),
    }
}

/// Whether each end of `a` is within 1/256 of `b`'s, relative to its distance from 0.
fn agree(a: &Interval, b: &Interval) -> bool {
    let near = |x: &Rational, y: &Rational| {
        let off = x.checked_sub(y).and_then(|d| d.checked_mul(&Rational::integer(256)));
        off.is_some_and(|off| {
            let size = if y.signum() < 0 { -y } else { y.clone() };
            let off = if off.signum() < 0 { -&off } else { off };
            off <= size
        })
    };
    near(a.lo(), b.lo()) && near(a.hi(), b.hi())
}

struct Two<'a> {
    p: Precision,
    q: Precision,
    env_p: Env<'a>,
    env_q: Env<'a>,
}

impl Two<'_> {
    /// `e` at both levels; `None` when some part of it moved, or one level has a value and
    /// the other none.
    fn of(&self, e: &Expr) -> Option<Both> {
        let (x, y) = match e {
            Expr::Neg(a) => match self.of(a)? {
                Ok((x, y)) => (Ok(x.neg()), Ok(y.neg())),
                Err(why) => return Some(Err(why)),
            },
            Expr::Bin(op, a, b) => match (self.of(a)?, self.of(b)?) {
                (Ok((a_p, a_q)), Ok((b_p, b_q))) => {
                    (arithmetic(*op, &a_p, &b_p, self.p), arithmetic(*op, &a_q, &b_q, self.q))
                }
                (Err(why), _) | (_, Err(why)) => return Some(Err(why)),
            },
            // a step's value, and an inverse sine's near ±1, turn on less than the ends'
            // size: each is read again at every level
            Expr::Call(Func::Floor | Func::Ceil | Func::Sign | Func::Asin | Func::Acos, _) => return None,
            Expr::Call(f, a) => match self.of(a)? {
                Ok((x, y)) => {
                    let found = (call(*f, &x, self.p), call(*f, &y, self.q));
                    // a pole of tan and its like is a cancellation inside the call
                    let at_argument = matches!(f, Func::Ln | Func::Log | Func::Sqrt);
                    if found.0.is_err() && !at_argument {
                        return None;
                    }
                    found
                }
                Err(why) => return Some(Err(why)),
            },
            Expr::Call2(f, a, b) => match (self.of(a)?, self.of(b)?) {
                (Ok((a_p, a_q)), Ok((b_p, b_q))) => (call2(*f, &a_p, &b_p), call2(*f, &a_q, &b_q)),
                (Err(why), _) | (_, Err(why)) => return Some(Err(why)),
            },
            Expr::Num(_)
            | Expr::Const(_)
            | Expr::Var(_)
            | Expr::Diff(..)
            | Expr::Integrate { .. }
            | Expr::RootSum { .. }
            | Expr::Sum { .. }
            | Expr::Piecewise { .. }
            | Expr::Guarded(..) => (value(e, self.p, self.env_p), value(e, self.q, self.env_q)),
        };
        match (x, y) {
            (Ok(x), Ok(y)) => agree(&x, &y).then_some(Ok((x, y))),
            (Err(x), Err(y)) if x == y => Some(Err(x)),
            (Ok(_) | Err(_), Ok(_) | Err(_)) => None,
        }
    }
}
