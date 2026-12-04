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
//! sin, cos and tan (and sec, csc, cot) give families in a whole number n (decision 4):
//! one such step per equation (a second would need a second whole number). The textbook
//! angles are exact both ways (`sines`, `tangents`): asin(1/2) = π/6, sin(π/6) = 1/2.

use std::cmp::Ordering;

use crate::cas::canon::Canon;
use crate::cas::simplify::{decided, simplify};
use crate::exact::Rational;
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{BinOp, Condition, Constant, Expr, Func, MAX_DEPTH, Rel, children, depth, size};
use crate::lang::number::Number;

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
    /// a step was periodic.
    pub integer: Option<String>,
    /// The conditions written in braces on the way to x (`x {x > 3}`, at the top of a side):
    /// they have x in them, to be checked at each root.
    pub guards: Vec<Condition>,
    /// Whether a case was dropped only because its answer would have to be non-real
    /// (sin(u) = 2, e^u = −1): roots in ℂ may exist, and weren't looked for.
    pub not_real: bool,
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
    };
    // each step goes one level down the tree: at most as many steps as it has levels
    for _ in 0..depth(node) {
        if let Expr::Var(name) = node
            && name == x
        {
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
fn occurrences(expr: &Expr, x: &str) -> usize {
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

/// One operation undone, applied to the other side t.
#[derive(Debug, Clone)]
enum Undo {
    /// u + c = t: u = t − c.
    Minus(Expr),
    /// u − c = t: u = t + c.
    Plus(Expr),
    /// c − u = t: u = c − t.
    From(Expr),
    /// −u = t.
    Negate,
    /// u·c = t: u = t/c, where c ≠ 0.
    Over(Expr),
    /// u/c = t: u = t·c (c ≠ 0 is the equation's domain).
    Times(Expr),
    /// c/u = t: u = c/t, where t ≠ 0 and c ≠ 0.
    Into(Expr),
    /// u^k = t, k whole and not 0.
    Power(i64),
    /// u^q = t, q exact and not whole (sqrt is q = 1/2): u ≥ 0, u = t^(1/q).
    Root(Rational),
    /// cbrt(u) = t: u = t³.
    Cube,
    /// c^u = t, c > 0 and c ≠ 1 (e^u when `None`): u = ln(t)/ln(c), where t > 0.
    Exponential(Option<Expr>),
    /// ln(u) = t: u = e^t.
    Log,
    /// |u| = t: u = ±t, where t ≥ 0.
    Abs,
    /// A periodic function: families in n.
    Periodic(Wave),
    /// A function undone by one other, where t is in its range.
    Inverse(Inverse),
}

/// The periodic functions undone (sec and csc go through 1/t to cos and sin).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Wave {
    Sin,
    Cos,
    Tan,
    Cot,
}

/// The functions undone by an inverse: asin(u) = t is u = sin(t), sinh(u) = t is
/// u = asinh(t), cosh(u) = t is u = ±acosh(t).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Inverse {
    Asin,
    Acos,
    Atan,
    Acot,
    Asec,
    Acsc,
    Sinh,
    Cosh,
    Tanh,
    Asinh,
    Acosh,
    Atanh,
}

/// The operation at the top of `node` as undos (sec(u) = t is 1/cos(u) = t, two), and the
/// part with x in it; `None` when it can't be undone. A guard on the way goes to `guards`.
fn undoing<'a>(node: &'a Expr, x: &str, guards: &mut Vec<Condition>) -> Option<(Vec<Undo>, &'a Expr)> {
    Some(match node {
        Expr::Neg(u) => (vec![Undo::Negate], u),
        Expr::Bin(op, a, b) => {
            let left = occurrences(a, x) > 0;
            let (inside, other) = if left { (&**a, (**b).clone()) } else { (&**b, (**a).clone()) };
            let undo = match op {
                BinOp::Add => Undo::Minus(other),
                BinOp::Sub if left => Undo::Plus(other),
                BinOp::Sub => Undo::From(other),
                BinOp::Mul => Undo::Over(other),
                BinOp::Div if left => Undo::Times(other),
                BinOp::Div => Undo::Into(other),
                BinOp::Pow if left => {
                    let q = exact(&other)?;
                    match q.to_integer().map(|k| k.to_i64()) {
                        Some(Some(k)) if k != 0 && k.abs() <= MAX_POWER => Undo::Power(k),
                        Some(_) => return None,
                        None => Undo::Root(q),
                    }
                }
                BinOp::Pow if other == Expr::Const(Constant::E) => Undo::Exponential(None),
                BinOp::Pow => {
                    // a base known not to be positive, or to be 1, can't be undone
                    let fails = |c: Condition| decided(&c) == Some(false);
                    if fails(compare(other.clone(), Rel::Greater, Expr::int(0)))
                        || fails(Condition::NonZero(sub(other.clone(), Expr::int(1))))
                    {
                        return None;
                    }
                    Undo::Exponential(Some(other))
                }
            };
            (vec![undo], inside)
        }
        Expr::Call(f, u) => (call_undos(*f)?, u),
        Expr::Guarded(value, conditions) => {
            guards.extend(conditions.iter().cloned());
            (Vec::new(), value)
        }
        Expr::Num(_)
        | Expr::Const(_)
        | Expr::Var(_)
        | Expr::Call2(..)
        | Expr::Diff(..)
        | Expr::Integrate { .. }
        | Expr::RootSum { .. } => return None,
    })
}

