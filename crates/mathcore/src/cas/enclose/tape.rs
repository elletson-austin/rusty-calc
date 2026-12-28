//! Expressions in two unknowns enclosed over a box, many boxes at a time (`cas/certify/
//! plane.rs`): read once into a list of operations, each shared part once, and run over
//! `exact::Span`s.
//!
//! What a value says is about the *part* of the box where the expression is defined, as in
//! `inside.rs`: the range it takes there (an end may be infinite), or that it has no value
//! anywhere on the box; whether it has one all over; and whether it is differentiable all
//! over, which is what an existence proof needs.
//!
//! The function's domain may give the signs of some operations (u > 0 under ln u); `clip`
//! (`tape/signs.rs`) runs the list again with each cut to its side of 0, which may show that
//! a box holds no zero of anything, and nothing else (confidence.md, "Known signs clip").

use crate::cas::canon::Canon;
use crate::exact::{Dyadic, Span};
use crate::lang::cause::Cause;
use crate::lang::expr::{BinOp, Condition, Constant, Expr, Func, Func2, Rel};
use crate::lang::number::Number;

mod signs;

pub(crate) use signs::Clip;
use signs::Side;

/// The most operations in one tape.
const MAX_OPS: usize = 1500;

/// The largest whole exponent taken as repeated multiplication.
const MAX_EXPONENT: i64 = 1 << 20;

/// What a series costs beside a plain operation.
const SERIES_WORK: usize = 12;

/// An end of a range; the order is the order of the variants.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum End {
    /// −∞
    Below,
    At(Dyadic),
    /// +∞
    Above,
}

const ZERO: End = End::At(Dyadic::ZERO);

impl End {
    fn neg(self) -> End {
        match self {
            End::Below => End::Above,
            End::At(d) => End::At(d.neg()),
            End::Above => End::Below,
        }
    }

    fn of(d: i64) -> End {
        End::At(Dyadic::whole(d))
    }
}

/// Every value taken is from `lo` to `hi`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Range {
    pub lo: End,
    pub hi: End,
}

impl Range {
    const ALL: Range = Range { lo: End::Below, hi: End::Above };

    fn of(s: Span) -> Range {
        Range { lo: End::At(s.lo), hi: End::At(s.hi) }
    }

    fn maybe(s: Option<Span>) -> Range {
        s.map_or(Range::ALL, Range::of)
    }

    pub(crate) fn finite(self) -> Option<Span> {
        if let (End::At(lo), End::At(hi)) = (self.lo, self.hi) { Some(Span { lo, hi }) } else { None }
    }

    pub(crate) fn excludes_zero(self) -> bool {
        self.lo > ZERO || self.hi < ZERO
    }

    fn neg(self) -> Range {
        Range { lo: self.hi.neg(), hi: self.lo.neg() }
    }

    fn abs(self) -> Range {
        if self.lo >= ZERO {
            self
        } else if self.hi <= ZERO {
            self.neg()
        } else {
            Range { lo: ZERO, hi: self.lo.neg().max(self.hi) }
        }
    }

    fn hull(self, other: Range) -> Range {
        Range { lo: self.lo.min(other.lo), hi: self.hi.max(other.hi) }
    }

    /// The part of this from `lo` to `hi`; `None` when there is none.
    fn clipped(self, lo: End, hi: End) -> Option<Range> {
        let a = Range { lo: self.lo.max(lo), hi: self.hi.min(hi) };
        (a.lo <= a.hi).then_some(a)
    }

    fn add(self, other: Range) -> Range {
        let lo = match (self.lo, other.lo) {
            (End::At(a), End::At(b)) => a.add(b, false).map_or(End::Below, End::At),
            (_, _) => End::Below,
        };
        let hi = match (self.hi, other.hi) {
            (End::At(a), End::At(b)) => a.add(b, true).map_or(End::Above, End::At),
            (_, _) => End::Above,
        };
        Range { lo, hi }
    }

