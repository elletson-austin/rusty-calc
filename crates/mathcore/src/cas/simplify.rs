//! Simplifying (docs/design/cas/c1-canon.md, C1d): into the canonical form and back, remembering what
//! disappeared.
//!
//! ```text
//! simplify(x^2/x)          →  x    {x ≠ 0}
//! simplify(ln(x) - ln(x))  →  0    {x > 0}
//! simplify(1/x + 1/x)      →  2/x  (nothing lost: no guards)
//! ```
//!
//! The canonical form cancels like a textbook does, so it can fill a hole (x/x is 1, but
//! x/x isn't defined at 0). The **guards** say what the input needed that the result no
//! longer does: every piece of the input that must be defined (a denominator, a call like
//! ln or sqrt, a condition already written in braces: `canon::Piece`), minus those still in
//! the result. Each is a `Condition`, printed after the result in Desmos's braces; the same
//! conditions a guarded expression carries (C2c′), so a printed result reads back as itself.
//!
//! A drawn result keeps its holes without needing the guards: `simplify_keeping_holes`
//! (what `diff` gives) is the simplified tree only when nothing was lost, and otherwise the
//! tree as it was, which is undefined in the same places on its own.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::cas::canon::{Canon, Piece, add_implied};
use crate::cas::enclose;
use crate::cas::identities;
use crate::cas::poly::Poly;
use crate::cas::rational;
use crate::exact::Rational;
use crate::lang::expr::{BinOp, Condition, Expr, Func, Rel, children, free_vars, size};
use crate::lang::number::Number;

/// An expression simplified, and what it must still satisfy to mean the same as before.
#[derive(Debug, Clone, PartialEq)]
pub struct Simplified {
    pub expr: Expr,
    /// In order: the nonzero ones, then the defined ones, then those written in braces,
    /// each in canonical order.
    pub guards: Vec<Condition>,
}

impl Simplified {
    /// As one expression: the result with its guards (`x {x ≠ 0}`), which reads back as
    /// the same `Simplified`.
    #[must_use]
    pub fn to_expr(&self) -> Expr {
        Expr::guarded(self.expr.clone(), self.guards.clone())
    }
}

/// `expr` in canonical form, with its guards. Unchanged, with no guards, when it has no
/// canonical form (a number past what can be worked out) or that would print too deep.
/// Common polynomial factors cancel (`(x^2 - 1)/(x - 1)` is `x + 1 {x - 1 ≠ 0}`), and the
/// expanded form is taken when it's strictly smaller (`x*(y + 1) - x*y` is `x`): C2d.
#[must_use]
pub fn simplify(expr: &Expr) -> Simplified {
    simplified(expr, Form::Smallest).unwrap_or_else(|| Simplified { expr: expr.clone(), guards: Vec::new() })
}

/// Like `simplify`, but never swapping in the expanded form: what `show` gives a line that
/// asks for a form itself, `factor(…)` or `expand(…)` (C2 decision 12).
#[must_use]
pub fn simplify_keeping_form(expr: &Expr) -> Simplified {
    simplified(expr, Form::AsItIs).unwrap_or_else(|| Simplified { expr: expr.clone(), guards: Vec::new() })
}

/// Whether simplifying may swap in the expanded form.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Form {
    /// The expanded form when it has fewer nodes (C2 decision 6).
    Smallest,
    AsItIs,
}

/// The simplified tree with its guards in it (`1 {x ≠ 0}`, C2c′), so a plot of it keeps
/// every hole; `expr` as it is if that would be too deep.
pub(crate) fn simplify_keeping_holes(expr: Expr) -> Expr {
    let simplified = simplify(&expr).to_expr();
    if crate::lang::expr::depth(&simplified) > crate::lang::expr::MAX_DEPTH { expr } else { simplified }
}

