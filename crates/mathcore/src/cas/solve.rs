//! Solving (C4, docs/design/cas/c4-solving.md): exact roots of one equation in one unknown.
//! C4a, polynomials over ℝ; C4b, their non-real roots noted:
//!
//! ```text
//! x^2 = 2           x² − 2 = 0                     x = -sqrt(2) or x = sqrt(2)
//! x^3 - 2x = 0      x·(x² − 2)                     factor first: 0, ±√2
//! 1/x = 2           (1 − 2x)/x: the top is 0       x = 1/2, and x ≠ 0 holds there
//! x^2/x = 0         x, but x ≠ 0                   no solutions
//! x^3 = 1           (x − 1)(x² + x + 1)            x = 1; in ℂ also: (−1 ± √3·i)/2
//! ```
//!
//! Everything goes to one side, Canon puts it over one denominator, and the top is factored
//! over the rationals (`Poly::factor`): each linear factor gives a rational root, each
//! quadratic one two roots by the formula, with the square part of √|D| taken out
//! (√8 = 2√2), times i when D < 0 (the unknown ranges over ℝ: those are noted apart).
//! A factor of higher degree is reported unsolved. Each root must lie in the domain of
//! the equation as written (every denominator ≠ 0, every guard): a condition that fails
//! there drops the root; one that can't be decided stays on it in braces.
//!
//! C4d: what isn't a polynomial, and x^3 = 2 (no formula for the factor), is solved by
//! undoing when x occurs once (`isolate.rs`): `e^(2x + 1) = 5` gives `(ln(5) - 1)/2`,
//! `sin(x) = 1/2` two families in a whole number n.
//!
//! Never numeric (the CAS's rule): approximate numbers are refused, for Step 7c's numeric
//! roots to take later inside the same `solve` (decision 1).

use std::cmp::Ordering;
use std::fmt;

use crate::cas::calculus::{diff, substitute};
use crate::cas::canon::Canon;
use crate::cas::factor::over_one_denominator;
use crate::cas::isolate::isolate;
use crate::cas::poly::Poly;
use crate::cas::simplify::{decided, domain, simplify};
use crate::exact::{Integer, Rational};
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{BinOp, Condition, Constant, Expr, Func, free_vars, size};
use crate::lang::number::Number;

/// What `solve` found: the exact real roots, or that every value solves, plus what it
/// couldn't solve and how many roots aren't real.
#[derive(Debug, Clone, PartialEq)]
pub struct Solutions {
    pub unknown: String,
    /// Exact, no two the same, smallest first. A root carries in braces the conditions of
    /// the equation's domain that couldn't be decided there.
    pub roots: Vec<Expr>,
    /// `Some(conditions)` when every value of the unknown where they hold solves (0 = 0,
    /// x/x = 1 with x ≠ 0); then `roots` is empty.
    pub everything: Option<Vec<Condition>>,
    /// Factors (each `= 0`) with no exact method yet: degree 3 and up without a rational root.
    pub unsolved: Vec<Expr>,
    /// The roots that aren't real (C4b, decision 6: the unknown ranges over ℝ, and these
    /// are noted): a + b·i from quadratic factors with D < 0, exact, no two the same, by
    /// real part and then imaginary part, each carrying its open conditions like `roots`.
    pub non_real: Vec<Expr>,
    /// Families of roots (C4d, decision 4), from undoing sin, cos or tan: each in a whole
    /// number n, `pi/6 + 2*pi*n {n in Z}`, its `{n in Z}` guard last.
    pub families: Vec<Expr>,
    /// Whether a case was dropped only because its root would have to be non-real
    /// (sin(x) = 2, e^x = −1; C4d): roots in ℂ weren't looked for, so the answer says
    /// "no real solutions" rather than "no solutions".
    pub not_real: bool,
}

/// Whether `error` is solve giving up on the exact methods (an equation it has no method
/// for, or approximate numbers), which a numeric search may still answer (7c), as against
/// a refusal of the input itself (a parameter, numbers too big).
#[must_use]
pub fn gave_up(error: &MathError) -> bool {
    error.message.contains("exactly yet") || error.message.starts_with("solve needs exact numbers")
}

