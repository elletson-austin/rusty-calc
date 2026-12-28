//! The signs a function's domain gives (docs/design/confidence.md, "Known signs clip"): under
//! ln u the domain says u > 0, so wherever the list has an operation that is u or −u, its
//! range over a box can be cut to that side of 0.
//!
//! What is cut holds only on the points of the box where the function has a value. So it may
//! show that there is no zero there, and nothing more: a zero is claimed from the uncut run,
//! which needs a value all over the box.

use crate::cas::canon::Canon;
use crate::exact::Span;
use crate::lang::expr::Expr;

use super::{End, Range, Slot, Tape, Value, ZERO, step};

/// The side of 0, 0 included, that an operation's values are on wherever the function has a
/// value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Side {
    NotBelow,
    NotAbove,
}

impl Side {
    /// Whether `r` reaches past 0 to the other side.
    fn cuts(self, r: Range) -> bool {
        match self {
            Side::NotBelow => r.lo < ZERO,
            Side::NotAbove => r.hi > ZERO,
        }
    }

    fn of(self, r: Range) -> Option<Range> {
        match self {
            Side::NotBelow => r.clipped(ZERO, End::Above),
            Side::NotAbove => r.clipped(End::Below, ZERO),
        }
    }
}

/// What the signs the domain gives do to a box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Clip {
    /// No range reaches past its side: nothing to run again.
    Uncut,
    /// A range is wholly on the other side: the box has no point of the domain.
    Empty,
    /// The values from this slot on were run again.
    From(Slot),
}

impl Tape {
    /// Takes `u` as never below 0 where the function has a value. Only for what is read
    /// afterwards.
    pub(crate) fn assume_not_below_zero(&mut self, u: &Expr) {
        let negative = Expr::Neg(Box::new(u.clone()));
        if let (Some(u), Some(negative)) = (Canon::of(u), Canon::of(&negative)) {
            self.facts.push((u, negative));
        }
    }

    #[inline(never)]
    pub(super) fn note_sign(&mut self, e: &Expr, at: Slot) {
        let Some(form) = Canon::of(e) else { return };
        for (u, negative) in &self.facts {
            if form == *u {
                self.signs.push((at, Side::NotBelow));
            }
            if form == *negative {
                self.signs.push((at, Side::NotAbove));
            }
        }
    }

    /// The first `len` slots over the box again, with every range a fact is about cut to its
    /// side of 0, into `cut`. `values` are what `run` gave. Only the ranges in `cut` mean
    /// anything, and only for the points of the box where the function has a value: they
    /// show that there is no zero, never that there is one.
    pub(crate) fn clip(&self, over: [Span; 2], len: usize, values: &[Value], cut: &mut Vec<Value>) -> Clip {
        let reaches =
            |&&(at, side): &&(Slot, Side)| at < len && values[at].range.is_some_and(|r| side.cuts(r));
        // noted in the order the operations were made
        let Some(&(from, _)) = self.signs.iter().find(reaches) else { return Clip::Uncut };
        cut.clear();
        cut.extend_from_slice(&values[..from]);
        for (at, op) in self.ops.iter().enumerate().take(len).skip(from) {
            let mut value = step(op, over, cut);
            for &(_, side) in self.signs.iter().filter(|(slot, _)| *slot == at) {
                if let Some(r) = value.range {
                    let Some(r) = side.of(r) else { return Clip::Empty };
                    value.range = Some(r);
                }
            }
            cut.push(value);
        }
        Clip::From(from)
    }
}