fn simplified(expr: &Expr, form: Form) -> Option<Simplified> {
    // A sum with a symbolic bound (one with a free variable: it can't be counted) becomes
    // its closed form where `sums::closed_form` finds one (cas/sums.rs, Step 7a's "later");
    // one with whole-number bounds is untouched, so its counted answer never churns.
    let expr = &crate::cas::sums::rewrite(expr);
    let expr = &decided_pieces(expr);
    let mut before = BTreeSet::new();
    let canon = Canon::of_noting(expr, &mut before)?;
    let canon = cancelled(&canon).unwrap_or(canon);
    let mut result = weighed(&canon, form)?;
    // sin² + cos² = 1 where that's smaller still (C5); not for a line that asks for a form.
    // What's left is cancelled and weighed against its expanded form again.
    if form == Form::Smallest {
        for _ in 0..MAX_REDUCTIONS {
            let Some(reduced) = identities::applied(&result) else { break };
            let canon = Canon::of(&reduced)?;
            let canon = cancelled(&canon).unwrap_or(canon);
            let again = weighed(&canon, form)?;
            if again == result {
                break;
            }
            result = again;
        }
    }
    let guards = lost(&before, &result, identities::has_work(expr))?;
    Some(Simplified { expr: result, guards })
}

/// The most times the identities are applied, each followed by cancelling and expanding.
const MAX_REDUCTIONS: usize = 4;

/// The largest expression (in nodes) whose nested fractions are unfolded: unfolding multiplies
/// out, and the integrator simplifies deep nests many times over.
const MAX_UNNEST_NODES: usize = 60;

/// `smallest`, or the form over one denominator where something cancels there and that's
/// smaller still (`x/(x - 1) - 1/(x - 1)` is 1), or with its nested fractions written as one
/// where that's no bigger (`1/(1 + 1/x)` is `x/(x + 1)`); not for a line that asks for a form.
fn weighed(canon: &Canon, form: Form) -> Option<Expr> {
    let result = combined_or_smallest(canon, form)?;
    if form == Form::Smallest
        && size(&result) <= MAX_UNNEST_NODES
        && let Some(flat) = rational::unnested(canon)
    {
        let flat = cancelled(&flat).unwrap_or(flat);
        if let Some(flat) = combined_or_smallest(&flat, form)
            && size(&flat) <= size(&result)
        {
            return Some(flat);
        }
    }
    Some(result)
}

/// `smallest`, or the sum over one denominator where something cancels there and that's
/// smaller still.
fn combined_or_smallest(canon: &Canon, form: Form) -> Option<Expr> {
    let result = smallest(canon, form)?;
    if form == Form::Smallest
        && let Some(combined) = rational::combined(canon)
        && let Some(combined) = smallest(&combined, form)
        && size(&combined) < size(&result)
    {
        return Some(combined);
    }
    Some(result)
}

/// `canon` as an expression, or its expanded form when that's allowed and strictly smaller.
fn smallest(canon: &Canon, form: Form) -> Option<Expr> {
    let result = canon.to_expr()?;
    if form == Form::Smallest
        && let Ok(expanded) = canon.expanded()
        && let Some(expanded) = expanded.to_expr()
        && size(&expanded) < size(&result)
    {
        return Some(expanded);
    }
    Some(result)
}

// ---- cancelling common factors (C2d) ----------------------------------------

/// `c` with the common polynomial factors of each term's numerator and denominator
/// divided out: in each term, the factors above and below the bar that are polynomials in
/// the same one atom are multiplied out, and their gcd (`Poly::gcd`) divides both. Only the
/// common part goes; the rest keeps its written form (`(x^3 - x)/(x^2 - 2x + 1)` is
/// `(x^2 + x)/(x - 1)`). `None` when nothing cancels (or a number overflows). Bounded by
/// `Poly`'s degree limit and expanding's work limit; past them, nothing cancels.
fn cancelled(c: &Canon) -> Option<Canon> {
    let mut changed = false;
    let mut terms = Vec::new();
    for (coefficient, factors) in c.term_views() {
        let term = match cancelled_term(&factors) {
            Some(factors) => {
                changed = true;
                Canon::product(coefficient, &factors)?
            }
            None => Canon::product(coefficient, &factors)?,
        };
        terms.push(term);
    }
    if !changed {
        return None;
    }
    Canon::sum(&terms)
}

/// One term's factors with each atom's common part cancelled, then what's common in several
/// variables (`rational::common_cancelled`), and one atom again in what that leaves; `None` if
/// nothing is.
fn cancelled_term(factors: &[(Canon, i64)]) -> Option<Vec<(Canon, i64)>> {
    let one = cancelled_one_atom(factors);
    let several = rational::common_cancelled(one.as_deref().unwrap_or(factors));
    // its quotients can be a one-variable fraction that the first pass couldn't see, written
    // there in another atom ((2x - 1)^4 over (2x - 1)^2 multiplied out is a cubic over 2x - 1)
    match several {
        Some(several) => cancelled_one_atom(&several).or(Some(several)),
        None => one,
    }
}