/// The roots of lhs = rhs in `x`, which must be the only variable. Exact: see the module.
pub fn solve_equation(lhs: &Expr, rhs: &Expr, x: &str) -> Result<Solutions> {
    let difference = Expr::bin(BinOp::Sub, lhs.clone(), rhs.clone());
    let others: Vec<String> = free_vars(&difference).into_iter().filter(|v| v != x).collect();
    if !others.is_empty() {
        return Err(MathError::new(format!(
            "solve works in one unknown, {x}: {} would be a parameter",
            others.join(", ")
        )));
    }
    let too_big = || MathError::new("solve: the numbers got too big");
    let conditions = domain(&difference).ok_or_else(too_big)?;
    let canon = Canon::of(&difference).ok_or_else(too_big)?;
    let (top, _) = over_one_denominator(&canon).ok_or_else(too_big)?;
    if top.term_views().iter().any(|(n, _)| !n.is_exact()) {
        return Err(MathError::new("solve needs exact numbers (numeric roots are for later)"));
    }
    let unknown = Canon::of(&Expr::var(x)).expect("a variable has a canonical form");
    let Some(p) = Poly::of(&top, &unknown) else {
        return by_undoing(lhs, rhs, x, &difference, &conditions)?.ok_or_else(|| {
            let shown = simplify(&difference).expr;
            MathError::new(format!("solve can't solve {shown} = 0 exactly yet"))
        });
    };
    let mut solutions = Solutions::none(x);
    if p.is_zero() {
        solutions.everything = Some(conditions);
        return Ok(solutions);
    }
    let factors = p.factor().ok_or_else(too_big)?;
    let mut roots: Vec<Root> = Vec::new();
    for (f, _) in &factors.factors {
        match f.degree() {
            Some(1) => roots.push(linear_root(f).ok_or_else(too_big)?),
            Some(2) => roots.extend(quadratic_roots(f).ok_or_else(too_big)?),
            _ => {
                let shown = f.to_canon(&unknown).and_then(|c| c.to_expr()).ok_or_else(too_big)?;
                solutions.unsolved.push(shown);
            }
        }
    }
    roots.sort_by(|a, b| {
        let ((ra, ia), (rb, ib)) = (a.approximately(), b.approximately());
        ra.total_cmp(&rb).then(ia.total_cmp(&ib))
    });
    for root in roots {
        let value = root.to_expr().ok_or_else(too_big)?;
        if let Some(kept) = still_open(&conditions, x, &value, None)? {
            let found = if root.imaginary { &mut solutions.non_real } else { &mut solutions.roots };
            found.push(Expr::guarded(value, kept));
        }
    }
    // nothing found, only a factor with no formula, x^3 = 2: undoing gives its real root,
    // 2^(1/3) (C4d)
    if !solutions.unsolved.is_empty()
        && solutions.roots.is_empty()
        && solutions.non_real.is_empty()
        && let Some(undone) = by_undoing(lhs, rhs, x, &difference, &conditions)?
    {
        return Ok(undone);
    }
    Ok(solutions)
}

impl Solutions {
    /// Nothing found yet.
    fn none(x: &str) -> Solutions {
        Solutions {
            unknown: x.to_string(),
            roots: Vec::new(),
            everything: None,
            unsolved: Vec::new(),
            non_real: Vec::new(),
            families: Vec::new(),
            not_real: false,
        }
    }
}