/// How a call is undone, if it can be.
fn call_undos(f: Func) -> Option<Vec<Undo>> {
    let inverse = |i: Inverse| vec![Undo::Inverse(i)];
    Some(match f {
        Func::Sqrt => vec![Undo::Root(Rational::new(1, 2).expect("2 isn't 0"))],
        Func::Cbrt => vec![Undo::Cube],
        Func::Exp => vec![Undo::Exponential(None)],
        Func::Ln | Func::Log => vec![Undo::Log],
        Func::Abs => vec![Undo::Abs],
        Func::Sin => vec![Undo::Periodic(Wave::Sin)],
        Func::Cos => vec![Undo::Periodic(Wave::Cos)],
        Func::Tan => vec![Undo::Periodic(Wave::Tan)],
        Func::Cot => vec![Undo::Periodic(Wave::Cot)],
        // sec(u) = t is cos(u) = 1/t
        Func::Sec => vec![Undo::Into(Expr::int(1)), Undo::Periodic(Wave::Cos)],
        Func::Csc => vec![Undo::Into(Expr::int(1)), Undo::Periodic(Wave::Sin)],
        Func::Asin => inverse(Inverse::Asin),
        Func::Acos => inverse(Inverse::Acos),
        Func::Atan => inverse(Inverse::Atan),
        Func::Acot => inverse(Inverse::Acot),
        Func::Asec => inverse(Inverse::Asec),
        Func::Acsc => inverse(Inverse::Acsc),
        Func::Sinh => inverse(Inverse::Sinh),
        Func::Cosh => inverse(Inverse::Cosh),
        Func::Tanh => inverse(Inverse::Tanh),
        Func::Asinh => inverse(Inverse::Asinh),
        Func::Acosh => inverse(Inverse::Acosh),
        Func::Atanh => inverse(Inverse::Atanh),
        Func::Sech
        | Func::Csch
        | Func::Coth
        | Func::Asech
        | Func::Acsch
        | Func::Acoth
        | Func::Floor
        | Func::Ceil
        | Func::Sign
        | Func::Gamma
        | Func::Lgamma
        | Func::Digamma
        | Func::Factorial
        | Func::Erf
        | Func::Erfc => return None,
    })
}