/// One term's factors with each atom's common part cancelled, or `None` if none does.
fn cancelled_one_atom(factors: &[(Canon, i64)]) -> Option<Vec<(Canon, i64)>> {
    // each factor that is a polynomial in one atom, by that atom
    let mut by_atom: BTreeMap<Canon, Vec<usize>> = BTreeMap::new();
    for (i, (f, _)) in factors.iter().enumerate() {
        if let Some(atom) = the_atom(f) {
            by_atom.entry(atom).or_default().push(i);
        }
    }
    let mut kept: Vec<Option<(Canon, i64)>> = factors.iter().cloned().map(Some).collect();
    let mut added = Vec::new();
    for (atom, indices) in by_atom {
        let side = |up: bool| -> Vec<(Canon, i64)> {
            indices
                .iter()
                .map(|&i| factors[i].clone())
                .filter(|(_, k)| (*k > 0) == up)
                .map(|(f, k)| (f, k.abs()))
                .collect()
        };
        let (ups, downs) = (side(true), side(false));
        if ups.is_empty() || downs.is_empty() {
            continue;
        }
        let poly = |fs: &[(Canon, i64)]| {
            let c = Canon::product(Number::int(1), fs)?.expanded_on_top().ok()?;
            Poly::of(&c, &atom)
        };
        let (Some(top), Some(bottom)) = (poly(&ups), poly(&downs)) else { continue };
        let Some(g) = top.gcd(&bottom).filter(|g| g.degree().is_some_and(|d| d > 0)) else { continue };
        let (Some((top, _)), Some((bottom, _))) = (top.div_rem(&g), bottom.div_rem(&g)) else { continue };
        let (Some(top), Some(bottom)) = (top.to_canon(&atom), bottom.to_canon(&atom)) else { continue };
        for &i in &indices {
            kept[i] = None;
        }
        added.push((top, 1));
        added.push((bottom, -1));
    }
    if added.is_empty() {
        return None;
    }
    Some(kept.into_iter().flatten().chain(added).collect())
}

/// The one atom `f` is a polynomial in: `f` itself when it's an atom alone, or the one
/// atom of a sum that is a polynomial in it. `None` otherwise.
fn the_atom(f: &Canon) -> Option<Canon> {
    if f.is_polynomial_atom() {
        return Some(f.clone());
    }
    let views = f.term_views();
    let atoms: BTreeSet<&Canon> = views.iter().flat_map(|(_, fs)| fs.iter().map(|(a, _)| a)).collect();
    let mut atoms = atoms.into_iter();
    let (Some(atom), None) = (atoms.next(), atoms.next()) else { return None };
    (atom.is_polynomial_atom() && Poly::of(f, atom).is_some()).then(|| atom.clone())
}

/// `result`, worked out from `input`, with the conditions `input` needed that `result` no
/// longer does (C2c′): what `expand` and `factor` give, so a hole Canon filled stays a hole.
/// `result` as it is when that can't be worked out.
pub(crate) fn keeping_domain(input: &Expr, result: Expr) -> Expr {
    let mut before = BTreeSet::new();
    match Canon::of_noting(input, &mut before)
        .and_then(|_| lost(&before, &result, identities::has_work(input)))
    {
        Some(conditions) => Expr::guarded(result, conditions),
        None => result,
    }
}

/// Where `expr` is defined, as conditions: every piece it needs (a denominator ≠ 0, ln's
/// argument > 0, a guard it carries), as `simplify` would print them. `x^2/x` → `{x ≠ 0}`.
/// What a solution must satisfy (C4). `None` when `expr` has no canonical form.
pub(crate) fn domain(expr: &Expr) -> Option<Vec<Condition>> {
    let mut pieces = BTreeSet::new();
    Canon::of_noting(expr, &mut pieces)?;
    lost(&pieces, &Expr::int(0), identities::has_work(expr)) // a number needs nothing, so every piece is lost
}

