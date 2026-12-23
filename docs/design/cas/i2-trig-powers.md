# I2: trig powers

Status: built · Front: I · Touches: mathcore (cas/integrate.rs, cas/trig_integrals.rs)
Dates: discussed and decided 2026-11-29, built 2026-11-30

Front I's second step: the trig integrals of a Calc II course (Stewart §7.2), left for later
by C3's decision 6 (`c3-integration.md`).

## Where it starts

Measured 2026-11-29 on 38 textbook trig integrals: 8 found, all by u-substitution
(sin²x·cos x, sin x·cos x, tan x·sec²x, tan x·sec x, sin x/cos x, sin x/cos²x,
cot x·csc²x, tanh²x). Not found: every power the substitution can't reach (sin²x, sin³x,
cos⁴x, sin²x·cos²x, tan²x, tan³x, sec³x, sec⁴x, cot²x, csc³x), products of different angles
(sin 2x·cos 3x), and 1/cos²x (the table has sec², but Canon keeps 1/cos²).

How others do it: big CAS rewrite trig as exponentials (e^(ix)), where products become sums
and everything integrates as e^(ikx)/(ik); it covers every rational function of sin and
cos, and Risch needs that form. Ruled out here: it needs complex numbers (C4b, Step 8),
answers come back unlike the textbook's, and the tan(x/2) route gives antiderivatives that
jump at x = π (against C3's decision 2: one continuous function to plot). SymPy's
`manualintegrate` and Rubi use textbook rules, as this step does.

## Decisions (2026-11-29, the user's, in menus)

1. **Scope:** sinᵐ·cosⁿ, tanᵐ·secⁿ and cotᵐ·cscⁿ for whole powers, and products of
   different angles (sin(ax + b)·cos(cx + d), sin·sin, cos·cos), every argument linear.
   Rejected for now: the hyperbolic mirror (sinhᵐ·coshⁿ).
2. **Reduction formulas, for every power, odd ones included:** ∫ sin²x is
   x/2 − sin x·cos x/2, and ∫ sin³x is −sin²x·cos x/3 − 2cos x/3 (the textbook's
   −cos x + cos³x/3 differs by a constant). One formula per family, the answer in powers
   of the same functions. Rejected: half-angle answers (x/2 − sin(2x)/4); textbook
   strategies for odd powers with reduction for the rest.
3. **Each rule cites Stewart by section** (*Calculus*, 9th edition), in this file and in the
   rule's doc comment. A rule Stewart doesn't state as such says so, and this file gives
   its one-line derivation. Rejected: full proofs written out; online sources.

## The rules, and where they're proved

All for u = ax + b, the result divided by a, as the table does. Each is checked by
differentiating it (decision 7 of C3: the tests are the run-time check's substitute).

| Rule | Valid for | Source |
|---|---|---|
| ∫ sinᵐcosⁿ = −sinᵐ⁻¹cosⁿ⁺¹/(m+n) + (m−1)/(m+n) ∫ sinᵐ⁻²cosⁿ | m ≥ 2, m + n ≠ 0, any whole n | Stewart §7.1 proves the n = 0 case (∫ sinⁿ) by parts; the mixed form: below |
| ∫ sinᵐcosⁿ = sinᵐ⁺¹cosⁿ⁻¹/(m+n) + (n−1)/(m+n) ∫ sinᵐcosⁿ⁻² | n ≥ 2, m ≥ 0, m + n ≠ 0 | as above (∫ cosⁿ is a §7.1 exercise) |
| ∫ tanᵐsecⁿ = tanᵐ⁺¹secⁿ⁻²/(m+n−1) + (n−2)/(m+n−1) ∫ tanᵐsecⁿ⁻² | n ≥ 2, m ≥ 0, m + n ≠ 1 | m = 0 (∫ secⁿ) is a §7.1 exercise (by parts); the mixed form: below |
| ∫ tanᵐsecⁿ = tanᵐ⁻¹secⁿ/(m+n−1) − (m−1)/(m+n−1) ∫ tanᵐ⁻²secⁿ | m ≥ 2, n ≥ 0 | n = 0 (∫ tanⁿ) is a §7.1 exercise |
| ∫ cotᵐcscⁿ: the two above with tan → cot, sec → csc, and each first term negated | as above | §7.2 (its closing remarks on cot and csc) |
| sin A cos B = ½[sin(A − B) + sin(A + B)], sin A sin B = ½[cos(A − B) − cos(A + B)], cos A cos B = ½[cos(A − B) + cos(A + B)] | A, B linear, different slopes | Stewart §7.2, the product-to-sum identities |
| tan, sec, cot, csc, tan·sec, cot·csc, sin·cos (where the reductions end) | m, n ∈ {0, 1} | the table (C3), Stewart §7.2 |

**The mixed forms, derived** (Stewart's method in §7.1, not stated there): differentiate
the first term. (sinᵐ⁻¹cosⁿ⁺¹)′ = (m−1)sinᵐ⁻²cosⁿ⁺² − (n+1)sinᵐcosⁿ, and with
cos² = 1 − sin² that is (m−1)sinᵐ⁻²cosⁿ − (m+n)sinᵐcosⁿ; solve for ∫ sinᵐcosⁿ. Likewise
(secⁿ⁻²tanᵐ⁺¹)′ = (m+n−1)tanᵐsecⁿ − (n−2)tanᵐsecⁿ⁻² by tan² = sec² − 1, and
(tanᵐ⁻¹secⁿ)′ = (m+n−1)tanᵐsecⁿ + (m−1)tanᵐ⁻²secⁿ. The cot/csc rules follow from
x → π/2 − x.

(The sections are from memory of the 8th edition, which 9e keeps for chapter 7; not checked against 9e (the user's call, 2026-11-30). Exercise numbers differ between editions, so none are given.)

## The design (to refine when building)

```text
cas/trig_integrals.rs  trig_power(factors, x) → Option<(Expr, Step)>
                       product_to_sum(factors, x) → Option<(Expr, Step)>
                       pure; the reductions are loops, not calls back into the integrator
cas/integrate.rs       product(): trig_power and product_to_sum right after the table
                       Step::Reduction(&'static str)  "sinᵐcosⁿ", "tanᵐsecⁿ", "cotᵐcscⁿ"
                       Step::ProductToSum
```

- **One argument, one family.** The factors that are trig functions of the same u are
  counted as sinᵖcos^q (tan = sin/cos, sec = 1/cos, …: 1/cos²x is sec²x). Then:
  p, q ≥ 0 → the sin/cos rules; q < 0 ≤ p ≤ −q → tanᵖsec^(−q−p); p < 0 ≤ q ≤ −p →
  cot^q csc^(−p−q); q < 0 with p > −q → the first sin/cos rule (valid for any whole n)
  until p ≤ −q. Both negative (sec·csc) is not found, unless u-substitution finds it.
  Factors that aren't trig functions of u (x·sin²x) leave it to the other methods.
- **Answers today stay the same:** where u-substitution already finds an integral, the
  end cases give its answer (sin x·cos x is sin²x/2). Checked by the parity tests.
- **Bounded:** powers up to `MAX_TRIG_POWER` (24, about a dozen terms in the answer); one
  attempt from the budget, however many reductions; past the bound, not found.
- **Definite integrals** need nothing new: sinⁿ and cosⁿ are defined everywhere, so
  ∫₀^π sin²x is π/2 exactly (C3's decision 5).
- **Tests:** a §7.2 table in `tests/integrate.rs`, each answer differentiated back; the
  random integrands in `properties.rs` gain trig powers and products, with the share found
  measured again; stress: sin(x)^24·cos(x)^24 and the bound.

## I2 as built (2026-11-30)

`cas/trig_integrals.rs`: `trig_power` (the three families' reductions, loops summing terms
with the coefficient of the integral still left) and `product_to_sum` (a rewrite);
`Step::Reduction(family)` and `Step::ProductToSum`. `MAX_TRIG_POWER` = 24 is exported.

What differs from the design:
- **After u-substitution, not right after the table.** Then everything it found before I2
  is found the same way, by it (sin²x·cos x stays sin³x/3), with no special end cases; and
  u-substitution leads into the reductions (∫ x²·sin²(x³) = (x³ − sin(x³)·cos(x³))/6).
- **The mirror of "more sin than 1/cos"**: cosᵐ/sinⁿ with m > n lowers m by the cos rule
  until cot·csc (∫ cos³x/sin²x = −2csc x + cos²x/sin x). The cos rule holds for any whole m
  by the same derivation as the sin rule.
- **∫ du ends as a·x, not u**, so ∫ sin²(3x + 1) is (3x − sin(3x + 1)·cos(3x + 1))/6, with no
  stray 1/6.
- **Product-to-sum** calls back into the integrator once for the sum (each term is a table
  entry or a constant). Any A ≠ B is taken, not only different slopes (sin x·cos(x + 1)
  gives a constant term). The difference is written with a positive slope (sin is odd, cos
  even): ∫ sin 2x·cos 3x = (5cos x − cos 5x)/10, not cos(−x).
- **The bound is per factor** (|k| ≤ 24 for each trig function). The help text didn't
  need a change.

Found:
- ∫₀^π sin²x printed `(pi - sin(pi)*cos(pi))/2`: Canon's `exact_value` knew sin and cos
  only at 0. Fixed right after (2026-11-30, the user's call): the six trig functions at
  multiples of π/2 are exact numbers (`trig_at_quarter_turn` in canon.rs; tan(π/2),
  csc(π), cot(0) stay written, undefined), so it prints `pi/2`. `sin(pi)` reads as 0
  everywhere now, and `sin(pi)/sin(pi)` is `0 {0 ≠ 0}`, a guard that fails (no value),
  where it was `1 {sin(pi) ≠ 0}`. No parity test covered it.
- Not found yet: x·sin²x (parts would need the reduction first), powers of two angles
  (sin²2x·cos 3x), sec·csc (both negative; the design's choice). Todos.
  All three are found now: "Beyond I2, as built", below.
- Tests: a §7.2 table in `tests/integrate.rs` (each answer differentiated back); a property
  (`trig_powers_are_found`: every sinᵐcosⁿ, tanᵐsecⁿ, cotᵐcscⁿ, sinᵐ/cosⁿ, cosᵐ/sinⁿ,
  m, n < 9, of a linear argument, is found and differentiates back) in place of
  re-measuring the random integrands' share; stress: the bound in each family.

## Beyond I2, as built (2026-12-22)

What I2 left (x·sin²x, sin²2x·cos 3x, sec·csc), all in `cas/trig_integrals.rs`.

**sec·csc** (p, q < 0 in the table above): `trig_power` now integrates ∫ cscᵐsecⁿ
(`Step::Reduction("cscᵐsecⁿ")`), m, n ≤ `MAX_TRIG_POWER`, by the two sin/cos rules solved
for the integral with the higher reciprocal power:

| Rule | Valid for |
|---|---|
| ∫ cscᵐsecⁿ = cscᵐ⁻¹secⁿ⁻¹/(n−1) + (m+n−2)/(n−1) ∫ cscᵐsecⁿ⁻² | n ≥ 2, m ≥ 0 |
| ∫ cscᵐsecⁿ = −cscᵐ⁻¹secⁿ⁻¹/(m−1) + (m+n−2)/(m−1) ∫ cscᵐ⁻²secⁿ | m ≥ 2, n ≥ 0 |
| ∫ sec·csc = ∫ (tan + cot) = ln\|tan\| (by 1 = sin² + cos²) | the end case |

(sec⁻¹ is cos.) So ∫ sec x csc x = ln|tan x|, ∫ sec³x csc x = sec²x/2 + ln|tan x|.

**`trig_sum`**: a polynomial P times sinᵏ(ax + b)·cosˡ(cx + d)·…, any number of factors,
a to d exact. The product is written as a sum of sines, or of cosines, one linear argument
each, by multiplying in one factor at a time with the product-to-sum identities (which is
power reduction: sin²x = (1 − cos 2x)/2), keeping (a, b) → coefficient in a `BTreeMap`. Then
each wave times P by parts, in closed form: with U = P/a − P″/a³ + … and V = P′/a² − P‴/a⁴ +
…, ∫ P cos = U sin + V cos and ∫ P sin = −U cos + V sin; a = 0 integrates P alone. Step:
`Step::TrigSum { by_parts }`. No recursion into the integrator.

- **Answers are in multiple angles** (∫ x sin²x = (2x² − 2x sin 2x − cos 2x)/8), unlike
  decision 2's powers of the same functions for one angle, which is unchanged: with a
  polynomial the textbook route is the half-angle one, and at several angles there is no
  "same function" to keep.
- **Where it sits:** with a polynomial, before `expanded` (so (x + 1)²·sin²x stays one
  polynomial and one method; none of these was found before); without one, after `parts`,
  so `trig_power`, `product_to_sum` and u-substitution answer what they did before. A single
  sine or cosine to the first power is left to the table and `parts`.
- **Bounds:** each power ≤ 24, all together ≤ 48; P of degree ≤ 12; waves × (degree + 1) ≤
  64 (`MAX_TRIG_SUM_TERMS`: a longer sum is deeper than `MAX_DEPTH` allows the canonical
  form). So x¹²·sin⁷x is found and (x + 1)¹²·cos⁸x (5 waves × 13) isn't.
- **Still not found**, falling to the Risch algorithm, which doesn't decide trig functions,
  so "can't tell": past the bounds; a polynomial times tan, sec, cot or csc (x·sec²x, though
  elementary; x·tan x is not); tan, sec, … or negative powers at several angles
  (sec x·sec 2x, sin 3x/cos x); arguments without exact slope and shift (sin πx, sin ax);
  a polynomial with irrational or symbolic coefficients that stay with x (constants in front
  are taken out first); trig with eˣ or ln (eˣ sin²x); the hyperbolic mirror (built below).
- **Tests:** `tests/integrate.rs`, four functions from `polynomials_times_trig_powers`;
  properties `polynomials_times_trig_powers_are_found` and `sec_csc_powers_are_found`;
  stress `trig_sums_and_sec_csc_at_the_bounds`; six regression lines. Two examples in
  `not_found_says_so` are found now and were replaced (sec·sec 2x, x·tan x).

## sinhᵐcoshⁿ, as built (2026-12-23)

Decision 1 left the hyperbolic mirror out; since `simplify` took cosh² − sinh² = 1
(C5), (1 + sinh²x)·cosh x is cosh³x, which u = sinh x no longer sees, and its integral came
out in exponentials. `sinh_cosh` in `cas/trig_integrals.rs`, through `trig_power`
(`Step::Reduction("sinhᵐcoshⁿ")`), m, n ≥ 0, ≤ `MAX_TRIG_POWER`, one linear argument.

| Case | What's done |
|---|---|
| n odd | ∫ tᵐ(1 + t²)^((n−1)/2) dt at t = sinh u (`odd_power`) |
| else m odd | ∫ tⁿ(t² − 1)^((m−1)/2) dt at t = cosh u |
| both even | sinhᵐcoshⁿ = sinhᵐ⁻¹coshⁿ⁺¹/(m+n) − (m−1)/(m+n) ∫ sinhᵐ⁻²coshⁿ, then sinhᵐ⁺¹coshⁿ⁻¹/(m+n) + (n−1)/(m+n) ∫ sinhᵐcoshⁿ⁻² |

(Derived as the sin/cos rules above, with cosh² = 1 + sinh².)

- **Odd powers differ from decision 2's sin and cos** (which reduce them too): the reduction
  gives ∫ cosh³x as (sinh x·cosh²x + 2 sinh x)/3, which `simplify` doesn't bring to
  sinh³x/3 + sinh x, the answer u = sinh x gave before C5.
- u-substitution runs first, so ∫ sinh x·cosh x is still sinh²x/2.
- Not done: tanh, sech, coth, csch powers, and negative powers.