/// `undo` applied to every case; false when it can't be (a second periodic step).
fn apply(found: &mut Isolated, undo: &Undo, x: &str) -> Result<bool> {
    if let Undo::Periodic(_) = undo {
        if found.integer.is_some() {
            return Ok(false);
        }
        found.integer = Some(if x == "n" { "k" } else { "n" }.to_string());
    }
    let n = found.integer.clone();
    let mut cases = Vec::new();
    for case in std::mem::take(&mut found.cases) {
        let mut needs = Needs::default();
        let next = undo_one(undo, case.root, n.as_deref(), &mut needs);
        found.not_real |= needs.not_real;
        if needs.fails {
            continue;
        }
        for (root, own) in next {
            // a case's own condition (t < 0 for −(−t)^(1/3)) is a sign, and fails only for
            // a t known not to be real (t = i)
            if own.iter().any(|c| decided(c) == Some(false)) {
                found.not_real = true;
                continue;
            }
            let own: Vec<Condition> = own.into_iter().filter(|c| decided(c).is_none()).collect();
            let root = fold(root);
            if depth(&root) > MAX_DEPTH {
                return Err(MathError::new("solve: the answer got too deep"));
            }
            let mut conditions = case.conditions.clone();
            for c in needs.open.iter().chain(&own) {
                if !conditions.contains(c) {
                    conditions.push(c.clone());
                }
            }
            cases.push(Case { root, conditions });
        }
    }
    if cases.len() > MAX_CASES {
        return Err(MathError::new(format!("solve: more than {MAX_CASES} cases")));
    }
    // a decreasing step puts the cases in the opposite order
    let decreasing = match undo {
        Undo::Negate | Undo::From(_) => true,
        Undo::Over(c) | Undo::Times(c) => sign(c) == Some(Ordering::Less),
        Undo::Minus(_)
        | Undo::Plus(_)
        | Undo::Into(_)
        | Undo::Power(_)
        | Undo::Root(_)
        | Undo::Cube
        | Undo::Exponential(_)
        | Undo::Log
        | Undo::Abs
        | Undo::Periodic(_)
        | Undo::Inverse(_) => false,
    };
    if decreasing {
        cases.reverse();
    }
    found.cases = cases;
    Ok(true)
}

/// The conditions one case's step needs, decided as they come.
#[derive(Debug, Default)]
struct Needs {
    open: Vec<Condition>,
    fails: bool,
    not_real: bool,
}

impl Needs {
    fn need(&mut self, c: Condition) {
        match decided(&c) {
            Some(true) => {}
            Some(false) => self.fails = true,
            None => self.open.push(c),
        }
    }

    /// Like `need`, but a failure means the answer would have to be non-real.
    fn need_real(&mut self, c: Condition) {
        if decided(&c) == Some(false) {
            self.not_real = true;
        }
        self.need(c);
    }
}

/// The new sides for one case's t, each with conditions of its own (beyond `needs`).
fn undo_one(undo: &Undo, t: Expr, n: Option<&str>, needs: &mut Needs) -> Vec<(Expr, Vec<Condition>)> {
    let one = |e: Expr| vec![(e, Vec::new())];
    match undo {
        Undo::Minus(c) => one(sub(t, c.clone())),
        Undo::Plus(c) => one(add(t, c.clone())),
        Undo::From(c) => one(sub(c.clone(), t)),
        Undo::Negate => one(Expr::negate(t)),
        Undo::Over(c) => {
            needs.need(Condition::NonZero(c.clone()));
            one(div(t, c.clone()))
        }
        Undo::Times(c) => one(mul(t, c.clone())),
        Undo::Into(c) => {
            needs.need(Condition::NonZero(c.clone()));
            needs.need(Condition::NonZero(t.clone()));
            one(div(c.clone(), t))
        }
        Undo::Power(k) => power(*k, t, needs),
        Undo::Root(q) => {
            let rel = if q.signum() > 0 { Rel::GreaterEq } else { Rel::Greater };
            needs.need(compare(t.clone(), rel, Expr::int(0)));
            // sqrt(w)² = w, where sqrt(w) is defined
            if let Expr::Call(Func::Sqrt, w) = &t
                && *q == Rational::new(1, 2).expect("2 isn't 0")
            {
                return one((**w).clone());
            }
            one(Expr::bin(BinOp::Pow, t, number(q.recip().expect("q isn't 0"))))
        }
        // cbrt(w)³ = w
        Undo::Cube => {
            if let Expr::Call(Func::Cbrt, w) = t {
                return one(*w);
            }
            one(Expr::bin(BinOp::Pow, t, Expr::int(3)))
        }
        Undo::Exponential(base) => {
            if let Some(c) = base {
                needs.need(compare(c.clone(), Rel::Greater, Expr::int(0)));
                needs.need(Condition::NonZero(sub(c.clone(), Expr::int(1))));
            }
            needs.need_real(compare(t.clone(), Rel::Greater, Expr::int(0)));
            let Some(c) = base else { return one(ln_of(t)) };
            // log_c(c^w) = w
            if let Expr::Bin(BinOp::Pow, b, w) = &t
                && **b == *c
            {
                return one((**w).clone());
            }
            one(match exact_log(c, &t) {
                Some(k) => Expr::int(k),
                None => div(ln_of(t), Expr::call(Func::Ln, c.clone())),
            })
        }
        Undo::Log => one(exp_of(t)),
        Undo::Abs => plus_or_minus(t.clone(), t, needs, false),
        Undo::Periodic(wave) => {
            let n = n.expect("a periodic step names its whole number first");
            periodic(*wave, t, n, needs).into_iter().map(|e| (e, Vec::new())).collect()
        }
        Undo::Inverse(f) => inverse(*f, t, needs),
    }
}