/// The pieces in `before` that `result` doesn't need, as conditions. `identities`: whether the
/// input has anything an identity could apply to (`identities::has_work`), so its pieces are
/// compared with them applied.
fn lost(before: &BTreeSet<Piece>, result: &Expr, identities: bool) -> Option<Vec<Condition>> {
    let mut after = BTreeSet::new();
    Canon::of_noting(result, &mut after)?;
    // nothing lost as written, nothing lost: a piece in both is written the same way in both.
    // Every level of a deep derivative ends here. What the pieces imply, and their normal
    // forms, are work per piece: only when that didn't settle it
    if before.is_subset(&after) {
        return Some(Vec::new());
    }
    add_implied(&mut after);
    if before.is_subset(&after) {
        return Some(Vec::new());
    }
    // a nonzero piece already says it's defined: such a defined piece is dropped first
    let both = [before, &after];
    let (before, after) = (normalized(before, both, identities), normalized(&after, both, identities));
    // a result with no value anywhere (1/0) needs no condition that says so again
    let nowhere = after.iter().any(|p| condition_of(p).is_some_and(|c| fails_everywhere(&c)));
    let mut guards = Vec::new();
    for piece in before.difference(&after) {
        let guard = condition_of(piece)?;
        // √v ≥ 0 says nothing beside v ≥ 0 (what a (√√x)² leaves)
        let redundant = always_holds(&guard)
            || said_by_root(piece, &before, &after)
            || identities::said_by_twin(piece, &before, &after)
            || (nowhere && fails_everywhere(&guard))
            || root_at_least_0(piece).is_some_and(|p| before.contains(&p) || after.contains(&p));
        if !redundant && !guards.contains(&guard) {
            guards.push(guard);
        }
    }
    Some(guards)
}

/// Whether `piece` says what another does, of −1 ≤ u ≤ 1 and the conditions of √(1 − u²),
/// which trig of asin and acos is written with. The interval goes where the result keeps
/// that root, or where 1 − u² > 0 is needed beside it; otherwise the interval stays and
/// 1 − u² ≥ 0 goes.
fn said_by_root(piece: &Piece, before: &BTreeSet<Piece>, after: &BTreeSet<Piece>) -> bool {
    let Piece::Holds(sides, ops) = piece else { return false };
    if let Some(under) = under_root_of_interval(piece) {
        let Some(zero) = Canon::of(&Expr::int(0)) else { return false };
        let root = |op| Piece::Holds(vec![under.clone(), zero.clone()], vec![op]);
        let strict = root(Rel::Greater);
        return after.contains(&root(Rel::GreaterEq)) || after.contains(&strict) || before.contains(&strict);
    }
    let [under, zero] = &sides[..] else { return false };
    ops[..] == [Rel::GreaterEq]
        && zero.exact_number() == Some(Rational::ZERO)
        && before.iter().any(|p| under_root_of_interval(p).as_ref() == Some(under))
}

/// 1 − u², multiplied out as the pieces are, when `piece` is −1 ≤ u ≤ 1.
fn under_root_of_interval(piece: &Piece) -> Option<Canon> {
    let Piece::Holds(sides, ops) = piece else { return None };
    let [low, u, high] = &sides[..] else { return None };
    if ops[..] != [Rel::LessEq, Rel::LessEq]
        || low.exact_number() != Some(Rational::integer(-1))
        || high.exact_number() != Some(Rational::ONE)
    {
        return None;
    }
    let square = Expr::bin(BinOp::Pow, u.to_expr()?, Expr::int(2));
    // (√x)² is x in the root the result keeps, whether or not the input asked for it
    let under = identities::canon(&Canon::of(&Expr::bin(BinOp::Sub, Expr::int(1), square))?);
    Some(under.expanded().unwrap_or(under))
}

/// For the piece √v ≥ 0, the piece v ≥ 0, which says it already.
fn root_at_least_0(piece: &Piece) -> Option<Piece> {
    let Piece::Holds(sides, ops) = piece else { return None };
    let [root, zero] = &sides[..] else { return None };
    if ops[..] != [Rel::GreaterEq] || zero.exact_number() != Some(Rational::ZERO) {
        return None;
    }
    let Expr::Call(Func::Sqrt, v) = root.to_expr()? else { return None };
    Some(Piece::Holds(vec![Canon::of(&v)?, zero.clone()], ops.clone()))
}

/// A piece as the condition it means (`None` if it doesn't print).
pub(crate) fn condition_of(piece: &Piece) -> Option<Condition> {
    Some(match piece {
        Piece::NonZero(c) => Condition::NonZero(c.to_expr()?),
        Piece::Defined(c) => defined(c.to_expr()?),
        Piece::Holds(sides, ops) => Condition::Compare {
            sides: sides.iter().map(Canon::to_expr).collect::<Option<Vec<Expr>>>()?,
            ops: ops.clone(),
        },
        Piece::Integer(c) => Condition::Integer(c.to_expr()?),
        Piece::NotInteger(c) => Condition::NotInteger(c.to_expr()?),
    })
}

