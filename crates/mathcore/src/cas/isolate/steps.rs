//! One undo applied to every case, with the conditions it needs (C4d).

use std::cmp::Ordering;

use super::inverses::{inverse, periodic};
use super::undoing::Undo;
use super::{
    Case, Isolated, MAX_CASES, add, compare, div, every_other, exact_log, exp_of, fold, ln_of, log_to_base,
    mul, negative_base, number, power, sign, sub,
};
use crate::cas::simplify::decided;
use crate::exact::Rational;
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{BinOp, Condition, Expr, Func, MAX_DEPTH, Rel, depth, free_vars};

/// `undo` applied to every case; false when it can't be (a second periodic step).
pub(super) fn apply(found: &mut Isolated, undo: &Undo, x: &str) -> Result<bool> {
    let families = match undo {
        Undo::Periodic(_) => true,
        Undo::NegativeBase(c) => found.cases.iter().any(|case| every_other(c, &case.root)),
        Undo::Minus(_)
        | Undo::Plus(_)
        | Undo::From(_)
        | Undo::Negate
        | Undo::Over(_)
        | Undo::Times(_)
        | Undo::Into(_)
        | Undo::Power(_)
        | Undo::Root(_)
        | Undo::Cube
        | Undo::Exponential(_)
        | Undo::Log
        | Undo::Abs
        | Undo::Inverse(_) => false,
    };
    if families {
        if found.integer.is_some() {
            return Ok(false);
        }
        found.integer = Some(if x == "n" { "k" } else { "n" }.to_string());
    }
    if let Undo::Over(c) = undo
        && !free_vars(c).is_empty()
        && decided(&Condition::NonZero(c.clone())) != Some(true)
    {
        found.divisors.push(c.clone());
    }
    let n = found.integer.clone();
    let mut cases = Vec::new();
    let mut non_real = Vec::new();
    for case in std::mem::take(&mut found.cases) {
        let mut needs = Needs::default();
        let next = undo_one(undo, case.root.clone(), n.as_deref(), &mut needs);
        if needs.unknown {
            return Ok(false);
        }
        found.not_real |= needs.not_real;
        found.unlisted_non_real |= needs.unlisted_non_real && !needs.fails;
        if needs.fails {
            continue;
        }
        for (root, own) in next {
            match settled(&case, &needs, root, own)? {
                Some(settled) => cases.push(settled),
                // a case's own condition (t < 0 for −(−t)^(1/3)) is a sign, and fails only
                // for a t known not to be real (t = i)
                None => found.not_real = true,
            }
        }
        // the cube roots in ℂ of a power that was undone: only with a plain answer to
        // carry them (no family in n, which the pair would need its own of)
        if found.integer.is_some() && !needs.complex.is_empty() {
            found.unlisted_non_real = true;
        } else {
            for (root, own) in std::mem::take(&mut needs.complex) {
                non_real.extend(settled(&case, &needs, root, own)?);
            }
        }
    }
    // the non-real roots listed so far go through the same step when it's plain algebra
    // (adding, multiplying by a number: i stays i); any other step would need a function of
    // a non-real number, which isn't worked out: they're dropped and the answer says so
    for case in std::mem::take(&mut found.non_real) {
        let mut needs = Needs::default();
        let next = match undo {
            Undo::Minus(_)
            | Undo::Plus(_)
            | Undo::From(_)
            | Undo::Negate
            | Undo::Over(_)
            | Undo::Times(_) => undo_one(undo, case.root.clone(), None, &mut needs),
            Undo::Into(_)
            | Undo::Power(_)
            | Undo::Root(_)
            | Undo::Cube
            | Undo::Exponential(_)
            | Undo::NegativeBase(_)
            | Undo::Log
            | Undo::Abs
            | Undo::Periodic(_)
            | Undo::Inverse(_) => {
                found.unlisted_non_real = true;
                break;
            }
        };
        for (root, own) in next {
            non_real.extend(settled(&case, &needs, root, own)?);
        }
    }
    // (a power in the step just taken starts its own list; once some roots were dropped,
    // the list is left incomplete on purpose and stops)
    if found.unlisted_non_real {
        non_real.clear();
    }
    found.non_real = non_real;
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
        | Undo::NegativeBase(_)
        | Undo::Log
        | Undo::Abs
        | Undo::Periodic(_)
        | Undo::Inverse(_) => false,
    };
    if decreasing {
        cases.reverse();
        found.non_real.reverse();
    }
    found.cases = cases;
    Ok(true)
}

/// One new case of `case` after a step (`needs`: the conditions it left open) with the
/// step's `root` and its own conditions; `None` when one of those is decided false.
pub(super) fn settled(case: &Case, needs: &Needs, root: Expr, own: Vec<Condition>) -> Result<Option<Case>> {
    if own.iter().any(|c| decided(c) == Some(false)) {
        return Ok(None);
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
    Ok(Some(Case { root, conditions }))
}

/// The conditions one case's step needs, decided as they come.
#[derive(Debug, Default)]
pub(super) struct Needs {
    pub(super) open: Vec<Condition>,
    pub(super) fails: bool,
    pub(super) not_real: bool,
    pub(super) unlisted_non_real: bool,
    /// The step can't say what u is, so the equation isn't undone.
    pub(super) unknown: bool,
    /// The non-real roots a step lists beside its real ones (`power`), each with its own
    /// conditions.
    pub(super) complex: Vec<(Expr, Vec<Condition>)>,
}

impl Needs {
    pub(super) fn need(&mut self, c: Condition) {
        match decided(&c) {
            Some(true) => {}
            Some(false) => self.fails = true,
            None => self.open.push(c),
        }
    }

    /// Like `need`, but a failure means the answer would have to be non-real.
    pub(super) fn need_real(&mut self, c: Condition) {
        if decided(&c) == Some(false) {
            self.not_real = true;
        }
        self.need(c);
    }
}

/// The new sides for one case's t, each with conditions of its own (beyond `needs`).
pub(super) fn undo_one(
    undo: &Undo,
    t: Expr,
    n: Option<&str>,
    needs: &mut Needs,
) -> Vec<(Expr, Vec<Condition>)> {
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
                None => log_to_base(t, c),
            })
        }
        Undo::NegativeBase(c) => negative_base(c, &t, n, needs),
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
pub(super) fn plus_or_minus(t: Expr, r: Expr, needs: &mut Needs, real: bool) -> Vec<(Expr, Vec<Condition>)> {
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
