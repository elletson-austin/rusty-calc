# Numbers: exact integers and fractions (O4)

Status: decided (O4a–O4c to build) · Front: O, then C · Touches: mathcore (rational.rs, number.rs, canon.rs, poly.rs, factor.rs, linear.rs)
Dates: decided 2026-11-24

The design record for exact numbers: what exists, where its limits come from, and the plan.
C1's design (`cas/c1-canon.md`) made numbers exact (`Number = Exact(Rational) | Approx(f64)`,
typed decimals exact, `approx(…)` marks approximate); C2 decision 10 (`cas/c2-polynomials.md`)
made every overflow turn approximate *and be marked* `approx(…)`, so an inexact result can
never pass for exact. Both stay.

## What was found (2026-11-24)

- **The swap to bigger integers wasn't contained.** `rational.rs` said only it knows what's
  inside a `Rational`, but its API speaks i128 (`numer()`, `denom()`, `integer(i128)`,
  `to_integer()`, and `Number::exact_integer()`), and `factor.rs`, `canon.rs` and `poly.rs`
  do their own i128 arithmetic on what it returns (`TRIAL_LIMIT`, `SHARE_LIMIT`, divisor
  search). A switch would touch four files, not one.
- **Four copies of an integer gcd:** `rational.rs:29` (C1a, private, u128), `canon.rs:653`
  (C2a), `poly.rs:262` (C2b), `factor.rs:517` (C2c), each written in its own step because
  the first was private. They already differ at i128::MIN (one takes the absolute value
  before the loop, which would panic there; each relies on its own comment saying that
  value never arrives). The "content and common denominator" loop is also written twice
  (`poly.rs:183`, `factor.rs:266`). The user's reaction: "that's insane: why are there 3
  copies of gcd in the first place?" A mistake made across sessions, not a decision.
- **Of the "three open i128 limits", two are about numbers.** The stack margin (C2c′ as
  built, `cas/domain.md`) is the parser's recursion depth, unrelated to i128: it moves to
  O2's parser redesign.
- **The two real limits are coefficient growth in the algorithms**, more than i128's size:
  `Poly::gcd` overflows near degree 8 because Euclid's algorithm over fractions grows
  coefficients exponentially even when the gcd is small; `solve_linear` fails near 15
  distinct roots because Gaussian elimination over fractions grows entries the same way.
  Bigints alone would turn these overflows into slowness. Real CASes (Mathematica, Maple,
  SymPy, FLINT) have arbitrary-size integers *and* algorithms that control the growth.
- **Coursework fits i128:** a 10×10 determinant with entries up to 100 is at most about
  3·10²⁴ (Hadamard's bound); i128 holds about 1.7·10³⁸.

## Decisions (2026-11-24, in a menu and the user's words)

1. **Leave a place for arbitrary-size integers; don't add them.** In the user's words:
   "I don't see needing bigints as a pain point right now and it is a low priority since
   it also adds a dependency, so leave a place for arbitrary size integers but it is low
   on the list to add." The place is an `Integer` type (O4a).
2. **Better algorithms first**, staying on i128: the limits move far out, still exact.
   Bigints only when something real needs them.
3. **Homemade or a crate is decided when bigints are needed.** The trigger: an exact
   result a course needs that i128 can't hold. Then: our own (mathcore stays dependency
   free; only +, −, ×, division with remainder, gcd; a Track C piece) or an established
   crate (mathcore's first dependency, checked by hand against the determinism rules,
   CLAUDE.md: ask first).

## Plan

- [ ] **O4a. One home for exact integers.** A new `Integer` type in mathcore (i128 inside,
      private), with what callers need: checked arithmetic, `gcd`, `lcm`, `abs`,
      comparisons, divisors for the rational-root search. `Rational`'s parts become
      `Integer`; the four gcd copies and the two content loops are deleted in favor of
      one each. Callers (`canon`, `poly`, `factor`, `number`, `linear`) use `Integer`, never
      i128. No behavior change: every test passes unchanged, and a property pins `gcd`
      against the old results. After it, moving to bigints changes `Integer`'s file only.
      A rule goes into CLAUDE.md so it doesn't happen again (below).
- [ ] **O4b. `Poly::gcd` by the primitive remainder sequence** (or subresultant; the
      choice in its own design, with how other CASes do it): coefficients kept whole and
      divided by their content at each step, so they stay near the size of the answer.
      A test that degree-8 (and higher) gcds that overflow today come out exact.
- [ ] **O4c. `solve_linear` fraction-free (Bareiss elimination):** every intermediate entry
      is a determinant of the input, so it stays small and exact. A test that 15+ distinct
      roots in `apart` work.

O4b and O4c are Track C work (their notes go in `cas/c2-polynomials.md` as built); O4a
comes first, since both build on `Integer`.

## The rule (for CLAUDE.md, with O4a)

**One home per helper.** Before writing a helper (a gcd, a bound, a conversion), search for
an existing one; if it's private where it lives, make it shared there rather than copying
it. Integer arithmetic lives in `Integer`, fraction arithmetic in `Rational`.