/// An equation solved by undoing (C4d, `isolate.rs`), when x occurs once: in the sides as
/// written, or else in the simplified difference (sin(x) + x − x = 1/2); `None` when it
/// doesn't, or an operation on the way can't be undone. The way to x is defined at each
/// root by construction, so of the domain (`conditions`) only what has no x in it is
/// checked here (`sqrt(x) = ln(-1)` has no solutions), and the guards on the way.
fn by_undoing(
    lhs: &Expr,
    rhs: &Expr,
    x: &str,
    difference: &Expr,
    conditions: &[Condition],
) -> Result<Option<Solutions>> {
    let mut solutions = Solutions::none(x);
    let found = match isolate(lhs, rhs, x)? {
        Some(found) => found,
        None => {
            let simplified = simplify(difference);
            let Some(mut found) = isolate(&simplified.expr, &Expr::int(0), x)? else { return Ok(None) };
            // what simplifying cancelled is checked like a guard: sin(x) + x/x needs x ≠ 0
            found.guards.extend(simplified.guards);
            found
        }
    };
    let mut constant = Vec::new();
    for condition in conditions {
        if condition.exprs().iter().any(|e| free_vars(e).contains(x)) {
            continue;
        }
        match decided(condition) {
            Some(true) => {}
            Some(false) => return Ok(Some(solutions)), // defined nowhere
            None => constant.push(condition.clone()),
        }
    }
    solutions.not_real = found.not_real;
    let integer = found.integer.as_deref();
    for case in found.cases {
        let (value, flipped) = finished(&case.root, integer)?;
        let Some(kept) = still_open(&found.guards, x, &value, integer)? else { continue };
        // the case's conditions speak of the n before a flip: n there is −n now
        let own = |e: &Expr| -> Result<Expr> {
            let e = match integer {
                Some(n) if flipped => substitute(e, n, &Expr::negate(Expr::var(n)))?,
                Some(_) | None => e.clone(),
            };
            Ok(simplify(&e).expr)
        };
        let mut all: Vec<Condition> = Vec::new();
        for c in &case.conditions {
            let exprs: Vec<Expr> = c.exprs().into_iter().map(own).collect::<Result<_>>()?;
            all.push(c.rebuilt(exprs.into_iter()));
        }
        for c in constant.iter().cloned().chain(kept) {
            if !all.contains(&c) {
                all.push(c);
            }
        }
        let (list, all) = match integer {
            Some(n) => {
                all.push(Condition::Integer(Expr::var(n)));
                (&mut solutions.families, all)
            }
            None => (&mut solutions.roots, all),
        };
        let root = Expr::guarded(value, all);
        if !list.contains(&root) {
            list.push(root);
        }
    }
    Ok(Some(solutions))
}

/// A root found by undoing, as it's shown: simplified when that's no bigger; a family
/// linear in n as offset + period·n with the period > 0 (n ranges over ℤ, so −2πn is 2πn):
/// `pi/6 + 2*pi*n`, where Canon would write `2*pi*n + pi/6`. True when n became −n.
fn finished(root: &Expr, integer: Option<&str>) -> Result<(Expr, bool)> {
    let simplified = simplify(root).expr;
    let shown = if size(&simplified) <= size(root) { simplified } else { root.clone() };
    let Some(n) = integer else { return Ok((shown, false)) };
    let Ok(period) = diff(root, n) else { return Ok((shown, false)) };
    if !free_vars(&period).is_empty() {
        return Ok((shown, false));
    }
    let (period, flipped) = match Canon::of(&period).and_then(|c| c.exact_sign()) {
        Some(Ordering::Greater) => (period, false),
        Some(Ordering::Less) => (simplify(&Expr::negate(period)).expr, true),
        Some(Ordering::Equal) | None => return Ok((shown, false)),
    };
    let offset = simplify(&substitute(root, n, &Expr::int(0))?).expr;
    let step = simplify(&Expr::bin(BinOp::Mul, period, Expr::var(n))).expr;
    Ok((if offset == Expr::int(0) { step } else { Expr::bin(BinOp::Add, offset, step) }, flipped))
}