    fn mul(self, other: Range) -> Range {
        if let (Some(a), Some(b)) = (self.finite(), other.finite()) {
            return Range::maybe(a.mul(b));
        }
        // an infinite end stands for numbers as large as you like, so 0·∞ is 0
        let product = |x: End, y: End| {
            if x == ZERO || y == ZERO {
                Range { lo: ZERO, hi: ZERO }
            } else if let (End::At(x), End::At(y)) = (x, y) {
                Range::maybe(Span::point(x).mul(Span::point(y)))
            } else if (x > ZERO) == (y > ZERO) {
                Range { lo: End::Above, hi: End::Above }
            } else {
                Range { lo: End::Below, hi: End::Below }
            }
        };
        product(self.lo, other.lo)
            .hull(product(self.lo, other.hi))
            .hull(product(self.hi, other.lo))
            .hull(product(self.hi, other.hi))
    }

    /// 1/a over the part of `a` that isn't 0; `None` when there is none.
    fn recip(self) -> Option<Range> {
        if self.lo == ZERO && self.hi == ZERO {
            return None;
        }
        let of = |e: End, up: bool| match e {
            End::At(d) => Dyadic::whole(1).div(d, up).map(End::At),
            End::Below | End::Above => Some(ZERO),
        };
        Some(if self.lo >= ZERO {
            let hi = if self.lo == ZERO { None } else { of(self.lo, true) };
            Range { lo: of(self.hi, false).unwrap_or(ZERO), hi: hi.unwrap_or(End::Above) }
        } else if self.hi <= ZERO {
            self.neg().recip()?.neg()
        } else {
            Range::ALL
        })
    }

    /// A rising function end by end: `at` encloses its value at a number, `below` and
    /// `above` are its limits, taken where an end is infinite or has no enclosure.
    fn rising(self, at: impl Fn(Dyadic) -> Option<Span>, below: End, above: End) -> Range {
        let lo = match self.lo {
            End::At(d) => at(d).map_or(below, |s| End::At(s.lo)),
            End::Below | End::Above => below,
        };
        let hi = match self.hi {
            End::At(d) => at(d).map_or(above, |s| End::At(s.hi)),
            End::Below | End::Above => above,
        };
        Range { lo, hi }
    }
}

/// What is known of an expression on a box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Value {
    /// `None`: it has no value anywhere on the box.
    pub range: Option<Range>,
    /// It has a value everywhere on the box.
    pub whole: bool,
    /// It is differentiable everywhere on the box (only meant with `whole`).
    pub smooth: bool,
}

impl Value {
    pub(crate) const NOTHING: Value = Value { range: None, whole: false, smooth: false };

    pub(crate) fn of(s: Span) -> Value {
        Value { range: Some(Range::of(s)), whole: true, smooth: true }
    }

    /// Both operands' flags, and `f` of their ranges.
    fn both(a: Value, b: Value, f: impl FnOnce(Range, Range) -> Range) -> Value {
        match (a.range, b.range) {
            (Some(x), Some(y)) => {
                Value { range: Some(f(x, y)), whole: a.whole && b.whole, smooth: a.smooth && b.smooth }
            }
            (_, _) => Value::NOTHING,
        }
    }

    /// `f` of the range, where `f` gives nothing for a range wholly outside its domain.
    fn map(self, f: impl FnOnce(Range) -> Option<Range>) -> Value {
        match self.range.and_then(f) {
            Some(range) => Value { range: Some(range), ..self },
            None => Value::NOTHING,
        }
    }

    /// Defined only where `whole` says, differentiable only where `smooth` does.
    fn only(mut self, whole: bool, smooth: bool) -> Value {
        self.whole &= whole;
        self.smooth &= smooth;
        self
    }

    fn holds_zero_free(self) -> bool {
        self.whole && self.range.is_some_and(Range::excludes_zero)
    }
}

/// What a guard asks of the values before it.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Ask {
    NonZero(usize),
    Defined(usize),
    NotWhole(usize),
    /// The first above the second, `strict` or not.
    Above {
        high: usize,
        low: usize,
        strict: bool,
    },
    /// Nothing here shows it.
    Unshown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Op {
    Constant(Span),
    Unknown(usize),
    Neg(usize),
    Add(usize, usize),
    Sub(usize, usize),
    Mul(usize, usize),
    Div(usize, usize),
    /// A whole exponent.
    Powi(usize, i64),
    Power(usize, usize),
    Call(Func, usize),
    Min(usize, usize),
    Max(usize, usize),
    Guard(usize, Vec<Ask>),
}

