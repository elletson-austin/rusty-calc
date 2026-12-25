//! Antiderivatives (C3, docs/design/cas/c3-integration.md): `antiderivative(f, x)`, as
//! Moses's SIN did, with the methods a Calc II course teaches, tried in order:
//!
//! ```text
//! ∫ (f + g), ∫ c·f        linearity: term by term, constants out
//! ∫ xⁿ, ∫ sin(ax + b), …  the table, also with a linear argument
//! ∫ 1/Q, ∫ x/Q            a quadratic Q: atan or ln, by completing the square
//! ∫ 1/Qⁿ, n ≥ 2          a quadratic to a power: the reduction formula (`quadratic_power`)
//! ∫ polynomial            term by term
//! ∫ P·(ax + b)^r          P written in u = ax + b (r not whole)
//! ∫ p/q                   partial fractions (`apart`), then the table
//! ∫ g(u)·u′               u-substitution (derivative-divides)
//! ∫ sin²x, ∫ tan³x, …     trig powers by reduction formulas (I2, `trig_integrals`)
//! ∫ sin 2x·cos 3x         two angles, product-to-sum (I2)
//! ∫ P·eˣ, ∫ P·ln x, …     by parts
//! ∫ P·sin²x, ∫ sin²2x·cos 3x  a sum of single sines and cosines (I2, `trig_sum`)
//! ∫ P·sec²x, ∫ P·tan²x    by parts, G = ∫ of the trig powers
//! ∫ p/q, any              the Risch algorithm's rational case (I3c, `risch::rational`)
//! ```
//!
//! Trig powers come after u-substitution, so what it found before I2 is found the same way;
//! the Risch algorithm comes last, so SIN's answers (which look like the textbook's, with
//! steps) come first, as decision 3 of I3 says.
//!
//! Over ℝ (∫1/x = ln|x|), with no + C (decision 2). Each method records what it did as a
//! `Step` (decision 4: shown later). Nothing found is an error that says these methods
//! can't tell "none exists" from "not found" (decision 3). Bounded: u-substitution and
//! parts call the integrator again, at most `MAX_INTEGRATE_DEPTH` deep, and every attempt
//! spends from a budget.

mod definite;
mod one_base;

pub use definite::definite;
use one_base::{cbrt_power_rule, linear_root, one_base};

use crate::cas::apart::apart;
use crate::cas::calculus::{diff, expand_calculus, fresh_name, substitute};
use crate::cas::canon::Canon;
use crate::cas::factor::over_one_denominator;
use crate::cas::identities::is_root;
use crate::cas::poly::Poly;
use crate::cas::quadratic_power::quadratic_power;
use crate::cas::risch::decide;
use crate::cas::risch::rational::integrate_rational;
use crate::cas::simplify::simplify;
use crate::cas::trig_integrals::{MAX_TRIG_PARTS_DEGREE, product_to_sum, trig_power, trig_sum};
use crate::exact::Rational;
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{BinOp, Constant, Expr, Func, Var, children, free_vars, size};
use crate::lang::number::Number;
use crate::lang::verdict::{CantTell, Verdict};

/// How deep u-substitution and parts may call the integrator again.
pub const MAX_INTEGRATE_DEPTH: usize = 6;

/// How many methods one antiderivative may try, in all.
const BUDGET: usize = 400;

/// How many subexpressions u-substitution tries as u.
const MAX_SUBSTITUTIONS: usize = 24;

/// How much u-substitution may simplify in one antiderivative: each u tried costs the
/// integrand's size plus u′'s (`size`), and simplifying f/u′ is most of SIN's time. Nine
/// nested ln(1/u + x²) tried 47 u's at about 600 each, 2.6 s in release at seven deep and
/// minutes in debug at nine; across the tests, integrals that are found spend at most 3 600.
const MAX_SUBSTITUTION_WORK: usize = 10_000;