/// The conditions not known to hold at x = value; `None` when one is known to fail. With
/// `integer`, the value is a family in that whole number, and each condition is simplified
/// knowing it's whole first (tan(π/4 + π·n) is tan(π/4)).
pub(crate) fn still_open(
    conditions: &[Condition],
    x: &str,
    value: &Expr,
    integer: Option<&str>,
) -> Result<Option<Vec<Condition>>> {
    let mut open = Vec::new();
    for condition in conditions {
        let exprs: Vec<Expr> =
            condition.exprs().into_iter().map(|e| substitute(e, x, value)).collect::<Result<_>>()?;
        let exprs = match integer {
            Some(n) => exprs
                .into_iter()
                .map(|e| simplify(&Expr::guarded(e, vec![Condition::Integer(Expr::var(n))])).expr)
                .collect(),
            None => exprs,
        };
        let there = condition.rebuilt(exprs.into_iter());
        match decided(&there) {
            Some(true) => {}
            Some(false) => return Ok(None),
            None => open.push(there),
        }
    }
    Ok(Some(open))
}

/// A root r + s·√m, or r + s·√m·i when `imaginary` (C4b): rational r and s, whole m ≥ 1
/// with no square factor (m = 1 and s = 0 for a rational root).
struct Root {
    r: Rational,
    s: Rational,
    m: Rational,
    imaginary: bool,
}

impl Root {
    fn rational(r: Rational) -> Root {
        Root { r, s: Rational::ZERO, m: Rational::ONE, imaginary: false }
    }

    /// As a textbook writes it: `3`, `-sqrt(2)`, `sqrt(2)/2`, `(3 - sqrt(5))/2`,
    /// `1 + 2*sqrt(3)` (one fraction bar over whole numbers); and the same with i after the
    /// radical (C4b): `-i`, `2*i`, `sqrt(2)*i/2`, `(-1 + sqrt(3)*i)/2`. Canon would print
    /// `-sqrt(5)/2 + 1.5`, so this is built as it reads, not simplified. `None` on overflow.
    fn to_expr(&self) -> Option<Expr> {
        let number = |q: Rational| Expr::Num(Number::Exact(q));
        // √m, √m·i or i, left to right
        let mut unit: Vec<Expr> = Vec::new();
        if self.m != Rational::ONE {
            unit.push(Expr::call(Func::Sqrt, number(self.m.clone())));
        }
        if self.imaginary {
            unit.push(Expr::Const(Constant::I));
        }
        let times = |factors: Vec<Expr>| factors.into_iter().reduce(|a, b| Expr::bin(BinOp::Mul, a, b));
        if self.s.is_zero() {
            return Some(number(self.r.clone()));
        }
        // (p ± q·√m)/d with whole p, q > 0, d > 0; ±q·√m/d when p is 0
        let d = Rational::from(self.r.denom().checked_lcm(self.s.denom())?);
        let p = self.r.checked_mul(&d)?;
        let q = self.s.checked_mul(&d)?;
        let negative = q.signum() < 0;
        let size = if negative { -&q } else { q.clone() };
        let mut factors = if size == Rational::ONE { vec![] } else { vec![number(size)] };
        factors.extend(unit);
        if p.is_zero() && negative {
            // the sign on the first factor: -2*sqrt(2), -sqrt(2)*i, not -(2*sqrt(2))
            factors[0] = match &factors[0] {
                Expr::Num(n) => Expr::Num(-n.clone()),
                first => Expr::negate(first.clone()),
            };
        }
        let radical = times(factors)?;
        let top = if p.is_zero() {
            radical
        } else {
            Expr::bin(if negative { BinOp::Sub } else { BinOp::Add }, number(p), radical)
        };
        Some(if d == Rational::ONE { top } else { Expr::bin(BinOp::Div, top, number(d)) })
    }

    /// The real and imaginary parts, only to put roots in order for printing: f64 is close
    /// enough there (the CAS never evaluates to decide anything).
    fn approximately(&self) -> (f64, f64) {
        let radical = self.s.to_f64() * self.m.to_f64().sqrt();
        if self.imaginary { (self.r.to_f64(), radical) } else { (self.r.to_f64() + radical, 0.0) }
    }
}

/// The root of c₀ + c₁x.
fn linear_root(f: &Poly) -> Option<Root> {
    let c = f.coeffs();
    Some(Root::rational((-&c[0]).checked_div(&c[1])?))
}