/// Expressions in `names`, read into one list; `Slot`s say where each one's value is.
pub(crate) struct Tape {
    names: [String; 2],
    ops: Vec<Op>,
    /// Each expression known not to be below 0, and its negative.
    facts: Vec<(Canon, Canon)>,
    /// The operations a fact is about, in order.
    signs: Vec<(Slot, Side)>,
}

/// Where an expression's value is in what a run gives.
pub(crate) type Slot = usize;

impl Tape {
    pub(crate) fn new(names: [&str; 2]) -> Tape {
        Tape { names: names.map(str::to_string), ops: Vec::new(), facts: Vec::new(), signs: Vec::new() }
    }

    /// How many operations are read so far: a run up to here gives every slot below it.
    pub(crate) fn len(&self) -> usize {
        self.ops.len()
    }

    /// What a run up to `len` costs, in plain operations.
    pub(crate) fn work(&self, len: usize) -> usize {
        let series = |op: &Op| matches!(op, Op::Call(..) | Op::Power(..));
        self.ops[..len].iter().map(|op| if series(op) { SERIES_WORK } else { 1 }).sum()
    }

    fn push(&mut self, op: Op) -> Result<Slot, Cause> {
        if let Some(at) = self.ops.iter().position(|o| *o == op) {
            return Ok(at);
        }
        if self.ops.len() >= MAX_OPS {
            return Err(Cause::FunctionTooBigToProve);
        }
        self.ops.push(op);
        Ok(self.ops.len() - 1)
    }

    /// Reads `e`. Trees are at most `MAX_DEPTH` deep, so this is bounded.
    pub(crate) fn read(&mut self, e: &Expr) -> Result<Slot, Cause> {
        let before = self.ops.len();
        let at = self.operation(e)?;
        // a new operation: see whether a fact is about it
        if at >= before && !self.facts.is_empty() {
            self.note_sign(e, at);
        }
        Ok(at)
    }

    /// Reads `e`'s parts and then its own operation; it only dispatches, to keep the
    /// recursion's frames small.
    fn operation(&mut self, e: &Expr) -> Result<Slot, Cause> {
        match e {
            Expr::Num(Number::Exact(q)) => {
                let span = Span::around(q).ok_or(Cause::ProofNumbersTooBig)?;
                self.push(Op::Constant(span))
            }
            Expr::Const(Constant::Pi) => self.push(Op::Constant(Span::PI)),
            Expr::Const(Constant::E) => self.push(Op::Constant(Span::E)),
            Expr::Var(v) => {
                let at = self.names.iter().position(|n| n == v.as_str()).ok_or(Cause::NoIntervalBounds)?;
                self.push(Op::Unknown(at))
            }
            Expr::Neg(a) => {
                let a = self.read(a)?;
                self.push(Op::Neg(a))
            }
            Expr::Bin(op, a, b) => self.read_binary(*op, a, b),
            Expr::Call(f, a) => {
                if !enclosed(*f) {
                    return Err(Cause::NoIntervalBounds);
                }
                let a = self.read(a)?;
                self.push(Op::Call(*f, a))
            }
            Expr::Call2(f, a, b) => self.read_call2(*f, a, b),
            Expr::Guarded(value, conditions) => self.read_guard(value, conditions),
            Expr::Num(Number::Approx(_))
            | Expr::Const(Constant::I | Constant::Inf)
            | Expr::Diff(..)
            | Expr::Integrate { .. }
            | Expr::RootSum { .. }
            | Expr::Sum { .. }
            | Expr::Piecewise { .. } => Err(Cause::NoIntervalBounds),
        }
    }