/// What the integrator did, in order (decision 4: recorded now, shown later).
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    /// ∫ (f + g) = ∫ f + ∫ g, and constants out: ∫ c·f = c·∫ f.
    Linearity,
    /// A table entry, by the function it integrates (`"power"`, `"sin"`, …), its argument
    /// linear (ax + b).
    Table(&'static str),
    /// ∫ 1/Q or ∫ x/Q for a quadratic Q, by completing the square.
    Quadratic,
    /// A polynomial, term by term.
    Polynomial,
    /// Partial fractions (`apart`), then each fraction.
    PartialFractions,
    /// Multiplied out, then term by term: y·(cos x + 1) = y·cos x + y.
    Expanded,
    /// u-substitution: the integrand is g(u)·u′.
    Substitution { u: Expr },
    /// By parts: ∫ u dv = u·v − ∫ v du.
    Parts { u: Expr, dv: Expr },
    /// Trig powers by the reduction formulas of a family: `"sinᵐcosⁿ"`, `"tanᵐsecⁿ"` or
    /// `"cotᵐcscⁿ"` (I2).
    Reduction(&'static str),
    /// Two angles' product as a sum (sin A cos B = ½[sin(A − B) + sin(A + B)], …), then
    /// each term (I2).
    ProductToSum,
    /// Powers and products of sines and cosines written as a sum of single ones, then each
    /// term, by parts when a polynomial multiplies them.
    TrigSum { by_parts: bool },
    /// A rational function by the Risch algorithm's rational case (I3c): Hermite reduction,
    /// then Lazard–Rioboo–Trager, written with real ln and atan.
    Risch,
}

/// One line for the `steps` command (decision 4: shown later).
impl std::fmt::Display for Step {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Step::Linearity => f.write_str("split the sum, constants out front (linearity)"),
            Step::Table(name) => write!(f, "table: the integral of {name}"),
            Step::Quadratic => f.write_str("a quadratic denominator: complete the square"),
            Step::Polynomial => f.write_str("a polynomial: term by term"),
            Step::PartialFractions => f.write_str("partial fractions, then each fraction"),
            Step::Expanded => f.write_str("multiply out, then term by term"),
            Step::Substitution { u } => write!(f, "u-substitution with u = {u}"),
            Step::Parts { u, dv } => write!(f, "by parts with u = {u}, dv = {dv} dx"),
            Step::Reduction(family) => write!(f, "reduction formula for {family}"),
            Step::ProductToSum => f.write_str("product of two angles as a sum"),
            Step::TrigSum { by_parts } => {
                f.write_str("powers and products of sines and cosines as a sum, then each term")?;
                f.write_str(if *by_parts { " by parts" } else { "" })
            }
            Step::Risch => f.write_str("the Risch algorithm (Hermite reduction, then the log part)"),
        }
    }
}

/// An antiderivative and how it was found.
#[derive(Debug, Clone, PartialEq)]
pub struct Integrated {
    pub result: Expr,
    pub steps: Vec<Step>,
}

/// An antiderivative of `f` in `x`, or the message the user sees when there's none to give
/// (`integrate(f, x)` and `steps`): "… has no elementary antiderivative" (proven), or "no
/// antiderivative found for … (… undecided because …)". The words are made here only.
pub fn antiderivative(f: &Expr, x: &str) -> Result<Integrated> {
    match antiderivative_verdict(f, x)? {
        Verdict::Found(found) => Ok(found.value),
        Verdict::None(proof) => Err(MathError::new(format!("{f} has {proof}"))),
        Verdict::CantTell(why) => Err(MathError::new(why.detail)),
    }
}

/// An antiderivative of `f` in `x` (O9a: a verdict), simplified, keeping the conditions `f`
/// had (C2c′: ∫ x/x is `x {x ≠ 0}`). Other variables are constants. Found, exact; none,
/// proven by the Risch algorithm; or can't tell, why (SIN's methods found none and the
/// Risch algorithm doesn't decide it). An error for bad input.
pub fn antiderivative_verdict(f: &Expr, x: &str) -> Result<Verdict<Integrated>> {
    Var::new(x)?;
    let integrand = simplify(&expand_calculus(f)?);
    let mut work = Integrator {
        budget: BUDGET,
        substitution_work: MAX_SUBSTITUTION_WORK,
        depth: 0,
        steps: Vec::new(),
        risch: true,
    };
    // when SIN's methods find nothing, the Risch algorithm decides where it can (I3e, the
    // ln and atan case): an antiderivative, a proof there's none (I3e's decision 2: said
    // plainly), or why it's undecided (I3d's decision 1)
    let found = match work.integrate_or_risch(&integrand.expr, x) {
        Some(found) => found,
        None => match decide(&integrand.expr, x) {
            Verdict::Found(found) => {
                work.steps = vec![Step::Risch];
                found.value
            }
            Verdict::None(proof) => return Ok(Verdict::None(proof)),
            Verdict::CantTell(why) => {
                return Ok(Verdict::CantTell(CantTell {
                    reason: why.reason,
                    detail: format!(
                        "no antiderivative found for {f} (it may have none in elementary functions; undecided because {})",
                        why.detail
                    ),
                }));
            }
        },
    };
    let result = Expr::guarded(simplify(&found).to_expr(), integrand.guards);
    Ok(Verdict::exact(Integrated { result, steps: work.steps }))
}

/// A factor of a term and its whole power: (x + 1)⁻¹ is (x + 1, −1).
pub(super) type Factor = (Expr, i64);

struct Integrator {
    budget: usize,
    /// What's left of `MAX_SUBSTITUTION_WORK`.
    substitution_work: usize,
    depth: usize,
    steps: Vec<Step>,
    /// Whether the Risch algorithm may run: off while a rational sum is tried term by term
    /// (it runs once on the whole instead).
    risch: bool,
}