/// u = ±r, r a root of t: none when t < 0 (`real`: then the answer would be non-real),
/// one when t = 0, both otherwise (under t ≥ 0 when t's sign isn't known).
fn plus_or_minus(t: Expr, r: Expr, needs: &mut Needs, real: bool) -> Vec<(Expr, Vec<Condition>)> {
    match sign(&t) {
        Some(Ordering::Less) => {
            needs.not_real |= real;
            needs.fails = true;
            Vec::new()
        }
        Some(Ordering::Equal) => vec![(Expr::int(0), Vec::new())],
        Some(Ordering::Greater) => vec![(Expr::negate(r.clone()), Vec::new()), (r, Vec::new())],
        // no exact sign, but maybe known not to be real (i ≥ 0 fails)
        None => {
            let non_negative = compare(t, Rel::GreaterEq, Expr::int(0));
            if real {
                needs.need_real(non_negative)
            } else {
                needs.need(non_negative)
            }
            vec![(Expr::negate(r.clone()), Vec::new()), (r, Vec::new())]
        }
    }
}

/// u^k = t undone: k < 0 is (1/u)^|k| (t ≠ 0); an even k gives ±t^(1/k), an odd one the
/// real root, t^(1/k) or −(−t)^(1/k) by t's sign (both, each under its sign, when that
/// isn't known).
fn power(k: i64, t: Expr, needs: &mut Needs) -> Vec<(Expr, Vec<Condition>)> {
    let t = if k < 0 {
        needs.need(Condition::NonZero(t.clone()));
        fold(div(Expr::int(1), t))
    } else {
        t
    };
    let k = k.unsigned_abs();
    let root = |t: Expr| {
        if k == 1 {
            t
        } else if k == 2 {
            Expr::call(Func::Sqrt, t)
        } else {
            Expr::bin(BinOp::Pow, t, number(Rational::new(1, i128::from(k)).expect("k ≥ 1")))
        }
    };
    if k.is_multiple_of(2) {
        let r = root(t.clone());
        return plus_or_minus(t, r, needs, true);
    }
    let negative_root = |t: Expr| Expr::negate(root(fold(Expr::negate(t))));
    match sign(&t) {
        Some(Ordering::Less) => vec![(negative_root(t), Vec::new())],
        Some(Ordering::Equal | Ordering::Greater) => vec![(root(t), Vec::new())],
        None if k == 1 => vec![(t, Vec::new())],
        None => vec![
            (negative_root(t.clone()), vec![compare(t.clone(), Rel::Less, Expr::int(0))]),
            (root(t.clone()), vec![compare(t, Rel::GreaterEq, Expr::int(0))]),
        ],
    }
}

/// The families where `wave`(u) = t: offset + period·n. sin and cos need −1 ≤ t ≤ 1; at
/// t = ±1 and 0 their two families are one.
fn periodic(wave: Wave, t: Expr, n: &str, needs: &mut Needs) -> Vec<Expr> {
    let half = Rational::new(1, 2).expect("2 isn't 0");
    if let Wave::Sin | Wave::Cos = wave {
        needs.need_real(between(Expr::int(-1), Rel::LessEq, t.clone(), Rel::LessEq, Expr::int(1)));
        if needs.fails {
            return Vec::new();
        }
    }
    let value = exact(&t);
    let is = |k: i128| value.as_ref() == Some(&Rational::integer(k));
    match wave {
        Wave::Sin if is(1) => vec![family(pi_times(half), 2, n)],
        Wave::Sin if is(-1) => vec![family(pi_times(-&half), 2, n)],
        Wave::Sin if is(0) => vec![family(Expr::int(0), 1, n)],
        Wave::Sin => {
            let a = asin_of(t);
            vec![family(a.clone(), 2, n), family(sub(pi(), a), 2, n)]
        }
        Wave::Cos if is(1) => vec![family(Expr::int(0), 2, n)],
        Wave::Cos if is(-1) => vec![family(pi(), 2, n)],
        Wave::Cos if is(0) => vec![family(pi_times(half), 1, n)],
        Wave::Cos => {
            let a = acos_of(t);
            vec![family(Expr::negate(a.clone()), 2, n), family(a, 2, n)]
        }
        Wave::Tan => vec![family(atan_of(t), 1, n)],
        Wave::Cot if is(0) => vec![family(pi_times(half), 1, n)],
        Wave::Cot => {
            needs.need(Condition::NonZero(t.clone()));
            vec![family(atan_of(fold(div(Expr::int(1), t))), 1, n)]
        }
    }
}