    #[inline(never)]
    fn read_binary(&mut self, op: BinOp, a: &Expr, b: &Expr) -> Result<Slot, Cause> {
        let x = self.read(a)?;
        if op == BinOp::Pow
            && let Some(k) = whole_number(b)
        {
            return self.push(Op::Powi(x, k));
        }
        let y = self.read(b)?;
        self.push(match op {
            BinOp::Add => Op::Add(x, y),
            BinOp::Sub => Op::Sub(x, y),
            // a square is never below 0, which a product of two ranges doesn't know
            BinOp::Mul if x == y => Op::Powi(x, 2),
            BinOp::Mul => Op::Mul(x, y),
            BinOp::Div => Op::Div(x, y),
            BinOp::Pow => Op::Power(x, y),
        })
    }

    #[inline(never)]
    fn read_call2(&mut self, f: Func2, a: &Expr, b: &Expr) -> Result<Slot, Cause> {
        let (a, b) = (self.read(a)?, self.read(b)?);
        self.push(match f {
            Func2::Min => Op::Min(a, b),
            Func2::Max => Op::Max(a, b),
            Func2::Polygamma | Func2::Beta | Func2::BesselJ => return Err(Cause::NoIntervalBounds),
        })
    }

    #[inline(never)]
    fn read_guard(&mut self, value: &Expr, conditions: &[Condition]) -> Result<Slot, Cause> {
        let value = self.read(value)?;
        let mut asked = Vec::new();
        for condition in conditions {
            match condition {
                Condition::NonZero(e) => asked.push(Ask::NonZero(self.read(e)?)),
                Condition::Defined(e) => asked.push(Ask::Defined(self.read(e)?)),
                Condition::NotInteger(e) => asked.push(Ask::NotWhole(self.read(e)?)),
                Condition::Integer(_) => asked.push(Ask::Unshown),
                Condition::Compare { sides, ops } => {
                    for (pair, op) in sides.windows(2).zip(ops) {
                        let (a, b) = (self.read(&pair[0])?, self.read(&pair[1])?);
                        let (high, low, strict) = match op {
                            Rel::Greater => (a, b, true),
                            Rel::GreaterEq => (a, b, false),
                            Rel::Less => (b, a, true),
                            Rel::LessEq => (b, a, false),
                        };
                        asked.push(Ask::Above { high, low, strict });
                    }
                }
            }
        }
        self.push(Op::Guard(value, asked))
    }

    /// The first `len` slots over the box, into `values` (which it replaces from `from`,
    /// keeping those before it).
    pub(crate) fn run(&self, over: [Span; 2], from: usize, len: usize, values: &mut Vec<Value>) {
        values.truncate(from);
        for op in self.ops.iter().take(len).skip(from) {
            let value = step(op, over, values);
            values.push(value);
        }
    }
}

/// Whether `value` has a range here.
fn enclosed(f: Func) -> bool {
    match f {
        Func::Sin
        | Func::Cos
        | Func::Tan
        | Func::Cot
        | Func::Sec
        | Func::Csc
        | Func::Exp
        | Func::Ln
        | Func::Log
        | Func::Sqrt
        | Func::Cbrt
        | Func::Atan
        | Func::Asin
        | Func::Acos
        | Func::Sinh
        | Func::Cosh
        | Func::Tanh
        | Func::Abs
        | Func::Sign
        | Func::Floor
        | Func::Ceil => true,
        Func::Acot
        | Func::Asinh
        | Func::Acosh
        | Func::Atanh
        | Func::Asec
        | Func::Acsc
        | Func::Sech
        | Func::Csch
        | Func::Coth
        | Func::Asech
        | Func::Acsch
        | Func::Acoth
        | Func::Gamma
        | Func::Lgamma
        | Func::Digamma
        | Func::Factorial
        | Func::Erf
        | Func::Erfc => false,
    }
}

/// A whole number written as an exponent: `3`, `-2`.
fn whole_number(e: &Expr) -> Option<i64> {
    let k = if let Expr::Neg(a) = e {
        whole_number(a)?.checked_neg()?
    } else if let Expr::Num(Number::Exact(q)) = e {
        q.to_integer()?.to_i64()?
    } else {
        return None;
    };
    (k.abs() <= MAX_EXPONENT).then_some(k)
}

