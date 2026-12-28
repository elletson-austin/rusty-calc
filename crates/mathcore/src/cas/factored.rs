//! A product that is 0 where a factor is (docs/design/cas/c4-solving.md, "What C4n left"):
//! the numerator factors into parts with x in different functions, `x*ln(x)`, and each
//! part is solved by itself. A root must lie where the whole equation is defined: x = 0
//! solves x = 0 and not x·ln(x) = 0. A factor with no method is listed unsolved, so the
//! answer never claims to be complete without it.
//!
//! A factor without x that may be 0 (`a*x*ln(x)`) is a condition on every root, `{a ≠ 0}`,
//! and where it is 0 is a special case of its own (`solve_cases.rs`).

use crate::cas::canon::Canon;
use crate::cas::fraction_free::{canon_of, polynomials};
use crate::cas::join::{join, within};
use crate::cas::mfactor::{MAX_VARS, low_degree_factors};
use crate::cas::mpoly::MPoly;
use crate::cas::simplify::decided;
use crate::cas::solve::{Solutions, decided_simplified, nonzero, solve_unsplit, unguarded};
use crate::exact::Rational;
use crate::lang::error::Result;
use crate::lang::expr::{Condition, Expr, free_vars};
use crate::lang::verdict::{Stop, Stopped};

/// The most factors taken apart.
const MAX_FACTORS: usize = 16;

/// `top` = 0 solved factor by factor; `None` when it has no two parts to take apart, no
/// factor can be solved, or two answers can't be told apart. `conditions` are the whole
/// equation's domain.
pub(crate) fn by_factors(top: &Canon, x: &str, conditions: &[Condition]) -> Stopped<Option<Solutions>> {
    let Some(factors) = parts(top) else { return Ok(None) };
    let mut with_x = Vec::new();
    // the factors without x that may be 0
    let mut may_vanish = Vec::new();
    for factor in factors {
        let Some(e) = factor.to_expr() else { return Ok(None) };
        if free_vars(&e).contains(x) {
            with_x.push(e);
        } else if decided(&Condition::NonZero(e.clone())) != Some(true) {
            // a number that may be 0 says nothing of which x are roots
            if free_vars(&e).is_empty() {
                return Ok(None);
            }
            may_vanish.push(factor);
        }
    }
    if with_x.is_empty() {
        return Ok(None);
    }
    let mut solutions = Solutions::none(x);
    if conditions.iter().any(|c| decided_simplified(c) == Some(false)) {
        return Ok(Some(solutions));
    }
    let mut solved = false;
    for factor in with_x {
        let found = match solve_unsplit(&factor, x) {
            Ok(found) => found,
            Err(Stop::CantTell(_)) => {
                if !solutions.unsolved.contains(&factor) {
                    solutions.unsolved.push(factor);
                }
                continue;
            }
            Err(error @ Stop::Error(_)) => return Err(error),
        };
        // a factor that is 0 only along a part of the line (abs(x) - x): the other factors'
        // roots outside it can't be listed beside "every x where …"
        if found.everything.as_ref().is_some_and(|conditions| !conditions.is_empty()) {
            return Ok(None);
        }
        solved = true;
        // nothing listed with a parameter in it may be nothing only for most of its values
        // (a^x = 0 for a = 0), and then the whole list isn't known to be all
        let nothing = found.roots.is_empty()
            && found.families.is_empty()
            && found.intervals.is_empty()
            && found.everything.is_none();
        if nothing && free_vars(&factor).iter().any(|v| v != x) {
            return Ok(None);
        }
        if join(&mut solutions, found).is_none() {
            return Ok(None);
        }
    }
    if !solved {
        return Ok(None);
    }
    // the domain is checked once, on what's joined: the same condition at every root
    let Some(solutions) = within(solutions, x, conditions)? else { return Ok(None) };
    Ok(under_nonzero(solutions, &may_vanish)?)
}