/// offset + period·π·n, simplified.
fn family(offset: Expr, period: i64, n: &str) -> Expr {
    let offset = simplify(&offset).expr;
    let step = simplify(&mul(mul(Expr::int(period), pi()), Expr::var(n))).expr;
    if offset == Expr::int(0) { step } else { add(offset, step) }
}

/// An inverse undone, where t is in the range of `f`.
fn inverse(f: Inverse, t: Expr, needs: &mut Needs) -> Vec<(Expr, Vec<Condition>)> {
    let half = Rational::new(1, 2).expect("2 isn't 0");
    let (zero, half_pi, minus_half_pi) = (Expr::int(0), pi_times(half.clone()), pi_times(-&half));
    let one = |e: Expr| vec![(e, Vec::new())];
    let call = |f: Func, t: Expr| Expr::call(f, t);
    let reciprocal = |v: Option<Expr>, f: Func, t: Expr| match v {
        Some(v) => div(Expr::int(1), v),
        None => call(f, t),
    };
    match f {
        Inverse::Asin => {
            needs.need(between(minus_half_pi, Rel::LessEq, t.clone(), Rel::LessEq, half_pi));
            one(sin_of(t))
        }
        Inverse::Acos => {
            needs.need(between(zero, Rel::LessEq, t.clone(), Rel::LessEq, pi()));
            one(cos_of(t))
        }
        Inverse::Atan => {
            needs.need(between(minus_half_pi, Rel::Less, t.clone(), Rel::Less, half_pi));
            one(tan_of(t))
        }
        Inverse::Acot => {
            needs.need(between(zero, Rel::Less, t.clone(), Rel::Less, pi()));
            // cot(t) = tan(π/2 − t)
            let value = multiple_of_pi(&t).and_then(|r| tangent_at(&half.checked_sub(&r)?));
            one(value.unwrap_or_else(|| call(Func::Cot, t)))
        }
        Inverse::Asec => {
            needs.need(between(zero, Rel::LessEq, t.clone(), Rel::LessEq, pi()));
            needs.need(Condition::NonZero(sub(t.clone(), half_pi)));
            let value = multiple_of_pi(&t).and_then(|r| cosine_at(&r));
            one(reciprocal(value, Func::Sec, t))
        }
        Inverse::Acsc => {
            needs.need(between(minus_half_pi, Rel::LessEq, t.clone(), Rel::LessEq, half_pi));
            needs.need(Condition::NonZero(t.clone()));
            let value = multiple_of_pi(&t).and_then(|r| sine_at(&r));
            one(reciprocal(value, Func::Csc, t))
        }
        Inverse::Sinh => one(call(Func::Asinh, t)),
        Inverse::Asinh => one(call(Func::Sinh, t)),
        Inverse::Atanh => one(call(Func::Tanh, t)),
        Inverse::Acosh => {
            needs.need(compare(t.clone(), Rel::GreaterEq, zero));
            one(call(Func::Cosh, t))
        }
        Inverse::Tanh => {
            needs.need_real(between(Expr::int(-1), Rel::Less, t.clone(), Rel::Less, Expr::int(1)));
            one(call(Func::Atanh, t))
        }
        Inverse::Cosh => {
            needs.need_real(compare(t.clone(), Rel::GreaterEq, Expr::int(1)));
            if exact(&t) == Some(Rational::ONE) {
                return one(zero);
            }
            let a = call(Func::Acosh, t);
            vec![(Expr::negate(a.clone()), Vec::new()), (a, Vec::new())]
        }
    }
}