fn step(op: &Op, over: [Span; 2], values: &[Value]) -> Value {
    match op {
        Op::Constant(s) => Value::of(*s),
        Op::Unknown(at) => Value::of(over[*at]),
        Op::Neg(a) => values[*a].map(|r| Some(r.neg())),
        Op::Add(a, b) => Value::both(values[*a], values[*b], Range::add),
        Op::Sub(a, b) => Value::both(values[*a], values[*b], |x, y| x.add(y.neg())),
        Op::Mul(a, b) => Value::both(values[*a], values[*b], Range::mul),
        Op::Div(a, b) => quotient(values[*a], values[*b]),
        Op::Powi(a, k) => power_whole(values[*a], *k),
        Op::Power(a, b) => power(values[*a], values[*b]),
        Op::Call(f, a) => call(*f, values[*a]),
        Op::Min(a, b) => extremum(values[*a], values[*b], End::min),
        Op::Max(a, b) => extremum(values[*a], values[*b], End::max),
        Op::Guard(a, asked) => {
            let shown = asked.iter().all(|ask| holds(ask, values));
            values[*a].only(shown, shown)
        }
    }
}

fn holds(ask: &Ask, values: &[Value]) -> bool {
    match ask {
        Ask::NonZero(a) => values[*a].holds_zero_free(),
        Ask::Defined(a) => values[*a].whole,
        Ask::NotWhole(a) => {
            values[*a].whole && values[*a].range.and_then(Range::finite).is_some_and(no_whole_number)
        }
        Ask::Above { high, low, strict } => {
            let (high, low) = (values[*high], values[*low]);
            let (Some(h), Some(l)) = (high.range, low.range) else { return false };
            let above = if *strict { h.lo > l.hi } else { h.lo >= l.hi };
            high.whole && low.whole && above
        }
        Ask::Unshown => false,
    }
}

/// Whether no whole number is in `s`.
fn no_whole_number(s: Span) -> bool {
    s.lo.floor().is_some_and(|n| Dyadic::whole(n) != s.lo && s.hi < Dyadic::whole(n.saturating_add(1)))
}

fn quotient(a: Value, b: Value) -> Value {
    let nonzero = b.holds_zero_free();
    let inverse = b.map(Range::recip).only(nonzero, nonzero);
    Value::both(a, inverse, Range::mul)
}

/// max or min: a corner where the two may cross.
fn extremum(a: Value, b: Value, pick: fn(End, End) -> End) -> Value {
    let apart = Value::both(a, b, |x, y| x.add(y.neg())).holds_zero_free();
    let value = Value::both(a, b, |x, y| Range { lo: pick(x.lo, y.lo), hi: pick(x.hi, y.hi) });
    value.only(true, apart)
}

fn power_whole(a: Value, k: i64) -> Value {
    if k < 0 {
        let nonzero = a.holds_zero_free();
        return raised(a, k.unsigned_abs()).map(Range::recip).only(nonzero, nonzero);
    }
    raised(a, k.unsigned_abs())
}

fn raised(a: Value, k: u64) -> Value {
    a.map(|r| {
        if let Some(s) = r.finite() {
            return Some(Range::maybe(s.powi(k)));
        }
        Some(if k == 0 {
            Range { lo: End::of(1), hi: End::of(1) }
        } else if k.is_multiple_of(2) {
            let m = r.abs();
            let lo = match m.lo {
                End::At(d) => Span::point(d).powi(k).map_or(ZERO, |s| End::At(s.lo)),
                End::Below | End::Above => ZERO,
            };
            Range { lo, hi: End::Above }
        } else {
            r.rising(|d| Span::point(d).powi(k), End::Below, End::Above)
        })
    })
}