impl Integrator {
    /// ∫ e dx, and if SIN's methods don't find it and e is a rational function of x, the
    /// Risch algorithm on the whole: where nothing around e would (the integrand itself, and
    /// u-substitution's integrand in u). See the sums in `integrate`.
    fn integrate_or_risch(&mut self, e: &Expr, x: &str) -> Option<Expr> {
        let mark = self.steps.len();
        if let Some(found) = self.integrate(e, x) {
            return Some(found);
        }
        self.steps.truncate(mark);
        if !self.risch || !rational_in(e, x) {
            return None;
        }
        self.attempt(|_| integrate_rational(e, x).map(|r| (r, Step::Risch)))
    }

    /// ∫ e dx, or `None`.
    fn integrate(&mut self, e: &Expr, x: &str) -> Option<Expr> {
        if self.budget == 0 {
            return None;
        }
        self.budget -= 1;
        if !depends_on(e, x) {
            return Some(mul(e.clone(), var(x)));
        }
        let canon = Canon::of(e)?;
        let terms = canon.term_views();
        if terms.len() > 1 {
            // a rational function of x as a sum (x³/D + x²/D + …): SIN's methods term by
            // term with no Risch, which runs once on the whole instead, not once per term
            // (each run factors its own resultant): by the product around this sum (its last
            // method), or `integrate_or_risch` where there is none. Rescuing the sum here
            // would answer before SIN's later methods had their turn (partial fractions
            // after multiplying out: ∫ (x + 3)/(x³ + x)).
            let rational = self.risch && rational_in(e, x);
            let (mark, before) = (self.steps.len(), self.risch);
            self.risch = !rational && self.risch;
            self.steps.push(Step::Linearity);
            let parts = terms.iter().map(|term| self.term(term, x)).collect::<Option<Vec<Expr>>>();
            self.risch = before;
            if let Some(parts) = parts {
                return parts.into_iter().reduce(add);
            }
            self.steps.truncate(mark);
            return None;
        }
        self.term(terms.first()?, x)
    }

    /// One term c·Π fᵢ^kᵢ: the constant factors out, the rest integrated.
    fn term(&mut self, (c, factors): &(Number, Vec<(Canon, i64)>), x: &str) -> Option<Expr> {
        let mut constant = Expr::Num(c.clone());
        let mut varying = Vec::new();
        for (factor, k) in factors {
            let base = factor.to_expr()?;
            if depends_on(&base, x) {
                varying.push((base, *k));
            } else {
                constant = mul(constant, power_of(base, *k));
            }
        }
        if varying.is_empty() {
            return Some(mul(constant, var(x)));
        }
        if !matches!(&constant, Expr::Num(n) if n.is_int(1)) {
            self.steps.push(Step::Linearity);
        }
        let found = self.product(&varying, x)?;
        Some(mul(constant, found))
    }

    /// Π fᵢ^kᵢ, every factor depending on x: the methods, in order.
    fn product(&mut self, factors: &[Factor], x: &str) -> Option<Expr> {
        if let [(base, k)] = factors
            && let Some(found) = self.attempt(|_| table(base, *k, x))
        {
            return Some(found);
        }
        let whole = factors.iter().map(|(base, k)| power_of(base.clone(), *k)).reduce(mul)?;
        if let Some(found) = self.attempt(|_| one_base(factors, x)) {
            return Some(found);
        }
        if let Some(found) = self.attempt(|_| quadratic(factors, x)) {
            return Some(found);
        }
        if let Some(found) = self.attempt(|_| quadratic_power(factors, x)) {
            return Some(found);
        }
        if let Some(found) = self.attempt(|_| inverse_sqrt(factors, x)) {
            return Some(found);
        }
        if let Some(found) = self.attempt(|_| polynomial(&whole, x)) {
            return Some(found);
        }
        // likewise a polynomial times a root of a linear u
        if let Some(found) = self.attempt(|_| linear_root(factors, x)) {
            return Some(found);
        }
        // a polynomial times powers of sines and cosines, before `expanded` splits the
        // polynomial into terms that would each be answered differently
        if let Some(found) = self.attempt(|_| sum_of_waves(factors, x, true)) {
            return Some(found);
        }
        if let Some(found) = self.attempt(|work| work.expanded(factors, &whole, x)) {
            return Some(found);
        }
        if let Some(found) = self.attempt(|work| work.partial_fractions(&whole, x)) {
            return Some(found);
        }
        if let Some(found) = self.attempt(|work| work.substitution(&whole, x)) {
            return Some(found);
        }
        if let Some(found) =
            self.attempt(|_| trig_power(factors, x).map(|(result, family)| (result, Step::Reduction(family))))
        {
            return Some(found);
        }
        if let Some(found) = self.attempt(|work| work.product_to_sum(factors, x)) {
            return Some(found);
        }
        if let Some(found) = self.attempt(|work| work.parts(factors, x)) {
            return Some(found);
        }
        if let Some(found) = self.attempt(|work| work.trig_parts(factors, x)) {
            return Some(found);
        }
        if let Some(found) = self.attempt(|_| sum_of_waves(factors, x, false)) {
            return Some(found);
        }
        if !self.risch {
            return None;
        }
        self.attempt(|_| integrate_rational(&whole, x).map(|result| (result, Step::Risch)))
    }