/// A condition with no variables that fails (0 ≠ 0): nothing anywhere meets it.
fn fails_everywhere(c: &Condition) -> bool {
    decided(c) == Some(false)
}

/// Pieces written so that the same condition written two ways is one piece (C2c′): a
/// nonzero piece split into its irreducible factors (x² + 2x + 1 ≠ 0 is x + 1 ≠ 0, and
/// x² − 1 ≠ 0 is x − 1 ≠ 0 and x + 1 ≠ 0), anything else multiplied out (the piece
/// ((x + 1)²)^(1/2) is (x² + 2x + 1)^(1/2)). So a result that was expanded or factored keeps
/// the pieces it still has, and the guards print in lowest terms.
fn normalized(pieces: &BTreeSet<Piece>, both: [&BTreeSet<Piece>; 2], reducible: bool) -> BTreeSet<Piece> {
    let reduced = |c: &Canon| if reducible { identities::canon(c) } else { c.clone() };
    let said_nonzero = |c: &Canon| both.iter().any(|set| set.contains(&Piece::NonZero(c.clone())));
    // with the identities applied first (C5), then multiplied out
    let expanded = |c: &Canon| {
        let c = reduced(c);
        c.expanded().unwrap_or(c)
    };
    let mut all = BTreeSet::new();
    for piece in pieces {
        match piece {
            // √u ≠ 0 is u > 0: one condition, and it says √u is defined too
            Piece::NonZero(c) if let Some(u) = c.sqrt_argument().filter(|u| real_root(u)) => {
                let zero = Canon::of(&Expr::int(0)).expect("a number has a form");
                all.insert(Piece::Holds(vec![expanded(u), zero], vec![Rel::Greater]));
            }
            Piece::NonZero(c) => match crate::cas::factor::factors_of(&reduced(c)) {
                Some(factors) => all.extend(factors.into_iter().map(Piece::NonZero)),
                None => {
                    all.insert(Piece::NonZero(expanded(c)));
                }
            },
            // a piece with a simple comparison (ln(u): u > 0) is that comparison, so it
            // meets the same condition written in braces
            Piece::Defined(c) if said_nonzero(c) => {}
            Piece::Defined(c) => {
                // −tan(x) (tan(−x), by parity) is defined where tan(x) is
                let c = unsigned(expanded(c));
                let comparison = c.to_expr().and_then(|e| match defined(e) {
                    Condition::Compare { sides, ops } => {
                        let sides = sides.iter().map(Canon::of).collect::<Option<Vec<Canon>>>()?;
                        Some(Piece::Holds(sides.iter().map(expanded).collect(), ops))
                    }
                    Condition::NonZero(_)
                    | Condition::Defined(_)
                    | Condition::Integer(_)
                    | Condition::NotInteger(_) => None,
                });
                all.insert(comparison.unwrap_or(Piece::Defined(c)));
            }
            Piece::Holds(sides, ops) => {
                all.insert(Piece::Holds(sides.iter().map(expanded).collect(), ops.clone()));
            }
            Piece::Integer(c) => {
                all.insert(Piece::Integer(expanded(c)));
            }
            Piece::NotInteger(c) => {
                all.insert(Piece::NotInteger(expanded(c)));
            }
        }
    }
    all
}

/// Whether √u is meant as a real root, so that it's only where u ≥ 0: not for a u with i in
/// it or a number known to be negative (√(−1) is i, which isn't 0).
fn real_root(u: &Canon) -> bool {
    u.to_expr().is_some_and(|u| identities::may_be_squared(&u))
}

/// `c` without its sign, when it's one term: for a piece that must only be defined.
fn unsigned(c: Canon) -> Canon {
    let views = c.term_views();
    match &views[..] {
        [(k, factors)] if k.is_int(-1) => Canon::product(Number::int(1), factors).unwrap_or(c),
        _other => c,
    }
}