/// aᵇ for an exponent that isn't a whole number as written: e^(b·ln a) where a > 0. Over a
/// base that may be 0 or less nothing is said, but that there is no value where the base is
/// below 0 and the exponent no whole number.
fn power(a: Value, b: Value) -> Value {
    let (Some(x), Some(y)) = (a.range, b.range) else { return Value::NOTHING };
    let whole = a.whole && b.whole;
    let smooth = a.smooth && b.smooth;
    if x.lo > ZERO {
        let log = call(Func::Ln, a);
        return call(Func::Exp, Value::both(b, log, Range::mul)).only(whole, smooth);
    }
    if y.finite().is_some_and(no_whole_number) {
        // no value below 0; up to the base's top, from 0, for an exponent above 0
        if x.hi < ZERO {
            return Value::NOTHING;
        }
        if y.lo > ZERO && x.hi > ZERO {
            let top = Value { range: Some(Range { lo: x.hi, hi: x.hi }), ..a };
            let top = call(Func::Exp, Value::both(b, call(Func::Ln, top), Range::mul));
            if let Some(top) = top.range {
                return Value { range: Some(Range { lo: ZERO, hi: top.hi }), whole: false, smooth: false };
            }
        }
    }
    Value { range: Some(Range::ALL), whole: false, smooth: false }
}

fn call(f: Func, a: Value) -> Value {
    let Some(r) = a.range else { return Value::NOTHING };
    let strictly = |lo: End, hi: End| r.lo > lo && r.hi < hi;
    let within = |lo: End, hi: End| r.lo >= lo && r.hi <= hi;
    let (one, minus) = (End::of(1), End::of(-1));
    let trig = |cosine: bool| match r.finite() {
        Some(s) => Range::of(if cosine { s.cos() } else { s.sin() }),
        None => Range { lo: minus, hi: one },
    };
    let value = |range: Range| Value { range: Some(range), ..a };
    let over = |num: Range, den: Range| {
        let top = Value { range: Some(num), ..a };
        quotient(top, Value { range: Some(den), ..a })
    };
    let nonzero = r.excludes_zero();
    match f {
        Func::Sin => value(trig(false)),
        Func::Cos => value(trig(true)),
        Func::Tan => over(trig(false), trig(true)),
        Func::Cot => over(trig(true), trig(false)),
        Func::Sec => over(Range { lo: one, hi: one }, trig(true)),
        Func::Csc => over(Range { lo: one, hi: one }, trig(false)),
        Func::Exp => value(r.rising(|d| Span::point(d).exp(), ZERO, End::Above)),
        Func::Ln | Func::Log => {
            if r.hi <= ZERO {
                return Value::NOTHING;
            }
            let at = |d: Dyadic| Span::point(d).ln();
            value(r.rising(at, End::Below, End::Above)).only(r.lo > ZERO, r.lo > ZERO)
        }
        Func::Sqrt => a
            .map(|r| Some(r.clipped(ZERO, End::Above)?.rising(|d| Span::point(d).sqrt(), ZERO, End::Above)))
            .only(r.lo >= ZERO, r.lo > ZERO),
        Func::Cbrt => value(r.rising(cube_root, End::Below, End::Above)).only(true, nonzero),
        Func::Atan => value(r.rising(|d| Span::point(d).atan(), End::of(-2), End::of(2))),
        Func::Asin => a
            .map(|r| Some(r.clipped(minus, one)?.rising(arcsine, End::of(-2), End::of(2))))
            .only(within(minus, one), strictly(minus, one)),
        // acos u is asin(−u) + π/2
        Func::Acos => a
            .map(|r| {
                let turned = r.neg().clipped(minus, one)?;
                let asin = turned.rising(arcsine, End::of(-2), End::of(2));
                let quarter = Range::maybe(Span::PI.div(Span::whole(2)));
                Some(asin.add(quarter))
            })
            .only(within(minus, one), strictly(minus, one)),
        Func::Sinh => value(r.rising(|d| hyperbolic(d, false), End::Below, End::Above)),
        Func::Cosh => value(r.abs().rising(|d| hyperbolic(d, true), one, End::Above)),
        Func::Tanh => value(r.rising(hyperbolic_tangent, minus, one)),
        Func::Abs => value(r.abs()).only(true, nonzero),
        Func::Sign => {
            let sign = |e: End| End::of(if e > ZERO { 1 } else { -i64::from(e < ZERO) });
            value(Range { lo: sign(r.lo), hi: sign(r.hi) }).only(true, nonzero)
        }
        Func::Floor | Func::Ceil => {
            let round = |d: Dyadic| {
                let n = if f == Func::Floor { d.floor() } else { d.neg().floor().map(i64::wrapping_neg) };
                n.map(Span::whole)
            };
            let flat = r.finite().is_some_and(no_whole_number);
            value(r.rising(round, End::Below, End::Above)).only(true, flat)
        }
        Func::Acot
        | Func::Asinh
        | Func::Acosh
        | Func::Atanh
        | Func::Asec
        | Func::Acsc
        | Func::Sech
        | Func::Csch
        | Func::Coth
        | Func::Asech
        | Func::Acsch
        | Func::Acoth
        | Func::Gamma
        | Func::Lgamma
        | Func::Digamma
        | Func::Factorial
        | Func::Erf
        | Func::Erfc => unreachable!("`read` refuses a function with no enclosure"),
    }
}