    /// Two angles' product as a sum (`trig_integrals::product_to_sum`), term by term.
    fn product_to_sum(&mut self, factors: &[Factor], x: &str) -> Option<(Expr, Step)> {
        let sum = product_to_sum(factors, x)?;
        Some((self.integrate(&sum, x)?, Step::ProductToSum))
    }

    /// `method`, keeping the steps it recorded only if it succeeds, and one level deeper.
    fn attempt(&mut self, method: impl FnOnce(&mut Integrator) -> Option<(Expr, Step)>) -> Option<Expr> {
        if self.depth > MAX_INTEGRATE_DEPTH || self.budget == 0 {
            return None;
        }
        let mark = self.steps.len();
        self.depth += 1;
        let found = method(self);
        self.depth -= 1;
        match found {
            Some((result, step)) => {
                self.steps.insert(mark, step);
                Some(result)
            }
            None => {
                self.steps.truncate(mark);
                None
            }
        }
    }

    /// A sum as a factor (with a positive power), multiplied out, then term by term. Only
    /// numerators are expanded (`expand` leaves denominators), so this happens once.
    fn expanded(&mut self, factors: &[Factor], whole: &Expr, x: &str) -> Option<(Expr, Step)> {
        let has_sum = |e: &Expr| matches!(e, Expr::Bin(BinOp::Add | BinOp::Sub, ..));
        if !factors.iter().any(|(base, k)| *k > 0 && has_sum(base)) {
            return None;
        }
        let multiplied = crate::cas::canon::expand(whole).ok()?;
        // a sum alone (y·(cos x + 1) once y is out) just goes term by term
        if multiplied == *whole && !has_sum(whole) {
            return None;
        }
        Some((self.integrate(&multiplied, x)?, Step::Expanded))
    }

    /// A rational function of x: split by `apart`, then each fraction (the table and
    /// `quadratic` take every kind `apart` gives, but a quadratic to a power above 1).
    fn partial_fractions(&mut self, whole: &Expr, x: &str) -> Option<(Expr, Step)> {
        if free_vars(whole).iter().any(|v| v != x) {
            return None; // apart takes one variable
        }
        let (_, denominator) = over_one_denominator(&Canon::of(whole)?)?;
        if !depends_on(&denominator.to_expr()?, x) {
            return None; // a polynomial
        }
        let split = apart(whole, Some(x)).ok()?;
        if simplify(&split).expr == simplify(whole).expr {
            return None; // nothing to split: the table or `quadratic` would have taken it
        }
        Some((self.integrate(&split, x)?, Step::PartialFractions))
    }

    /// Derivative-divides: for a subexpression u, if the integrand over u′ is a function of
    /// u alone, integrate that in u and put u back.
    fn substitution(&mut self, whole: &Expr, x: &str) -> Option<(Expr, Step)> {
        let mut candidates = Vec::new();
        collect_candidates(whole, x, &mut candidates);
        let mut taken = free_vars(whole);
        taken.insert(x.to_string());
        let t = fresh_name(&taken).ok()?;
        for u in candidates.into_iter().take(MAX_SUBSTITUTIONS) {
            let du = diff(&u, x).ok()?;
            if matches!(&du, Expr::Num(n) if n.is_int(0)) {
                continue;
            }
            self.substitution_work = self.substitution_work.checked_sub(size(whole) + size(&du))?;
            // a root is named t before simplifying: its square would simplify to what's
            // under it, which is no longer written in u
            let name = Expr::Var(t.clone());
            let (top, bottom) = if is_root(&u) {
                (replace(whole, &u, &name), replace(&du, &u, &name))
            } else {
                (whole.clone(), du)
            };
            let over = simplify(&Expr::bin(BinOp::Div, top, bottom)).expr;
            let in_t = replace(&over, &u, &name);
            if depends_on(&in_t, x) {
                continue;
            }
            let Some(found) = self.integrate_or_risch(&in_t, t.as_str()) else { continue };
            let back = substitute(&found, t.as_str(), &u).ok()?;
            return Some((back, Step::Substitution { u }));
        }
        None
    }

