# C5: trig identities by polynomial reduction

Status: built · Front: C · Touches: mathcore (cas/identities.rs, cas/simplify.rs)
Dates: designed and built 2026-12-22

`decisions.md`'s C5: replace sin u, cos u by s, c and reduce modulo s² + c² − 1.

## Where it starts

Before this, `simplify` knew no identity between functions: the canonical form (c1-canon.md)
treats `sin(x)` and `cos(x)` as two unrelated atoms, so `sin(x)^2 + cos(x)^2` stayed as
written, and so did a guard or denominator built from it.

## Decisions

Chosen while building, for the user's review (none are the user's yet):

1. **Only the Pythagorean identity** for sin and cos of the same argument. The same argument
   means the same canonical form: sin(x + x) and cos(2x) meet; sin(2x) and sin(x) don't,
   and neither do sin(−x) and sin(x).
2. **Nothing gets worse.** A rewrite is taken only when it's shorter (fewer nodes) *and* has
   fewer terms or a lower degree in sin and cos, with neither going up. So 1 − sin²x is
   cos²x and sin⁴x − cos⁴x is 2sin²x − 1, but cos²x − sin²x is not rewritten as
   1 − 2sin²x (shorter, not simpler), and the reduction formulas' answers (I2,
   `-(sin(x)^2*cos(x) + 2*cos(x))/3`) keep their shape.
3. **Which form:** both are tried, c² → 1 − s² and s² → 1 − c². The one with fewer terms,
   then lower degree, then fewer nodes wins; on a full tie, the form in sin.
4. **Not for a line that asks for a form** (`expand(…)`, `factor(…)`).

## The design

The Gröbner basis of the ideal ⟨sᵢ² + cᵢ² − 1⟩, over the arguments uᵢ, is those generators
themselves (their leading terms cᵢ² share no variable), so the normal form needs no
Buchberger: substitute cᵢ² → 1 − sᵢ² and multiply out. Anything that is 0 by these
identities is 0 in that form, so it's always found (within the bounds).

