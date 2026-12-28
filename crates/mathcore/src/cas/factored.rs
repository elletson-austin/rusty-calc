//! A product that is 0 where a factor is (docs/design/cas/c4-solving.md, "What C4n left"):
//! the numerator factors into parts with x in different functions, `x*ln(x)`, and each
//! part is solved by itself. A root must lie where the whole equation is defined: x = 0
//! solves x = 0 and not x·ln(x) = 0. A factor with no method is listed unsolved, so the
//! answer never claims to be complete without it.

use crate::cas::canon::Canon;
use crate::cas::fraction_free::{canon_of, polynomials};
use crate::cas::join::{join, within};
use crate::cas::mfactor::{MAX_VARS, low_degree_factors};
use crate::cas::mpoly::MPoly;
use crate::cas::simplify::decided;
use crate::cas::solve::{Solutions, decided_simplified, solve_unsplit};
use crate::exact::Rational;
use crate::lang::expr::{Condition, free_vars};
use crate::lang::verdict::{Stop, Stopped};

/// The most factors taken apart.
const MAX_FACTORS: usize = 16;

/// `top` = 0 solved factor by factor; `None` when it has no two parts to take apart, no
/// factor can be solved, or two answers can't be told apart. `conditions` are the whole
/// equation's domain.
pub(crate) fn by_factors(top: &Canon, x: &str, conditions: &[Condition]) -> Stopped<Option<Solutions>> {
    let Some(factors) = parts(top) else { return Ok(None) };
    let mut with_x = Vec::new();
    for factor in factors {
        let Some(e) = factor.to_expr() else { return Ok(None) };
        if free_vars(&e).contains(x) {
            with_x.push(e);
        } else if decided(&Condition::NonZero(e)) != Some(true) {
            // a factor without x that may be 0 would make every x a root
            return Ok(None);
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
        let nothing = found.roots.is_empty() && found.families.is_empty() && found.everything.is_none();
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
    within(solutions, x, conditions)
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