    /// By parts. Tabular for a polynomial P times eˣ, aˣ, sin, cos, sinh or cosh of a linear
    /// argument: ∫ P·g = Σ (−1)ᵏ P⁽ᵏ⁾·Gₖ₊₁, Gⱼ the j-th antiderivative of g. For a
    /// polynomial P (perhaps 1) times ln, atan, asin, acos or atanh of anything: u is that,
    /// dv = P dx, so ∫ = u·Q − ∫ Q·u′ with Q = ∫ P.
    fn parts(&mut self, factors: &[Factor], x: &str) -> Option<(Expr, Step)> {
        let (special, rest): (Vec<&Factor>, Vec<&Factor>) =
            factors.iter().partition(|(base, k)| *k == 1 && (repeats(base, x) || is_inverse(base)));
        let [(g, _)] = special[..] else { return None };
        let p_expr =
            rest.iter().map(|(base, k)| power_of(base.clone(), *k)).reduce(mul).unwrap_or(Expr::int(1));
        let p = poly_in(&p_expr, x)?;
        if repeats(g, x) {
            return self.tabular(&p, g, x).map(|result| (result, Step::Parts { u: p_expr, dv: g.clone() }));
        }
        // u = g (ln, atan, …), dv = P dx
        let q = integrate_poly(&p)?;
        let q_expr = poly_expr(&q, x)?;
        let du = diff(g, x).ok()?;
        let remaining = simplify(&mul(q_expr.clone(), du)).expr;
        let integral = self.integrate(&remaining, x)?;
        let result = Expr::bin(BinOp::Sub, mul(g.clone(), q_expr), integral);
        Some((result, Step::Parts { u: g.clone(), dv: p_expr }))
    }

    /// By parts with u a polynomial P (not a constant) and dv the trig powers, G = ∫ dv by
    /// `trig_power`: ∫ P·g = P·G − ∫ P′·G. ∫ x·sec²x = x·tan x + ln|cos x|. Found only
    /// where P′·G is (∫ x²·sec²x leaves ∫ x·tan x, which isn't elementary).
    fn trig_parts(&mut self, factors: &[Factor], x: &str) -> Option<(Expr, Step)> {
        let (trig, rest): (Vec<Factor>, Vec<Factor>) =
            factors.iter().cloned().partition(|(base, _)| is_trig(base));
        let times = |fs: &[Factor]| fs.iter().map(|(base, k)| power_of(base.clone(), *k)).reduce(mul);
        // sines and cosines alone are `trig_sum`'s, with its bounds
        let waves = |(base, k): &Factor| *k > 0 && matches!(base, Expr::Call(Func::Sin | Func::Cos, _));
        if trig.iter().all(waves) {
            return None;
        }
        let (dv, u) = (times(&trig)?, times(&rest)?);
        let p = poly_in(&u, x)?;
        if !p.degree().is_some_and(|d| (1..=MAX_TRIG_PARTS_DEGREE).contains(&d)) {
            return None;
        }
        let (g, _) = trig_power(&trig, x)?;
        // a logarithm in G is never integrated again: ∫ ln|cos x| goes back by parts to
        // ∫ x·tan x, round and round, and neither is elementary
        if has_log(&g) {
            return None;
        }
        let product = mul(poly_expr(&p.derivative()?, x)?, g.clone());
        let remaining = simplify(&crate::cas::canon::expand(&product).ok()?).expr;
        let integral = self.integrate(&remaining, x)?;
        let result = Expr::bin(BinOp::Sub, mul(u.clone(), g), integral);
        Some((result, Step::Parts { u, dv }))
    }

    /// Σ (−1)ᵏ P⁽ᵏ⁾·Gₖ₊₁ for a g whose antiderivatives come back to its own kind.
    fn tabular(&mut self, p: &Poly, g: &Expr, x: &str) -> Option<Expr> {
        let mut terms = Vec::new();
        let (mut derivative, mut antiderivative) = (p.clone(), g.clone());
        let mut sign = Rational::ONE;
        while !derivative.is_zero() {
            antiderivative = self.integrate(&antiderivative, x)?;
            let coefficient = poly_expr(&derivative.checked_scale(&sign)?, x)?;
            terms.push(mul(coefficient, antiderivative.clone()));
            derivative = derivative.derivative()?;
            sign = -sign;
        }
        terms.into_iter().reduce(add)
    }
}

/// `trig_integrals::trig_sum` as a method, when `parts_only` only where a polynomial
/// multiplies the trig powers.
fn sum_of_waves(factors: &[Factor], x: &str, parts_only: bool) -> Option<(Expr, Step)> {
    let (result, by_parts) = trig_sum(factors, x)?;
    (by_parts || !parts_only).then_some((result, Step::TrigSum { by_parts }))
}