- `cas/identities.rs`: `applied(expr)`. The sums it looks at are the whole expression and
  the arguments of calls and the operands of products, quotients and powers, inside first
  (so `(x + 1)^5*(sin^2 + cos^2)` doesn't expand the fifth power). In a sum, only the terms
  with a sine or cosine are multiplied out. Every argument in one form, then (with several)
  one argument at a time. Not inside `Σ`, piecewise, `rootsum`, `diff`, `integrate` or
  guarded parts.
- `cas/simplify.rs`: applied to the result after the expanded form is weighed, and to each
  guard's piece before pieces are compared, so `1/(sin^2 + cos^2)` needs no guard and
  `ln(x + sin^2 + cos^2)` is `ln(x + 1)` with no extra condition. What a rewrite does cancel
  becomes a guard: `(1 - cos(x)^2)/sin(x)` is `sin(x) {sin(x) ≠ 0}`.
- Bounds: 64 sums, 8 arguments, 500 terms after expanding (itself under expanding's work
  limit), powers to 32, 4 rounds.

## Open questions

- Double angles and parity: built, below.
- The other Pythagorean pairs: built (round 25, below).
- A quotient isn't reduced as a whole: `cos(x)^2/(1 - sin(x))` stays, though it's
  1 + sin x.

## As built

2026-12-22. As designed. No regression answer changed. The first version took any shorter
form; that changed `diff(sin(x)*cos(x))` to `-2*sin(x)^2 + 1` and the I2 answer for ∫sin³x
to `cos(x)^3/3 - cos(x)`, hence decision 2's second half.

Checked by: `mathcore/tests/simplify.rs` (the C5 section), `properties.rs`
(`trig_identities_keep_the_value`), `stress.rs` (`trig_identities_are_bounded`).

## Logs of exact numbers

Added the same day: `∫₂³ 1/(x² − 1)` printed `-ln(1/3)/2 + ln(0.5)/2`; it's `ln(3/2)/2` (a log's exact argument prints as a fraction).
The same place as the trig identity (`cas/logs.rs`, called from `identities.rs`'s walk).

**Normal form** (chosen while building, for the user's review): the terms of a sum that are an
exact fraction times ln r, r an exact positive number, become one term g·ln P: g the gcd of
the fractions, P the product of the rᵢ^(aᵢ/g), and P ≥ 1 (the sign goes to g). So
`ln(2)/2 + ln(3)/3` is `ln(72)/6`, `ln(2) - ln(3)` is `-ln(3/2)`, `ln(8) - 3*ln(2)` is 0.
`log` is the natural log here, so it combines too and prints as `ln`.

**Two more rules** (the user's call, 2026-12-25; built in round 30):

- *A log of a number below 1 turns over*: `ln(1/3)` is `-ln(3)`, `ln(2/3)` is `-ln(3/2)`. In
  Canon (`canon/rules.rs`, `turned_over`), so the CAS has one spelling: `ln(1/3) + ln(3)` is 0
  to everything that asks, and `1/ln(1/3)` is `-1/ln(3)`. `solve` builds its logs by hand
  (`cas/isolate.rs`), so it has the rule too: `e^x = 1/3` is `x = -ln(3)`, `(1/2)^x = 3` is
  `x = -ln(3)/ln(2)` (one sign, in front), and back, `ln(x) = -ln(3)` is `x = 1/3`, where it
  said `e^(-ln(3))`.
- *Logs with the same other factors combine*: `x*ln(2) + x*ln(3)` is `x*ln(6)`, `ln(2)/x +
  ln(3)/x` is `ln(6)/x`, `pi*ln(2) + pi*ln(3)` is `pi*ln(6)`. Each set of other factors by
  itself, with the bounds below; one set past them no longer stops another.

Compared with the code before, on random inputs: 670,000 integrals, definite integrals and
`simplify`s, and 185,000 equations, critical points and equilibria. None lost an answer and
none changed in value; `simplify` and integrals take about 4% longer.

Left apart: a single log above 1 (`3*ln(2)`), logs of anything with a variable (ln x +
ln y isn't ln(xy) where both are negative) or of a number that isn't an exact positive one,
different other factors (`x*ln(2) + y*ln(3)`), a term with two logs of numbers (`ln(2)*ln(3) +
ln(2)*ln(5)`: either could be the other's factor), and past the bounds: 32 terms, exponents to 64, P about 64 bits (so the number printed stays readable).

Checked by: `simplify.rs` (the logs section), `properties.rs`
(`combined_logs_keep_the_value`, `logs_beside_other_factors_keep_the_value`), `stress.rs` (`combining_logs_is_bounded`), regression
lines; one answer in `integrate.rs` changed to `ln(3/2)/2`.

**Cost on deep nests** (found by the full tier's
`the_jacobian_path_of_the_hessian_determinant_fits_half_the_stack` after the merge): every
`ln` counted as something to do, so on a nest of 97 logs each guard's piece was walked and
looked at again at every level of every derivative (16 s → 26 s per call, past the test's
60 s). Now `identities::has_work` asks in one walk whether anything can apply at all (two
sines or cosines, or one under a power, or two logs of numbers); when the input has nothing,
neither the result nor the guards' pieces are touched. And a sum past 1000 nodes, or a
guard's piece past 200, is left as it is.

**Only what's in the sum itself counts** (2026-12-25). `has_work` asked the whole subtree, so
every level of `sin(sin(…))` counted two sines and was worked out again (`Canon::of` several
times per level): 70–95% of `simplify`'s time on trig and root nests. `site` now asks
`has_work_here`: the sum's own terms, through products and whole powers, not into calls or
other exponents, which `walk` has been to already. A product that's part of a bigger product
isn't looked at by itself, and parity collects the arguments only when one has a minus. The
64 sums are now spent only on sums with something to do, so a few big integrals come out
shorter (∫(csc² + cot²)⁶). Timings: c1-canon.md, "Nests, as built".

Found on the way, older than this: a root's two forms are compared by the size of the whole,
so an identity reduced beside the root can pay for the longer one. `cbrt((x + pi +
csc(x)*(cosh(3)^2 - sinh(3)^2))^4)` is `u*cbrt(u)`, while without the identity it stays
`cbrt(u^4)`. Both are right.

## Squares of square roots

Added 2026-12-22 (a gap found in rounds 21–22): `simplify` left `sqrt(x)^2`. It's x wherever
√x has a value, so an even power of `sqrt(u)` or `u^(1/2)` is written without the root, and
the guards keep u ≥ 0 (`x {x ≥ 0}`). Odd powers stay. Not for a u with i in it, or a number
known to be negative (`sqrt(-1)^2`). A guard √v ≥ 0 beside v ≥ 0 says nothing and is dropped
(`sqrt(sqrt(x))^2` is `sqrt(x)`). u-substitution names a root u = √v before simplifying the
integrand over u′, or (√v)² would turn into v and hide u.

Checked by: `simplify.rs`, `properties.rs` (`squared_roots_keep_the_value`).

## Parity and double angles

Added 2026-12-23 (the user's picks of 2026-12-22), both in `cas/identities.rs`.

**Parity.** sin(−u) = −sin u, cos(−u) = cos u, tan(−u) = −tan u. Taken whether or not it's
shorter. An argument negative as a whole (every term, the number too) is negated; one that
only starts negative (1 − x) only where its negative is also an argument, so
`sin(1 - x) + sin(x - 1)` is 0 and `sin(1 - x)` alone keeps its argument. Not where the
expression has a (−1)ⁿ, which Canon writes by the `{n in Z}` guards that aren't at hand.
sec, csc, cot followed in round 25 (below).

**Double angles.** Where a sum has sin 2u or cos 2u *and* sin u or cos u, a second candidate
writes them in u (2 sin u cos u; cos² u − sin² u), then the Pythagorean choices apply to it.
It's taken if shorter with neither more terms nor a higher degree, so it may tie in both
(`sin(2*x)/sin(x)` is `2*cos(x) {sin(x) ≠ 0}`). tan 2u is left.

**What this changed.** u-substitution simplifies the integrand over u′, so
∫ sin x·sin 2x is now `2*sin(x)^3/3` (was `(3*sin(x) - sin(3*x))/6`). A crash found on the
way, older than this: an identity beside a division by zero (`cos(x)^2/0`) recursed without
end in the degree count.

Checked by: `simplify.rs`, `properties.rs` (`parity_and_double_angles_keep_the_value`).

## The other pairs, and roots of powers (round 25)

**Pairs.** The same reduction over `FAMILIES`, each c² = 1 ± s²: (sin, cos), (tan, sec),
(cot, csc), (sinh, cosh). So 1 + tan²u is sec²u, sec²u − 1 is tan²u, csc²u − cot²u is 1,
cosh²u − sinh²u is 1. `degree` counts all of them. tan and sec are defined at the same
places (so are cot and csc): when a rewrite loses both, or loses tan beside sec, only one
condition is kept (`said_by_twin`, the one hook in `simplify.rs`). sech² + tanh² = 1 isn't
done.

**Parity** also for sec (even), csc and cot (odd).

**Roots of powers.** √(u^m), m odd, is u^((m−1)/2)·√u (both sides need u ≥ 0; `note` writes
the condition as √u's, so it prints `{x ≥ 0}`); ∛(u^m) is u^(m div 3)·∛(u^(m mod 3));
(∛u)^(3k) is uᵏ. Taken as written when no bigger (√(x³) is x√x), since `simplify` never
gives something bigger: √(x⁵) stays, and x²√x − √(x⁵) is 0 all the same. √(x²) and √(x⁶)
stay (|x|). (√u)³ and (∛u)⁴ stay as written ("odd powers stay"), but are read as u·√u
where that shortens the whole, so (√x)³ − x√x is 0. A root that stays is only written
beside u when u has no root of its own: u appears twice, and nested roots would double at
every level (found by the stress case: 30 levels of √(…³) took 150 s).

**What this changed in the integrator.** It takes u·√u (u linear) as one power (`one_base`),
or ∫(√x)³ would have been lost; it names a cube root before simplifying in a substitution,
as a square root. The integrand is simplified first, so ∫(1 + tan²)/(1 + tan²)-like
integrands are now found (1/(1 + tan²x), 1/(cosh²x − sinh²x)). Worse: ∫(1 + sinh²x)·cosh x
is ∫cosh³x, answered in exponentials (correct; was sinh³/3 + sinh), because there is no
rule for powers of sinh and cosh; ∫cosh³x always was.

Checked by: `simplify.rs`, `properties.rs` (`pythagorean_pairs_keep_the_value`,
`roots_of_powers_keep_the_value`), `stress.rs` (`pythagorean_pairs_and_roots_are_bounded`).

**A root written as a power is a root** (2026-12-25). `simplify(sqrt(x^3))` was `x*sqrt(x)`
while `(x^3)^(1/2)` stayed: `has_work` looked under a root's power only for the calls.
`u^(1/2)` and `u^(1/3)` now count as roots, and what comes out of them is written with the
call (`(x^4)^(1/3)` is `x*cbrt(x)`). `cbrt` is defined for every u and `u^(1/3)` only for
u ≥ 0, so a result that lost that says so (`(x^3)^(1/3)` is `x {x ≥ 0}`), and `u^(1/3)` is
not an `is_root`, which the integrator asks. Three things follow:

- The two spellings are weighed alike (`spelled_size`: a power's exponent is one node the
  call doesn't have), or `(sin(x)^3)^(1/2)` would be rewritten where `sqrt(sin(x)^3)` isn't.
- The piece a root of w^m needs is w's own (`guards.rs`, `note_power`), as for `sqrt`; a cube
  root of an even power needs none. Otherwise the identities rewrote the piece into
  `{x*sqrt(x) defined}`.
- Not covered: exponents 3/2 and -1/2 (`(x^3)^(3/2)` stays).

Release, 40 deep, µs, before → after: `sqrt(1 + …)` 346 → 355, `(1 + …)^(1/2)` 450 → 471,
`cbrt(1 + …)` 123 → 127, `(1 + …)^(1/3)` 422 → 477, `sqrt((…)^3)` 2872 → 2990,
`((…)^3)^(1/2)` 244000 → 4600.

## Quotients of a pair, as built (2026-12-28, round 35 C4)

`identities/quotient.rs`: term by term, the even powers of one function written by the other
(both ways), `Poly`'s gcd taken out, kept when the term is shorter, with no more terms above
and below together (a 1 below counts none) and no higher degree. The cancelled factor is a
condition by the usual machinery. A 0 below (`cos(x)^2/0`) is left alone. Not cancelled: a
top that isn't a polynomial in one of the pair, as `cos(x)^3/(1 - sin(x))`.
