//! The solve answer's words, in one home (O9a stage 3, docs/design/verdict.md): an answer
//! is a list of pieces, words and values. `Display` joins them as text; the app sets each
//! piece as math (crates/app/src/solved_math.rs), so the values stay `Expr`s until then and
//! the words are written only here.
//!
//! ```text
//! x = π/6 + 2πn or x = 5π/6 + 2πn {n in Z}      the app: …, n ∈ ℤ
//! no real solutions; in ℂ: x = -i or x = i
//! x = 3/(a + 1) {a + 1 ≠ 0}; for a = -1: no solutions
//! x = 1 - y; y free
//! x = 2*cos(8*pi/9) ≈ -1.87939 {a ≠ 0} or …
//! ```

use std::cmp::Ordering;
use std::fmt;

use crate::cas::solve::{Solutions, UNLISTED_NON_REAL};
use crate::cas::solve_cases::{Case, Nested};
use crate::cas::solve_spans::order;
use crate::cas::system::SystemSolutions;
use crate::lang::condition::Condition;
use crate::lang::expr::{Expr, free_vars};
use crate::lang::verdict::{NO_REAL_SOLUTIONS, NO_SOLUTIONS, Verdict};

/// One piece of an answer.
#[derive(Debug, Clone, PartialEq)]
pub enum Piece {
    /// Words, set upright: `no real solutions; in ℂ: `, `or`, `; for `.
    Words(String),
    /// `name = value`.
    Equals(String, Expr),
    /// ` ≈ -1.87939` after a long root.
    About(String),
    /// ` {a ≠ 0}`: a long root's conditions, after its decimal.
    Conditions(Vec<Condition>),
    /// A span of solutions, as the comparison x is under: `0 ≤ x ≤ 1`.
    Span(Condition),
    /// A value on its own: `every x {x ≠ 0}`'s `x {x ≠ 0}`.
    Value(Expr),
    /// `factor = 0`, a factor not solved exactly.
    Zero(Expr),
    /// The whole number the families share: ` {n in Z}` as text, `, n ∈ ℤ` as math.
    Whole(Expr),
    /// `, ` between values.
    Comma,
    Space,
}

impl fmt::Display for Piece {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Piece::Words(words) => f.write_str(words),
            Piece::Equals(name, value) => write!(f, "{name} = {value}"),
            Piece::About(decimal) => write!(f, " ≈ {decimal}"),
            Piece::Conditions(conditions) => {
                f.write_str(" ")?;
                conditions.iter().try_for_each(|c| c.fmt(f))
            }
            Piece::Span(condition) => f.write_str(&condition.inside()),
            Piece::Value(value) => value.fmt(f),
            Piece::Zero(factor) => write!(f, "{factor} = 0"),
            Piece::Whole(n) => write!(f, " {}", Condition::Integer(n.clone())),
            Piece::Comma => f.write_str(", "),
            Piece::Space => f.write_str(" "),
        }
    }
}

/// The pieces joined as text: what `Display` prints.
#[must_use]
pub fn text(pieces: &[Piece]) -> String {
    pieces.iter().map(Piece::to_string).collect()
}

fn words(text: &str) -> Piece {
    Piece::Words(text.to_string())
}

/// A verdict's pieces: what was found (by `found`), or the proof's words, or why it can't
/// tell.
#[must_use]
pub fn verdict_pieces<T>(verdict: &Verdict<T>, found: fn(&T) -> Vec<Piece>) -> Vec<Piece> {
    match verdict {
        Verdict::Found(f) => found(&f.value),
        Verdict::None(proof) => vec![Piece::Words(proof.to_string())],
        Verdict::CantTell(why) => vec![Piece::Words(why.to_string())],
    }
}