/// ∛d, keeping its sign.
fn cube_root(d: Dyadic) -> Option<Span> {
    if d.signum() == 0 {
        return Some(Span::point(d));
    }
    let size = if d.signum() < 0 { d.neg() } else { d };
    let third = Span::point(size).ln()?.div(Span::whole(3))?.exp()?;
    Some(if d.signum() < 0 { third.neg() } else { third })
}

/// asin d for −1 ≤ d ≤ 1: atan(d/√(1 − d²)), and ±π/2 at the ends.
fn arcsine(d: Dyadic) -> Option<Span> {
    let x = Span::point(d);
    let inside = Span::whole(1).sub(x.powi(2)?)?;
    if d == Dyadic::whole(1) || d == Dyadic::whole(-1) {
        let quarter = Span::PI.div(Span::whole(2))?;
        return Some(if d.signum() < 0 { quarter.neg() } else { quarter });
    }
    x.div(inside.sqrt()?)?.atan()
}

/// sinh d, or cosh d when `even`.
fn hyperbolic(d: Dyadic, even: bool) -> Option<Span> {
    let up = Span::point(d).exp()?;
    let down = Span::point(d.neg()).exp()?;
    let both = if even { up.add(down)? } else { up.sub(down)? };
    both.div(Span::whole(2))
}

/// tanh d = 1 − 2/(e^(2d) + 1).
fn hyperbolic_tangent(d: Dyadic) -> Option<Span> {
    let twice = Span::point(d).mul(Span::whole(2))?.exp()?;
    Span::whole(1).sub(Span::whole(2).div(twice.add(Span::whole(1))?)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn over(e: &Expr, x: (i64, i64), y: (i64, i64)) -> Value {
        let mut tape = Tape::new(["x", "y"]);
        let slot = tape.read(e).expect("read");
        let span = |(a, b): (i64, i64)| Span { lo: Dyadic::whole(a), hi: Dyadic::whole(b) };
        let mut values = Vec::new();
        tape.run([span(x), span(y)], 0, tape.len(), &mut values);
        values[slot]
    }

    #[test]
    fn a_domain_may_cross_the_box() {
        let x = || Expr::var("x");
        let call = |f: Func| Expr::Call(f, Box::new(x()));
        let v = over(&call(Func::Ln), (-1, 1), (0, 1));
        assert!(!v.whole && v.range.is_some_and(|r| r.lo == End::Below));
        assert_eq!(over(&call(Func::Ln), (-2, -1), (0, 1)).range, None);
        let inverse = Expr::bin(BinOp::Div, Expr::int(1), x());
        assert!(over(&inverse, (1, 2), (0, 1)).whole);
        assert!(!over(&inverse, (-1, 1), (0, 1)).whole);
        assert!(!over(&call(Func::Abs), (-1, 1), (0, 1)).smooth);
        assert!(over(&call(Func::Abs), (1, 2), (0, 1)).smooth);
        // a square is never below 0
        let square = Expr::bin(BinOp::Mul, x(), x());
        assert_eq!(over(&square, (-1, 1), (0, 1)).range.map(|r| r.lo), Some(ZERO));
    }
}