/// The table: one factor, base^k, its argument linear in x. Returns the antiderivative
/// and the step.
fn table(base: &Expr, k: i64, x: &str) -> Option<(Expr, Step)> {
    // xⁿ and (ax + b)ⁿ
    if let Some((a, _)) = linear(base, x) {
        let result = power_rule(base.clone(), Rational::integer(i128::from(k)), a)?;
        return Some((result, Step::Table(if k == -1 { "1/x" } else { "power" })));
    }
    match base {
        // (ax + b)^r for a fraction r (√ and roots written as powers)
        Expr::Bin(BinOp::Pow, inner, exponent) if k == 1 && !depends_on(exponent, x) => {
            if let (Some((a, _)), Expr::Num(Number::Exact(r))) = (linear(inner, x), &**exponent) {
                return Some((power_rule((**inner).clone(), r.clone(), a)?, Step::Table("power")));
            }
            None
        }
        // b^(ax + c), e^(ax + c)
        Expr::Bin(BinOp::Pow, b, exponent) if k == 1 && !depends_on(b, x) => {
            let (a, _) = linear(exponent, x)?;
            let over_a = |e: Expr| divide(e, &a);
            if matches!(&**b, Expr::Const(Constant::E)) {
                return Some((over_a(base.clone()), Step::Table("exp")));
            }
            let ln_b = Expr::call(Func::Ln, (**b).clone());
            Some((div(over_a(base.clone()), ln_b), Step::Table("exp")))
        }
        Expr::Call(func, u) => {
            let (a, _) = linear(u, x)?;
            let found = call_table(*func, k, u)?;
            Some((divide(found.0, &a), Step::Table(found.1)))
        }
        _ => None,
    }
}

/// ∫ f(u)^k du for the functions with a table entry (the caller divides by u's slope).
pub(super) fn call_table(func: Func, k: i64, u: &Expr) -> Option<(Expr, &'static str)> {
    let u = || u.clone();
    let call = |f: Func| Expr::call(f, u());
    let ln_abs = |e: Expr| Expr::call(Func::Ln, Expr::call(Func::Abs, e));
    Some(match (func, k) {
        (Func::Sin, 1) => (Expr::negate(call(Func::Cos)), "sin"),
        (Func::Cos, 1) => (call(Func::Sin), "cos"),
        (Func::Exp, 1) => (call(Func::Exp), "exp"),
        (Func::Sinh, 1) => (call(Func::Cosh), "sinh"),
        (Func::Cosh, 1) => (call(Func::Sinh), "cosh"),
        (Func::Tan, 1) => (Expr::negate(ln_abs(call(Func::Cos))), "tan"),
        (Func::Cot, 1) => (ln_abs(call(Func::Sin)), "cot"),
        (Func::Sec, 1) => (ln_abs(add(call(Func::Sec), call(Func::Tan))), "sec"),
        (Func::Csc, 1) => (Expr::negate(ln_abs(add(call(Func::Csc), call(Func::Cot)))), "csc"),
        (Func::Sec, 2) => (call(Func::Tan), "sec²"),
        (Func::Csc, 2) => (Expr::negate(call(Func::Cot)), "csc²"),
        (Func::Sech, 2) => (call(Func::Tanh), "sech²"),
        // √u^k = u^(k/2): the power rule (√ is only ever defined for u ≥ 0, same as the
        // fractional power that writes it, so no domain is lost going back to one)
        (Func::Sqrt, k) => (power_rule(u(), Rational::new(i128::from(k), 2)?, Rational::ONE)?, "power"),
        // ∛u^k = u^(k/3), but kept as a whole power of ∛u (`cbrt_power_rule`): ∛ is defined
        // for u < 0, u^(1/3) isn't (I's gap 2), so a plain fractional power would narrow it
        (Func::Cbrt, k) => (cbrt_power_rule(u(), k)?, "power"),
        _ => return None,
    })
}

/// ∫ (ax + b)^r dx = (ax + b)^(r+1)/((r + 1)·a), and ln|ax + b|/a for r = −1.
fn power_rule(base: Expr, r: Rational, a: Rational) -> Option<Expr> {
    if r == Rational::integer(-1) {
        return Some(divide(Expr::call(Func::Ln, Expr::call(Func::Abs, base)), &a));
    }
    let up = r.checked_add(&Rational::ONE)?;
    let over = up.checked_mul(&a)?;
    Some(divide(Expr::bin(BinOp::Pow, base, rational(up)), &over))
}