// ---- the textbook angles --------------------------------------------------------

/// sin(r·π) at the textbook angles r in [0, 1/2]; the rest by sin(−a) = −sin(a).
fn sines() -> [(Rational, Expr); 5] {
    let q = |a: i128, b: i128| Rational::new(a, b).expect("a denominator isn't 0");
    let root_over = |m: i64, d: i64| div(Expr::call(Func::Sqrt, Expr::int(m)), Expr::int(d));
    [
        (Rational::ZERO, Expr::int(0)),
        (q(1, 6), number(q(1, 2))),
        (q(1, 4), root_over(2, 2)),
        (q(1, 3), root_over(3, 2)),
        (q(1, 2), Expr::int(1)),
    ]
}

/// tan(r·π) at the textbook angles r in [0, 1/2); the rest by tan(−a) = −tan(a).
fn tangents() -> [(Rational, Expr); 4] {
    let q = |a: i128, b: i128| Rational::new(a, b).expect("a denominator isn't 0");
    let sqrt3 = Expr::call(Func::Sqrt, Expr::int(3));
    [
        (Rational::ZERO, Expr::int(0)),
        (q(1, 6), div(sqrt3.clone(), Expr::int(3))),
        (q(1, 4), Expr::int(1)),
        (q(1, 3), sqrt3),
    ]
}

/// r in a table where the value is v or −v (then −r), by r ≥ 0.
fn angle_of(table: &[(Rational, Expr)], v: &Expr) -> Option<Rational> {
    let v = Canon::of(v)?;
    table.iter().find_map(|(r, value)| {
        if Canon::of(value)? == v {
            Some(r.clone())
        } else {
            (Canon::of(&Expr::negate(value.clone()))? == v).then(|| -r)
        }
    })
}

/// The value at r in a table, or at −r negated.
fn value_at(table: &[(Rational, Expr)], r: &Rational) -> Option<Expr> {
    let size = if r.signum() < 0 { -r } else { r.clone() };
    let (_, value) = table.iter().find(|(q, _)| *q == size)?;
    Some(if r.signum() < 0 { simplify(&Expr::negate(value.clone())).expr } else { value.clone() })
}

fn sine_at(r: &Rational) -> Option<Expr> {
    value_at(&sines(), r)
}

/// cos(r·π) = sin((1/2 − |r|)·π), for |r| ≤ 1.
fn cosine_at(r: &Rational) -> Option<Expr> {
    let size = if r.signum() < 0 { -r } else { r.clone() };
    if size > Rational::ONE {
        return None;
    }
    sine_at(&Rational::new(1, 2).expect("2 isn't 0").checked_sub(&size)?)
}

fn tangent_at(r: &Rational) -> Option<Expr> {
    value_at(&tangents(), r)
}

/// r when t = r·π, r exact.
fn multiple_of_pi(t: &Expr) -> Option<Rational> {
    exact(&div(t.clone(), pi()))
}

/// sin(t): a textbook value, or v when t is asin(v) (where asin(v) is defined, sin(asin(v))
/// = v), or else the call.
fn sin_of(t: Expr) -> Expr {
    forward(t, Func::Sin, Func::Asin, sine_at)
}

fn cos_of(t: Expr) -> Expr {
    forward(t, Func::Cos, Func::Acos, cosine_at)
}

fn tan_of(t: Expr) -> Expr {
    forward(t, Func::Tan, Func::Atan, tangent_at)
}

/// f(t) for sin, cos or tan: v when t is its inverse at v, the textbook value at r·π, or
/// else the call.
fn forward(t: Expr, f: Func, inverse: Func, at: fn(&Rational) -> Option<Expr>) -> Expr {
    if let Expr::Call(g, v) = &t
        && *g == inverse
    {
        return (**v).clone();
    }
    multiple_of_pi(&t).and_then(|r| at(&r)).unwrap_or_else(|| Expr::call(f, t))
}

fn asin_of(t: Expr) -> Expr {
    angle_of(&sines(), &t).map_or_else(|| Expr::call(Func::Asin, t), pi_times)
}

