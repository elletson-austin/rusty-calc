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

- Double angles (sin 2x = 2 sin x·cos x) and parity (sin(−x) = −sin x).
- tan, sec, cot, csc: left alone (1 + tan²x isn't sec²x here). sinh and cosh likewise
  (cosh² − sinh² = 1 is the same reduction with a sign).
- A quotient isn't reduced as a whole: `cos(x)^2/(1 - sin(x))` stays, though it's
  1 + sin x.

## As built

2026-12-22. As designed. No regression answer changed. The first version took any shorter
form; that changed `diff(sin(x)*cos(x))` to `-2*sin(x)^2 + 1` and the I2 answer for ∫sin³x
to `cos(x)^3/3 - cos(x)`, hence decision 2's second half.

Checked by: `mathcore/tests/simplify.rs` (the C5 section), `properties.rs`
(`trig_identities_keep_the_value`), `stress.rs` (`trig_identities_are_bounded`).