/// ∫ (Bx + C)/Q for Q = ax² + bx + c, completing the square: with D = b² − 4ac,
/// ∫ 1/Q = 2/√(−D)·atan((2ax + b)/√(−D)) when D < 0, (1/√D)·ln|(2ax + b − √D)/(2ax + b + √D)|
/// when D > 0, −2/(2ax + b) when D = 0; and ∫ x/Q = ln|Q|/(2a) − (b/2a)·∫ 1/Q. What
/// partial fractions leave over a quadratic that doesn't factor.
pub(super) fn quadratic(factors: &[Factor], x: &str) -> Option<(Expr, Step)> {
    let (q, numerator) = match factors {
        [(q, -1)] => (q, None),
        [(n, 1), (q, -1)] | [(q, -1), (n, 1)] => (q, Some(n)),
        _ => return None,
    };
    // the numerator Bx + C
    let (big_b, big_c) = match numerator {
        None => (Rational::ZERO, Rational::ONE),
        Some(n) => linear(n, x)?,
    };
    let poly = poly_in(q, x)?;
    let [c, b, a] = poly.coeffs() else { return None };
    let two = Rational::integer(2);
    let discriminant =
        b.checked_mul(b)?.checked_sub(&Rational::integer(4).checked_mul(a)?.checked_mul(c)?)?;
    let slope = add(mul(rational(two.checked_mul(a)?), var(x)), rational(b.clone())); // 2ax + b
    let one_over_q = match discriminant.signum() {
        -1 => {
            let s = sqrt_of(-discriminant);
            mul(div(rational(two.clone()), s.clone()), Expr::call(Func::Atan, div(slope, s)))
        }
        1 => {
            let s = sqrt_of(discriminant);
            let ratio = div(Expr::bin(BinOp::Sub, slope.clone(), s.clone()), add(slope, s.clone()));
            div(Expr::call(Func::Ln, Expr::call(Func::Abs, ratio)), s)
        }
        _ => Expr::negate(div(rational(two.clone()), slope)),
    };
    if big_b.is_zero() {
        return Some((mul(rational(big_c), one_over_q), Step::Quadratic));
    }
    // B·∫ x/Q + C·∫ 1/Q, with ∫ x/Q = ln|Q|/(2a) − (b/2a)·∫ 1/Q
    let two_a = two.checked_mul(a)?;
    let ln_q = Expr::call(Func::Ln, Expr::call(Func::Abs, q.clone()));
    let rest = big_c.checked_sub(&big_b.checked_mul(b)?.checked_div(&two_a)?)?;
    let result = add(mul(rational(big_b.checked_div(&two_a)?), ln_q), mul(rational(rest), one_over_q));
    Some((result, Step::Quadratic))
}

/// ∫ 1/√(c + ax²) for c > 0: asin(x·√(−a/c))/√(−a) when a < 0, asinh(x·√(a/c))/√a when
/// a > 0 (1/√(1 − x²) is asin's derivative).
fn inverse_sqrt(factors: &[Factor], x: &str) -> Option<(Expr, Step)> {
    let [(Expr::Call(Func::Sqrt, q), -1)] = factors else { return None };
    let poly = poly_in(q, x)?;
    let [c, b, a] = poly.coeffs() else { return None };
    if !b.is_zero() || c.signum() != 1 {
        return None;
    }
    let (func, magnitude) = match a.signum() {
        -1 => (Func::Asin, -a),
        1 => (Func::Asinh, a.clone()),
        _ => return None,
    };
    let argument = mul(var(x), sqrt_of(magnitude.checked_div(c)?));
    Some((div(Expr::call(func, argument), sqrt_of(magnitude)), Step::Table(func.name())))
}

/// A polynomial in x with exact coefficients, term by term.
fn polynomial(whole: &Expr, x: &str) -> Option<(Expr, Step)> {
    let p = poly_in(whole, x)?;
    Some((poly_expr(&integrate_poly(&p)?, x)?, Step::Polynomial))
}

/// ∫ p, the antiderivative with constant term 0.
pub(super) fn integrate_poly(p: &Poly) -> Option<Poly> {
    let mut coefficients = vec![Rational::ZERO];
    for (n, c) in p.coeffs().iter().enumerate() {
        coefficients.push(c.checked_div(&Rational::integer(i128::try_from(n).ok()? + 1))?);
    }
    Poly::new(coefficients)
}

/// `e` as a polynomial in x with exact coefficients, or `None`.
pub(super) fn poly_in(e: &Expr, x: &str) -> Option<Poly> {
    Poly::of(&Canon::of(e)?, &Canon::of(&var(x))?)
}

/// `p` written in x.
pub(super) fn poly_expr(p: &Poly, x: &str) -> Option<Expr> {
    p.to_canon(&Canon::of(&var(x))?)?.to_expr()
}

/// Whether `e` is a rational function of x alone, with x in its denominator: what the Risch
/// algorithm's rational case takes (`integrate_rational`).
fn rational_in(e: &Expr, x: &str) -> bool {
    let only_x = free_vars(e).iter().all(|v| v == x);
    only_x
        && Canon::of(e).and_then(|c| over_one_denominator(&c)).is_some_and(|(num, den)| {
            num.to_expr().and_then(|n| poly_in(&n, x)).is_some()
                && den
                    .to_expr()
                    .and_then(|d| poly_in(&d, x))
                    .is_some_and(|d| d.degree().is_some_and(|k| k > 0))
        })
}
/// `u` = ax + b with a ≠ 0, exactly: (a, b).
pub(super) fn linear(u: &Expr, x: &str) -> Option<(Rational, Rational)> {
    let p = poly_in(u, x)?;
    match p.coeffs() {
        [b, a] => Some((a.clone(), b.clone())),
        _ => None,
    }
}