/// acos(v) = π/2 − asin(v).
fn acos_of(t: Expr) -> Expr {
    let half = Rational::new(1, 2).expect("2 isn't 0");
    match angle_of(&sines(), &t).and_then(|r| half.checked_sub(&r)) {
        Some(r) => pi_times(r),
        None => Expr::call(Func::Acos, t),
    }
}

fn atan_of(t: Expr) -> Expr {
    angle_of(&tangents(), &t).map_or_else(|| Expr::call(Func::Atan, t), pi_times)
}

// ---- small pieces -----------------------------------------------------------------

/// ln(t), with ln(e^u) = u.
fn ln_of(t: Expr) -> Expr {
    let e = Expr::Const(Constant::E);
    if t == e {
        return Expr::int(1);
    }
    if let Expr::Bin(BinOp::Pow, base, u) = &t
        && **base == e
    {
        return (**u).clone();
    }
    if let Expr::Call(Func::Exp, u) = &t {
        return (**u).clone();
    }
    Expr::call(Func::Ln, t)
}

/// e^t, with e^ln(u) = u (u > 0 where ln(u) is defined).
fn exp_of(t: Expr) -> Expr {
    if let Expr::Call(Func::Ln | Func::Log, u) = &t {
        return (**u).clone();
    }
    Expr::bin(BinOp::Pow, Expr::Const(Constant::E), t)
}

/// The whole k with c^k = t, for exact c and t > 0 (c ≠ 1): 2^x = 8 is x = 3, not
/// ln(8)/ln(2). Tried up to |k| = 64, while c^k is no bigger than t.
fn exact_log(c: &Expr, t: &Expr) -> Option<i64> {
    let (c, t) = (exact(c)?, exact(t)?);
    if c.signum() <= 0 || t.signum() <= 0 || c == Rational::ONE {
        return None;
    }
    if t == Rational::ONE {
        return Some(0);
    }
    let height = |q: &Rational| q.numer().bits() + q.denom().bits();
    let mut power = Rational::ONE;
    for k in 1..=64 {
        power = power.checked_mul(&c)?;
        if power == t {
            return Some(k);
        }
        if power.recip()? == t {
            return Some(-k);
        }
        if height(&power) > height(&t) {
            return None;
        }
    }
    None
}

/// The exact number `e` is, if it is one.
fn exact(e: &Expr) -> Option<Rational> {
    Canon::of(e)?.exact_number()
}

/// The sign of `e` when it's known exactly.
fn sign(e: &Expr) -> Option<Ordering> {
    Canon::of(e)?.exact_sign()
}

/// An exact number as itself, (3 − 1)² is 4; anything else simplified when that's strictly
/// smaller, atan(1) − 2 + 2 is atan(1) (so the next step sees the call), while
/// (ln(5) − 1)/2 stays as it reads.
fn fold(e: Expr) -> Expr {
    // past this size, working it out at every step costs too much (e^e^e^…, 99 high, took
    // tens of seconds); it's simplified once at the end (`solve.rs`)
    if size(&e) > MAX_FOLDED {
        return e;
    }
    if let Some(q) = exact(&e) {
        return number(q);
    }
    let simplified = simplify(&e).expr;
    if size(&simplified) < size(&e) { simplified } else { e }
}

fn number(q: Rational) -> Expr {
    Expr::Num(Number::Exact(q))
}

fn pi() -> Expr {
    Expr::Const(Constant::Pi)
}

/// r·π, simplified: `pi/6`, `-pi/2`, 0.
fn pi_times(r: Rational) -> Expr {
    simplify(&mul(number(r), pi())).expr
}

fn compare(a: Expr, rel: Rel, b: Expr) -> Condition {
    Condition::Compare { sides: vec![a, b], ops: vec![rel] }
}

fn between(lo: Expr, first: Rel, t: Expr, second: Rel, hi: Expr) -> Condition {
    Condition::Compare { sides: vec![lo, t, hi], ops: vec![first, second] }
}

fn add(a: Expr, b: Expr) -> Expr {
    Expr::bin(BinOp::Add, a, b)
}

fn sub(a: Expr, b: Expr) -> Expr {
    Expr::bin(BinOp::Sub, a, b)
}

fn mul(a: Expr, b: Expr) -> Expr {
    Expr::bin(BinOp::Mul, a, b)
}

fn div(a: Expr, b: Expr) -> Expr {
    Expr::bin(BinOp::Div, a, b)
}