/// The roots of c₀ + c₁x + c₂x² (primitive: whole coefficients, c₂ > 0), smaller first, by
/// x = (−c₁ ± √D)/(2c₂), D = c₁² − 4c₂c₀; when D < 0, √D = √(−D)·i and the two roots are
/// non-real, the one below the real axis first (C4b). `None` on overflow. f is
/// square-free, so D ≠ 0 and its two roots differ.
fn quadratic_roots(f: &Poly) -> Option<Vec<Root>> {
    let c = f.coeffs();
    let two_a = c[2].checked_add(&c[2])?;
    let four_ac = Rational::integer(4).checked_mul(&c[2])?.checked_mul(&c[0])?;
    let d = c[1].checked_mul(&c[1])?.checked_sub(&four_ac)?;
    let r = (-&c[1]).checked_div(&two_a)?;
    if d.is_zero() {
        return Some(vec![Root::rational(r)]); // never from a square-free factor
    }
    let imaginary = d.signum() < 0;
    let d = if imaginary { -&d } else { d };
    // |D| is whole (the coefficients are), and √|D| = k√m
    let (k, m) = d.to_integer()?.square_part()?;
    let s = Rational::from(k).checked_div(&two_a)?;
    if m == Integer::ONE && !imaginary {
        // rational roots: `factor` splits these off first, unless its search stopped early
        return Some(vec![Root::rational(r.checked_sub(&s)?), Root::rational(r.checked_add(&s)?)]);
    }
    let m = Rational::from(m);
    Some(vec![Root { r: r.clone(), s: -&s, m: m.clone(), imaginary }, Root { r, s, m, imaginary }])
}

/// The answer as it's printed: `x = -sqrt(2) or x = sqrt(2)`, `every x {x ≠ 0}`,
/// `x = 1; not solved exactly: x^3 - x - 1 = 0`, and the non-real roots after the real
/// ones (decision 6): `no real solutions; in ℂ: x = -i or x = i`,
/// `x = 1; in ℂ also: x = (-1 - sqrt(3)*i)/2 or x = (-1 + sqrt(3)*i)/2`.
impl fmt::Display for Solutions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let x = &self.unknown;
        if let Some(conditions) = &self.everything {
            return write!(f, "every {}", Expr::guarded(Expr::var(x), conditions.clone()));
        }
        let listed =
            |roots: &[Expr]| roots.iter().map(|r| format!("{x} = {r}")).collect::<Vec<_>>().join(" or ");
        let mut text = listed(&self.roots);
        if let Some(Expr::Guarded(_, own)) = self.families.first() {
            // the families share their {n in Z}, printed once after the last
            let integer = own.last().expect("a guard has conditions").clone();
            let without = |family: &Expr| match family {
                Expr::Guarded(value, own) => {
                    Expr::guarded((**value).clone(), own.iter().filter(|c| **c != integer).cloned().collect())
                }
                other => other.clone(),
            };
            let families: Vec<Expr> = self.families.iter().map(without).collect();
            let families = format!("{} {integer}", listed(&families));
            text = if text.is_empty() { families } else { format!("{text} or {families}") };
        }
        if !self.non_real.is_empty() {
            text = match (self.roots.is_empty(), self.unsolved.is_empty()) {
                (true, true) => format!("no real solutions; in ℂ: {}", listed(&self.non_real)),
                // the unsolved factor may have real roots
                (true, false) => format!("in ℂ: {}", listed(&self.non_real)),
                (false, _) => format!("{text}; in ℂ also: {}", listed(&self.non_real)),
            };
        } else if text.is_empty() && self.unsolved.is_empty() {
            text = if self.not_real { "no real solutions" } else { "no solutions" }.to_string();
        }
        if !self.unsolved.is_empty() {
            if !text.is_empty() {
                text.push_str("; ");
            }
            let factors: Vec<String> = self.unsolved.iter().map(|u| format!("{u} = 0")).collect();
            text.push_str(&format!("not solved exactly: {}", factors.join(", ")));
        }
        f.write_str(&text)
    }
}