/// `solutions`, the roots of the factors with x, where each of `factors` (without x) isn't
/// 0; `None` beside "every x" or a span, which no list of conditions says.
fn under_nonzero(mut solutions: Solutions, factors: &[Canon]) -> Result<Option<Solutions>> {
    if factors.is_empty() {
        return Ok(Some(solutions));
    }
    if solutions.everything.is_some() || !solutions.intervals.is_empty() {
        return Ok(None);
    }
    for factor in factors {
        let condition = nonzero(factor)?;
        let under = |root: Expr| {
            let (value, mut own) = unguarded(root);
            // a family's `{n in Z}` stays last
            let at = own.iter().position(|c| matches!(c, Condition::Integer(_))).unwrap_or(own.len());
            if !own.contains(&condition) {
                own.insert(at, condition.clone());
            }
            Expr::guarded(value, own)
        };
        solutions.roots = std::mem::take(&mut solutions.roots).into_iter().map(under).collect();
        solutions.families = std::mem::take(&mut solutions.families).into_iter().map(under).collect();
        solutions.non_real = std::mem::take(&mut solutions.non_real).into_iter().map(under).collect();
        let Condition::NonZero(e) = condition else { unreachable!("`nonzero` says ≠ 0") };
        solutions.nonzero.push(e);
    }
    Ok(Some(solutions))
}

/// The different factors of `top` read as a polynomial in its atoms (x, ln(x), e^x, …),
/// none 1; `None` when there is nothing to take apart, or too much. (`factor.rs` takes
/// factors apart only in one or two atoms; here each atom in turn is the variable.)
fn parts(top: &Canon) -> Option<Vec<Canon>> {
    let (atoms, entries) = polynomials(&[vec![top.clone()]]).ok()?;
    let whole = entries.into_iter().next()?.into_iter().next()?;
    if atoms.len() > MAX_VARS || whole.is_zero() {
        return None;
    }
    // the powers every term has, then what's left
    let mut found: Vec<MPoly> = Vec::new();
    let mut rest = whole.clone();
    for i in 0..atoms.len() {
        let mut m = vec![0; atoms.len()];
        m[i] = 1;
        let atom = MPoly::term(m, Rational::ONE);
        let mut taken = false;
        while let Some(quotient) = rest.div_exact(&atom) {
            rest = quotient;
            if !taken {
                found.push(atom.clone());
                taken = true;
            }
        }
    }
    let mut work = vec![rest.primitive()?.1];
    // every split lowers the degree of each part, so the pieces stay few
    while let Some(p) = work.pop() {
        if found.len() + work.len() >= MAX_FACTORS {
            return None;
        }
        if p.is_constant() {
            continue;
        }
        match split(&p) {
            Some(pieces) => work.extend(pieces),
            None => found.push(p),
        }
    }
    if found.len() == 1 && found[0] == whole.primitive()?.1 {
        return None;
    }
    let mut factors = Vec::new();
    for p in found {
        let factor = canon_of(&p, &atoms).ok()?;
        if !factors.contains(&factor) {
            factors.push(factor);
        }
    }
    Some(factors)
}

/// `p` as two or more smaller parts, by the first atom that gives them.
fn split(p: &MPoly) -> Option<Vec<MPoly>> {
    (0..p.vars()).filter(|&i| p.degree_in(i) > 0).find_map(|i| {
        let found = low_degree_factors(p, i)?;
        let mut pieces: Vec<MPoly> = found.factors.into_iter().map(|(f, _)| f).collect();
        pieces.push(found.content);
        pieces.push(found.rest);
        pieces.retain(|f| !f.is_constant());
        // smaller than p: of a lower degree in some atom and none higher
        let smaller = |f: &MPoly| (0..p.vars()).map(|j| f.degree_in(j)).sum::<u32>() < degree(p);
        (!pieces.is_empty() && pieces.iter().all(smaller)).then_some(pieces)
    })
}

/// The degrees in all the atoms added up.
fn degree(p: &MPoly) -> u32 {
    (0..p.vars()).map(|j| p.degree_in(j)).sum()
}