/// The `name = value` of each, with the word `or` between, and a long one's decimal after it,
/// before its conditions.
fn alternatives(name: &str, values: &[Expr], decimals: &[(Expr, String)]) -> Vec<Piece> {
    let mut pieces = Vec::new();
    for (i, value) in values.iter().enumerate() {
        if i > 0 {
            pieces.extend([Piece::Space, words("or"), Piece::Space]);
        }
        let own = decimals.iter().find(|(root, _)| root == value);
        match (own, value) {
            (Some((_, decimal)), Expr::Guarded(plain, conditions)) => pieces.extend([
                Piece::Equals(name.to_string(), (**plain).clone()),
                Piece::About(decimal.clone()),
                Piece::Conditions(conditions.clone()),
            ]),
            (own, _) => {
                pieces.push(Piece::Equals(name.to_string(), value.clone()));
                pieces.extend(own.map(|(_, decimal)| Piece::About(decimal.clone())));
            }
        }
    }
    pieces
}

/// Each case after the answer, `; for a = 0: …`; a case with cases of its own in
/// parentheses (C4j: `for a = 0: (no solutions; for b = 0: every x)`). Bounded: cases nest
/// at most `MAX_LEVELS` deep.
fn cases_pieces<T: Nested>(cases: &[Case<Verdict<T>>], found: fn(&T) -> Vec<Piece>) -> Vec<Piece> {
    let mut pieces = Vec::new();
    for case in cases {
        pieces.extend([
            words("; for "),
            Piece::Equals(case.parameter.clone(), case.value.clone()),
            words(": "),
        ]);
        if case.answer.has_cases() {
            pieces.push(words("("));
            pieces.extend(verdict_pieces(&case.answer, found));
            pieces.push(words(")"));
        } else {
            pieces.extend(verdict_pieces(&case.answer, found));
        }
    }
    pieces
}

impl Solutions {
    /// The answer's pieces: `x = -sqrt(2) or x = sqrt(2)`, `every x {x ≠ 0}`,
    /// `x = 1; not solved exactly: x^3 - x - 1 = 0`, the non-real roots after the real ones
    /// (decision 6): `no real solutions; in ℂ: x = -i or x = i`,
    /// `x = 1; in ℂ also: x = (-1 - sqrt(3)*i)/2 or x = (-1 + sqrt(3)*i)/2`; then the cases.
    #[must_use]
    pub fn pieces(&self) -> Vec<Piece> {
        let mut pieces = self.own_pieces();
        pieces.extend(cases_pieces(&self.cases, Solutions::pieces));
        pieces
    }

    /// The pieces before the cases.
    fn own_pieces(&self) -> Vec<Piece> {
        let x = &self.unknown;
        if let Some(conditions) = &self.everything {
            return vec![words("every "), Piece::Value(Expr::guarded(Expr::var(x), conditions.clone()))];
        }
        // the real solutions: the roots, then the families, which share their whole number
        let mut real = self.roots_and_spans();
        if let Some(Expr::Guarded(_, own)) = self.families.first()
            && let Some(Condition::Integer(n)) = own.last()
        {
            let without = |family: &Expr| match family {
                Expr::Guarded(value, own) => {
                    let rest: Vec<Condition> = own
                        .iter()
                        .filter(|c| !matches!(c, Condition::Integer(m) if m == n))
                        .cloned()
                        .collect();
                    Expr::guarded((**value).clone(), rest)
                }
                other => other.clone(),
            };
            let families: Vec<Expr> = self.families.iter().map(without).collect();
            if !real.is_empty() {
                real.extend([Piece::Space, words("or"), Piece::Space]);
            }
            real.extend(alternatives(x, &families, &[]));
            real.push(Piece::Whole(n.clone()));
        } else {
            // a family always ends in its whole number; one that doesn't is set as it stands
            let others = alternatives(x, &self.families, &[]);
            if !real.is_empty() && !others.is_empty() {
                real.extend([Piece::Space, words("or"), Piece::Space]);
            }
            real.extend(others);
        }
        let mut pieces: Vec<Piece> = Vec::new();
        if !self.non_real.is_empty() {
            let lead = match (real.is_empty(), self.unsolved.is_empty()) {
                (true, true) => "no real solutions; in ℂ: ",
                // the unsolved factor may have real roots
                (true, false) => "in ℂ: ",
                (false, _) => "; in ℂ also: ",
            };
            pieces.append(&mut real);
            pieces.push(words(lead));
            pieces.extend(alternatives(x, &self.non_real, &self.decimals));
        } else if real.is_empty() && self.unsolved.is_empty() {
            pieces.push(match &self.within {
                Some(range) => Piece::Words(format!("no roots in {range}")),
                None => words(if self.not_real { NO_REAL_SOLUTIONS } else { NO_SOLUTIONS }),
            });
            if !self.nonzero.is_empty() {
                let needs = self.nonzero.iter().cloned().map(Condition::NonZero).collect();
                pieces.push(Piece::Conditions(needs));
            }
        } else {
            pieces.append(&mut real);
        }
        // (with nothing listed, "no real solutions" already says roots in ℂ weren't looked for)
        if self.unlisted_non_real
            && !(self.roots.is_empty()
                && self.intervals.is_empty()
                && self.families.is_empty()
                && self.non_real.is_empty())
        {
            pieces.push(Piece::Words(format!("; {UNLISTED_NON_REAL}")));
        }
        if !self.unsolved.is_empty() {
            if !pieces.is_empty() {
                pieces.push(words("; "));
            }
            pieces.push(words("not solved exactly: "));
            for (i, factor) in self.unsolved.iter().enumerate() {
                if i > 0 {
                    pieces.push(Piece::Comma);
                }
                pieces.push(Piece::Zero(factor.clone()));
            }
            // C4h: with parameters in it there are no numeric roots to fall back on
            if self.unsolved.iter().any(|u| free_vars(u).iter().any(|v| v != x)) {
                pieces.push(words(" (numeric roots need values for the parameters)"));
            }
        }
        pieces
    }
}