/// Whether g's antiderivatives come back to its own kind (for tabular parts): eˣ, aˣ,
/// sin, cos, sinh, cosh, of a linear argument.
fn repeats(g: &Expr, x: &str) -> bool {
    match g {
        Expr::Bin(BinOp::Pow, b, exponent) => !depends_on(b, x) && linear(exponent, x).is_some(),
        Expr::Call(Func::Exp | Func::Sin | Func::Cos | Func::Sinh | Func::Cosh, u) => linear(u, x).is_some(),
        _ => false,
    }
}

fn has_log(e: &Expr) -> bool {
    matches!(e, Expr::Call(Func::Ln, _)) || children(e).into_iter().any(has_log)
}

/// Whether g is one of the six circular functions, which `trig_power` takes.
fn is_trig(g: &Expr) -> bool {
    matches!(g, Expr::Call(Func::Sin | Func::Cos | Func::Tan | Func::Sec | Func::Csc | Func::Cot, _))
}

/// Whether g is a function by-parts takes as u: ln, atan, asin, acos, atanh.
fn is_inverse(g: &Expr) -> bool {
    matches!(g, Expr::Call(Func::Ln | Func::Log | Func::Atan | Func::Asin | Func::Acos | Func::Atanh, _))
}

/// Subexpressions of `e` that depend on x and aren't x, as u-substitution's candidates:
/// arguments of functions, bases and exponents of powers, and whole sums. Bounded by the
/// tree (at most `MAX_DEPTH` deep).
fn collect_candidates(e: &Expr, x: &str, found: &mut Vec<Expr>) {
    let mut push = |u: &Expr| {
        if depends_on(u, x) && *u != var(x) && linear(u, x).is_none() && !found.contains(u) {
            found.push(u.clone());
        }
    };
    match e {
        // the call itself (u = ln x in ln(x)/x) and its argument (u = x² in cos(x²))
        Expr::Call(_, u) => {
            push(e);
            push(u);
        }
        Expr::Bin(BinOp::Pow, base, exponent) => {
            push(base);
            push(exponent);
        }
        Expr::Bin(BinOp::Add | BinOp::Sub, ..) => push(e),
        Expr::Num(_)
        | Expr::Const(_)
        | Expr::Var(_)
        | Expr::Neg(_)
        | Expr::Bin(BinOp::Mul | BinOp::Div, ..)
        | Expr::Call2(..)
        | Expr::Diff(..)
        | Expr::Integrate { .. }
        | Expr::RootSum { .. }
        | Expr::Sum { .. }
        | Expr::Piecewise { .. }
        | Expr::Guarded(..) => {}
    }
    for child in children(e) {
        collect_candidates(child, x, found);
    }
}

/// `e` with every subtree equal to `target` replaced by `with`.
fn replace(e: &Expr, target: &Expr, with: &Expr) -> Expr {
    if e == target {
        return with.clone();
    }
    let children = children(e);
    if children.is_empty() {
        return e.clone();
    }
    e.with_children(children.into_iter().map(|c| replace(c, target, with)).collect())
}

/// √r: a fraction when r is a square (√(9/4) = 3/2), else `sqrt(r)`.
pub(super) fn sqrt_of(r: Rational) -> Expr {
    r.sqrt_exact().map_or_else(|| Expr::call(Func::Sqrt, rational(r)), rational)
}

fn depends_on(e: &Expr, x: &str) -> bool {
    free_vars(e).contains(x)
}

pub(super) fn power_of(base: Expr, k: i64) -> Expr {
    if k == 1 { base } else { Expr::bin(BinOp::Pow, base, Expr::int(k)) }
}

pub(super) fn var(x: &str) -> Expr {
    Expr::var(x)
}

pub(super) fn rational(r: Rational) -> Expr {
    Expr::Num(Number::Exact(r))
}

pub(super) fn add(a: Expr, b: Expr) -> Expr {
    Expr::bin(BinOp::Add, a, b)
}

pub(super) fn mul(a: Expr, b: Expr) -> Expr {
    Expr::bin(BinOp::Mul, a, b)
}

pub(super) fn div(a: Expr, b: Expr) -> Expr {
    Expr::bin(BinOp::Div, a, b)
}

/// e/a, skipping the division when `a` is exactly 1: a scaling factor of 1 (a linear
/// argument's own slope, or a reduction step's own denominator) is common, and dividing by
/// it anyway leaves a meaningless `/1` that costs more than tidiness — paired with an
/// unrelated, sizable sibling term in a sum (the other term of `∫ f + g`), that extra
/// division made `simplify` pathologically slow (found profiling a reported quadratic
/// integration cost; `tests/stress.rs`'s `interval_guards_have_a_cost_limit`).
pub(super) fn divide(e: Expr, a: &Rational) -> Expr {
    if *a == Rational::ONE { e } else { div(e, rational(a.clone())) }
}