/// Where `e` (a call or power defined only for some arguments) is defined: the comparison
/// it means where there's a simple one (`{x > 0}` for ln(x)), otherwise `{e defined}`.
fn defined(e: Expr) -> Condition {
    let compare = |sides: Vec<Expr>, ops: Vec<Rel>| Condition::Compare { sides, ops };
    let (zero, one, minus_one) = (Expr::int(0), Expr::int(1), Expr::int(-1));
    match &e {
        Expr::Call(Func::Ln | Func::Log, u) => compare(vec![(**u).clone(), zero], vec![Rel::Greater]),
        Expr::Call(Func::Sqrt, u) => compare(vec![(**u).clone(), zero], vec![Rel::GreaterEq]),
        Expr::Call(Func::Asin | Func::Acos, u) => {
            compare(vec![minus_one, (**u).clone(), one], vec![Rel::LessEq, Rel::LessEq])
        }
        Expr::Call(Func::Acosh, u) => compare(vec![(**u).clone(), one], vec![Rel::GreaterEq]),
        Expr::Call(Func::Atanh, u) => {
            compare(vec![minus_one, (**u).clone(), one], vec![Rel::Less, Rel::Less])
        }
        // an exact power that isn't whole (those are never guards): a negative base has no
        // real power, and 0 has none below 0
        Expr::Bin(BinOp::Pow, base, power) => match &**power {
            Expr::Num(n) if n.is_exact() && n.is_negative() => {
                compare(vec![(**base).clone(), zero], vec![Rel::Greater])
            }
            Expr::Num(n) if n.is_exact() => compare(vec![(**base).clone(), zero], vec![Rel::GreaterEq]),
            Expr::Num(_)
            | Expr::Const(_)
            | Expr::Var(_)
            | Expr::Neg(_)
            | Expr::Bin(..)
            | Expr::Call(..)
            | Expr::Call2(..)
            | Expr::Diff(..)
            | Expr::Integrate { .. }
            | Expr::RootSum { .. }
            | Expr::Sum { .. }
            | Expr::Piecewise { .. }
            | Expr::Guarded(..) => Condition::Defined(e),
        },
        Expr::Num(_)
        | Expr::Const(_)
        | Expr::Var(_)
        | Expr::Neg(_)
        | Expr::Bin(..)
        | Expr::Call(..)
        | Expr::Call2(..)
        | Expr::Diff(..)
        | Expr::Integrate { .. }
        | Expr::RootSum { .. }
        | Expr::Sum { .. }
        | Expr::Piecewise { .. }
        | Expr::Guarded(..) => Condition::Defined(e),
    }
}

/// `expr` with every piecewise whose conditions hold no variables replaced by the branch
/// that holds (or its `otherwise`). A piecewise is an atom to `Canon`, so without this a
/// decided one survives simplifying: `taylor` of a `min` printed `{1 < 0: 1, 0 < 1: 0}*x`
/// where `0*x` was meant (D4 made min and max differentiate to a piecewise).
///
/// A piecewise where no branch holds and there is no `otherwise` has no value anywhere, and
/// there is nothing to reduce it to, so it stays as it is. Conditions with a variable are
/// left alone: `decided` answers `None` for them, as it always has.
fn decided_pieces(expr: &Expr) -> Expr {
    let rebuilt = expr.with_children(children(expr).into_iter().map(decided_pieces).collect());
    let Expr::Piecewise { pieces, otherwise } = &rebuilt else { return rebuilt };
    let mut holds = None;
    for (condition, value) in pieces {
        match decided(condition) {
            // the first that holds wins, as the evaluator takes them in order
            Some(true) => {
                holds = Some(value.clone());
                break;
            }
            Some(false) => {}
            // a condition with a variable: nothing here is decided
            None => return rebuilt,
        }
    }
    match holds.or_else(|| otherwise.as_deref().cloned()) {
        Some(value) => value,
        // none holds and no otherwise: no value anywhere, and no simpler way to say it
        None => rebuilt,
    }
}

/// A guard that holds: one with no variables worked out exactly (sqrt(2) is defined, 2 ≠ 0,
/// 1 < 2), or one that every real value satisfies by its shape (`every_value_satisfies`).
fn always_holds(guard: &Condition) -> bool {
    decided(guard) == Some(true) || every_value_satisfies(guard)
}