impl Solutions {
    /// The real roots and spans, left to right, joined with `or`.
    fn roots_and_spans(&self) -> Vec<Piece> {
        let x = &self.unknown;
        let mut roots = self.roots.iter().peekable();
        let mut parts = Vec::new();
        for span in &self.intervals {
            while let Some(root) =
                roots.next_if(|r| span.lo.as_ref().is_some_and(|lo| order(r, &lo.at) == Some(Ordering::Less)))
            {
                parts.push(alternatives(x, std::slice::from_ref(root), &self.decimals));
            }
            parts.push(vec![Piece::Span(span.condition(x))]);
        }
        parts.extend(roots.map(|r| alternatives(x, std::slice::from_ref(r), &self.decimals)));
        parts.join(&[Piece::Space, words("or"), Piece::Space][..])
    }
}

impl SystemSolutions {
    /// The answer's pieces: `x = 2, y = 1`; `x = 1 - y; y free`; `y = 1; x free {x ≠ 0}`;
    /// a generic answer and its cases (C4i, C4k).
    #[must_use]
    pub fn pieces(&self) -> Vec<Piece> {
        match self {
            SystemSolutions::Cases { main, cases } => {
                let mut pieces = verdict_pieces(main, SystemSolutions::pieces);
                pieces.extend(cases_pieces(cases, SystemSolutions::pieces));
                pieces
            }
            SystemSolutions::Solved { values, free, conditions } => {
                let mut pieces = Vec::new();
                for (i, (name, value)) in values.iter().enumerate() {
                    if i > 0 {
                        pieces.push(Piece::Comma);
                    }
                    pieces.push(Piece::Equals(name.clone(), value.clone()));
                }
                if !free.is_empty() {
                    if !pieces.is_empty() {
                        pieces.push(words("; "));
                    }
                    pieces.push(Piece::Words(format!("{} free", free.join(", "))));
                }
                if !conditions.is_empty() {
                    let braces: String = conditions.iter().map(Condition::to_string).collect();
                    pieces.extend([Piece::Space, Piece::Words(braces)]);
                }
                pieces
            }
        }
    }
}

impl fmt::Display for Solutions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&text(&self.pieces()))
    }
}

impl fmt::Display for SystemSolutions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&text(&self.pieces()))
    }
}