/// Whether every real value of its variables satisfies `guard`, from the shape of the
/// polynomial in it: `p ≥ 0` where p is a positive multiple of a square, since an even power
/// of a real number is never negative. `sqrt((x + 1)^6)` is the case that matters — its
/// guard (x + 1)^6 ≥ 0 is true for every x, so keeping it is not merely wordy:
///
/// A kept guard is expanded to its monomials, and near x = −1 that expansion is
/// catastrophic in f64. (x + 1)^6 is 1.4e−15 there while x⁶ + 6x⁵ + ⋯ + 1 cancels into
/// rounding noise that can come out *negative*, so the guard read false and a correct
/// answer became NaN (`tests/simplify.rs`, found by `roots_of_powers_keep_the_value` at 20k
/// cases). A guard that cannot be decided is kept, which is only wordy; a guard that is
/// decided *wrongly* is the one thing an answer may never do.
///
/// Only sufficient, never a refutation: p's square-free parts (`Poly::square_free`) must all
/// have even multiplicity, so p = c·q², with a positive c. A factor of odd multiplicity may
/// still keep a sign (x² + 1 never turns), and such a p is simply kept. One variable only,
/// and `Poly` bounds the degree, so the work is bounded.
fn every_value_satisfies(guard: &Condition) -> bool {
    let Condition::Compare { sides, ops } = guard else { return false };
    let ([left, right], [Rel::GreaterEq]) = (sides.as_slice(), ops.as_slice()) else { return false };
    if !matches!(right, Expr::Num(n) if n.is_exact() && n.is_int(0)) {
        return false;
    }
    let names = free_vars(left);
    let [var] = names.iter().map(String::as_str).collect::<Vec<_>>()[..] else { return false };
    // the name came out of an Expr, so it is already a name
    let (Some(canon), Some(x)) = (Canon::of(left), Canon::of(&Expr::var(var))) else {
        return false;
    };
    let Some(p) = Poly::of(&canon, &x) else { return false };
    let Some(square_free) = p.square_free() else { return false };
    // parts[i] holds the factors of multiplicity i + 1; one that no root has is 1
    square_free.content.signum() > 0
        && square_free.parts.iter().enumerate().all(|(i, part)| (i + 1) % 2 == 0 || part.degree() == Some(0))
}

/// Whether a guard with no variables holds (`Some(true)`) or fails (`Some(false)`), worked
/// out exactly, by the sign Canon knows (`Canon::exact_sign`: exact numbers and terms like
/// 2π); `a < b` is decided by the sign of a − b. Where Canon doesn't know it (sin(1) ≠ 0,
/// π − 3 > 0), by an interval with rational ends around the value (`enclose.rs`): decided
/// when 0 isn't inside. `None` when it has variables, or the interval keeps 0 (a value too
/// close to 0 to tell, or not exactly 0 by a proof): such a guard is kept, which is never
/// wrong, only wordy. Not decided in floats (O2): f64 says sin(π) ≠ 0, and
/// `sin(pi)/sin(pi)` lost its guard. A number known not to be real (`Canon::is_non_real`,
/// C4b) isn't 0, and a comparison of one fails: an order is only for real numbers.
pub(crate) fn decided(guard: &Condition) -> Option<bool> {
    if guard.exprs().iter().any(|e| !free_vars(e).is_empty()) {
        return None;
    }
    // exactly where Canon knows it, else by an interval around the value (`enclose.rs`)
    let sign = |e: &Expr| Canon::of(e).and_then(|c| c.exact_sign()).or_else(|| enclose::sign(e));
    // a + b·i with b ≠ 0 (C4b): not 0, and not to be compared
    let non_real = |e: &Expr| Canon::of(e).is_some_and(|c| c.is_non_real());
    match guard {
        Condition::NonZero(e) if non_real(e) => Some(true),
        Condition::NonZero(e) => Some(sign(e)?.is_ne()),
        Condition::Compare { sides, ops } => {
            let mut all = true;
            for (pair, op) in sides.windows(2).zip(ops) {
                let difference = Expr::bin(BinOp::Sub, pair[0].clone(), pair[1].clone());
                all &= if non_real(&difference) { false } else { op.admits(sign(&difference)?) };
            }
            Some(all)
        }
        // a number is defined; anything else here is a call kept as it is (tan(π/2))
        Condition::Defined(e) => sign(e).map(|_| true).or_else(|| enclose::is_defined(e).then_some(true)),
        // an exact number is whole or not; π and √2 aren't decided (C4c)
        Condition::Integer(e) => Canon::of(e)?.exact_number().map(|q| q.is_integer()),
        Condition::NotInteger(e) => Canon::of(e)?.exact_number().map(|q| !q.is_integer()),
    }
}

/// The result, then its guards: `1 {x ≠ 0}{y ≠ 0}`.
impl fmt::Display for Simplified {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_expr())
    }
}
