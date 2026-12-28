# Front V: confidence in an answer, and honesty when there isn't one

Status: front opened 2026-12-23 (the user) · Front: V · Touches: mathcore (every module that answers), document (the rows that show answers and reasons)
Dates: opened 2026-12-23; V1 accepted in principle 2026-12-23
Checked by: V1 and V2 by `mathcore/tests/certify.rs` (and a property each way); the
checks of §3 by `mathcore/tests/properties.rs` and each feature's own file; §4's coverage
by `mathcore/tests/completeness.rs` (O9b's report, which becomes this front's metric).

The front that makes answers trustworthy. Two halves, from the user's statement of it
(§1): **every answer the program gives should be one it has checked**, and **every
question it cannot answer should come back with a true and specific reason**. The means
are whatever is cheap — formal methods where they happen to be cheap and useful, ordinary
re-checking everywhere else, which is most places.

Extends [verdict.md](verdict.md) (O9a, which built the answer type) from "every answer
says which kind it is" to "every answer of the first kind has been checked, and every
answer of the third kind is telling the truth about why".

## 1. What this front is (the user, 2026-12-23)

> "I want a new front **verdict** that focuses on verification of an answer, or the reason
> as to why the program cannot produce an answer. … I want it where it is cheap to get it
> and where it is useful. … I want to have the utmost of confidence as to what the program
> answers and I want it to be honest when it can't get an answer."

And, explicitly, what this front is **not**:

> "Formal verification is kind of an endless hole that will limit the scope to an extreme
> degree. … I do not want it to be the heart of the program. … Horse-shoeing formal
> verification into parts of mathcore I feel might help confidence in the answers but it is
> not the end goal."

**Correction to an earlier draft of this file** (which was at `cas/verification.md` and is
deleted): it recorded "formal verification is the heart of this project" as the direction.
That was a misreading and the user has withdrawn the phrasing. Formal verification is a
**technique used where it is cheap**, not the goal; the goal is confidence and honesty.
The scope fence is §6, and it exists because the earlier draft did not have one.

### The three legs

Separating these keeps the front cheap, because they have very different costs:

| Leg | The claim | Cost |
|---|---|---|
| **Soundness** (§3) | every answer shown is right | **cheap** — almost free, and mostly not built |
| **Completeness** (§5) | the answers shown are all of them | moderate — V1 buys it for roots |
| **Honesty** (§4) | every non-answer says truly why | cheap — O9a built the type; coverage is the work |

Soundness is the bulk of the value and nearly all of the bargain. It comes first.

## 2. Why this is cheap: check the answer, not the method

The distinction that keeps this front from becoming the endless hole:

- **A priori** — prove the *method* always correct, or decide a question that is
  undecidable in general. Unbounded effort, and the thing the user is right to refuse.
- **A posteriori** — check *this particular answer* against *this particular input*, with
  code simpler than the code that produced it. Bounded, per-answer, and usually trivial.

Front V is a posteriori. §6 fences off the rest.

**The bargain, in one line: the hardest algorithm in the project has the cheapest check.**
`cas/risch/` is sixteen files implementing a decision procedure; verifying its answer is
`diff` of the result, `simplify`, and compare to the integrand. `cas/calculus.rs` and
`cas/simplify.rs` already exist. That ratio — sixteen files to produce, two calls to
check — is what the whole front trades on, and it recurs almost everywhere.

**The model is already in the repo.** `cas/modular.rs` says it about itself:

> "A rebuilt number is only a candidate. Each caller checks its candidate exactly against
> its input (the gcd divides both, the solution solves the system), so an unlucky prime …
> can make an answer slower or `None`, never wrong."

That is exactly this front, already practised in one place for one reason (unlucky
primes). Front V is that discipline made general and deliberate, and the fact that it was
arrived at independently under pressure is good evidence it is the right shape.

### Two tiers of check, which must not be confused

- **Certifying** — passing proves the answer right. Differentiating an antiderivative,
  multiplying factors back, substituting a root. These may run on every answer and may be
  reported to the user.
- **Refuting** — passing proves nothing; failing proves a bug. Random evaluation at sample
  points, agreement with numeric quadrature, the two derivative paths (D2) agreeing.
  **These belong in the test suite, never in a claim to the user.**

Keeping the tiers apart is itself part of the honesty: a refuting check that is reported as
if it certified would be the project telling its own kind of lie.

## 3. V-check: soundness, by re-checking every answer against its input

The catalogue, ordered by how good the bargain is. "Already" marks what the code does
today, mostly for other reasons.

| Answer | Produced by | Checked by | Cost | Today |
|---|---|---|---|---|
| antiderivative | `cas/risch/` (16 files), `integrate.rs` | `diff`, then `simplify` to 0 | trivial | — |
| factorization | `factor.rs`, `Poly::factor` | multiply the factors, compare | trivial | — |
| partial fractions | `apart.rs` | recombine over one denominator | trivial | — |
| exact roots | `solve.rs`, `isolate.rs`, C4a–C4k | substitute, `Canon` to 0 | trivial | partly |
| linear system solution | `linear.rs`, `fraction_free.rs` | substitute into the equations | trivial | **already** |
| polynomial gcd | `poly.rs` + `modular.rs` | divides both; degree maximal | cheap | **already** |
| multivariate gcd | `mpoly.rs` | divides both | cheap | **already** |
| critical points | `stationary.rs` | substitute into ∇f | trivial | partly |
| eigenvalue / eigenvector | `matrix/`, `eigen.rs` | A·v − λ·v = 0 | trivial | — |
| Lagrange points | `constrained/` | substitute into ∇f = λ∇g, g = c | trivial | — |
| equilibria | `equilibria.rs` | substitute into F | trivial | partly |
| series / Taylor | `derivatives/taylor.rs` | the other derivative path (D2, duals) | cheap, **refuting** | — |
| exact definite integral | C3 | numeric quadrature agrees | cheap, **refuting** | — |
| simplify / an identity | `canon.rs`, `identities.rs` | evaluate both at sample points mod p | cheap, **refuting** | — |
| numeric roots | `numeric/find_roots.rs` | Krawczyk (§5) | moderate | — |

Several observations fall out of writing this down:

- **Most of the column is trivial and absent.** The checks that cost almost nothing are
  mostly not performed, while the one place that does perform them (`modular.rs`) built the
  discipline for an unrelated reason. That gap is the front's opening move.
- **Substitution is the workhorse.** Roots, critical points, Lagrange points, equilibria
  and linear solutions all check by substituting and reducing to 0 — one helper, used six
  times, which is the "one home per helper" rule arriving on schedule.
- **`simplify` is the hard one.** Its answer is an expression claimed *equal* to another,
  and proving two expressions equal is the undecidable case (Richardson). So `simplify`
  gets a refuting check only, forever, and that limit should be written down rather than
  discovered. The guards (`Expr::Guarded`) are what make even the refuting version subtle,
  since the two sides need only agree where both are defined.
- **D2 is a free refuting check and is already built.** Two independent derivative paths
  exist (`derivatives/`, formulas and duals) and the table that picks between them. Having
  them cross-check on every test is nearly free and covers the most-used code in mathcore.

### Where a check runs, and what a failure means

Two decisions, both the user's (§7):

**When.** Either on every answer at runtime (so every answer a user sees was checked — the
trivial checks cost less than typesetting the answer does), or in the test suite only
(zero runtime cost, catches bugs, certifies nothing for the user). Recommendation:
**runtime for the certifying checks, suite-only for the refuting ones.** The cost is real
but small and bounded, and "every answer on screen was checked" is the whole point of the
front.

**On failure.** A certifying check that fails means our code has a bug, and CLAUDE.md's
rule is that our bugs are panics. But panicking mid-session in a workbench is poor
behaviour for something that has a correct alternative available. Recommendation:
**degrade to `CantTell` with "the answer did not check out" as the reason, and fail loudly
in tests.** The user never sees a wrong answer, the session survives, and the bug is
caught by the suite rather than by the user's afternoon. This is the one place where the
front slightly bends an existing rule and it should be an explicit decision.

### What checking does not buy

A check confirms **soundness**, never **completeness**. Substituting a root proves that
root is a root; it says nothing about whether others were missed. `Coverage` is untouched
by §3 and is §5's business. Conflating the two would be the most natural way to make this
front dishonest, so it is stated here.

## 4. V-reason: honesty when there is no answer

O9a built the type and round 23 filled in the reasons; round 25 made a `solve` that can't
tell answer its row with the reason instead of an error. What is left is **coverage and
truthfulness**, which is audit work rather than algorithm work:

- **Every refusal path reaches a reason.** Not an error whose words are recognised later
  (`gave_up` matched on words before O9a); a reason chosen where the refusal happens.
  Todos already lists the known stragglers: numeric `solve`'s and numeric critical points'
  wording, `solve`'s remaining errors ("numbers too big", parameter refusals, "too many
  special cases"), and `equilibria`'s `LinearCenter`/`Degenerate`.
- **The reason is the true one.** The failure mode to hunt is a refusal that says
  "outside the scope" when the real cause was a work limit, or vice versa — a plausible
  reason that misdescribes what happened is worse than no reason, because it is believed.
  This wants a test per refusal path, which is the kind of thing mutation testing is
  actually good at finding (O8j).
- **`Reason::Undecidable` has no inhabitant today** (`verdict.md` notes this). Either
  something genuinely undecidable gets reported as such, or the variant is honest only in
  being unused. Richardson's theorem on `simplify` (§3) is the natural first inhabitant,
  and it needs no new machinery — only the admission, where two expressions cannot be
  compared, that the general problem is undecidable rather than merely unimplemented.
- **O9b's completeness report becomes the front's metric.** "What fraction of answers are
  `CantTell`, under which reason" is the number that should fall, and unlike a feature
  checklist it cannot be gamed by adding features that do not work.

This leg is cheap, is more than half built, and is the part that most directly delivers
what the user asked for. It should probably run *before* V1.

## 5. V1: interval Newton / Krawczyk — completeness for roots

The one formal method that is cheap here, because most of it is already written for other
reasons. Accepted in principle 2026-12-23.

### What it proves

For a box X and continuously differentiable f, with x̂ the midpoint of X and c an
approximation to f′(x̂):

```text
K(X) = x̂ − f(x̂)/c + (1 − f′(X)/c)·(X − x̂)
```

- **K(X) ⊆ int(X)** ⟹ f has **exactly one** zero in X, and it is in K(X).
- **K(X) ∩ X = ∅** ⟹ f has **no** zero in X.
- otherwise: undecided at this box and precision — split, refine, or stop.

**Krawczyk rather than plain interval Newton**, which is `N(X) = x̂ − f(x̂)/f′(X)`: that
needs `0 ∉ f′(X)` and otherwise wants extended interval division. Krawczyk divides only by
the *point* c, so a derivative straddling zero gives a weaker enclosure instead of a
failure. `Interval` has no division-by-zero story and correctly never will.

### What is already built

- **f′ symbolically** — `cas/calculus.rs`'s `derivative_of`.
- **Interval evaluation of an expression, with a variable standing for an interval** —
  `cas/enclose.rs` already does this for `holds_between` (C3, decision 5). This is the
  interval extension f(X) that Krawczyk needs, and it is the part that is usually the
  whole project.
- **`exact/interval.rs`** — rational endpoints at arbitrary bit `Precision`, with `pi`,
  `exp`, `ln`, `atan`, `sin`, `cos`, `sqrt`, `pow`, `sign`, `hull`.
- **Sturm** (`cas/real_roots.rs`) — an independent root count to check against.
- **`Poly::square_free`** — what makes the polynomial case total; see below.

New is one file: the operator, the bisection loop, and the bookkeeping that turns certified
boxes into a `Verdict`.

### What it changes

`numeric/find_roots.rs` says in its own header that it is "approximate by nature", and
numeric `solve` returns `Found { Approximate, Coverage::Some(…) }`. After V1, a search of
[a, b] can return `Coverage::All`:

> Bisect [a, b]. Every discarded box was discarded because Krawczyk **proved** no root
> is in it. Every kept box was kept because it **proved** exactly one is. When no
> undecided box remains, the roots found are all the roots in [a, b] — a theorem.

`Exactness` stays `Approximate` (enclosures, not closed forms) while `Coverage` becomes
`All`. That `Verdict` already separates those two axes, so the upgrade needs no new
variant, is a good sign about O9a's design.

The same operator does the same for `find_critical.rs`, `find_constrained.rs` and
`equilibria.rs` once the n-dimensional form (with the Jacobian, which D2 computes) exists.

### Where it lives

`cas/certify.rs`. It uses `exact/interval.rs`, `cas/calculus.rs` and `cas/enclose.rs`, all
at or below its level, so `tests/layers.rs` stays satisfied and "the CAS never uses
`numeric/`" holds. `numeric/find_roots.rs` then calls *down* into it, since `numeric/` sits
above `cas/` in the tower.

### What it cannot do

- **A multiple root cannot be certified.** f′ vanishes there, so no box satisfies
  K(X) ⊆ int(X); the method is uniqueness-or-nothing. For polynomials this is already
  solved — take `Poly::square_free` first and the roots are simple, so **the polynomial
  case is total**. For a transcendental f with a tangential root there is no such trick:
  `CantTell`, reason "a root of even order can't be separated".
- **It never proves a value is zero.** `enclose.rs` says the same of itself.
- **`Coverage::All` is always relative to the searched region** — "all the roots in
  a ≤ x ≤ b", never "all the roots". The display column already words searches this way.

### Bounds and tests

Bounded like every loop over user input: a cap on bisections, on boxes, and a precision
ladder (the 64/128/256 bits `enclose.rs` already uses), with `Poly::work`-style accounting
so a hostile input becomes `CantTell(TooCostly)` after a bounded amount of work.

Tests first, as for all math. **Properties:** a certified box contains a sign change;
certified boxes are disjoint; the certified count equals Sturm's for squarefree
polynomials (two independent methods agreeing is the real check); more precision never
changes a decided verdict, only an undecided one. **Regression:** the existing numeric-root
cases, with coverage now `All` — changed on purpose, with the commit saying why.
**Stress:** a root on a box boundary, a double root, two roots 2⁻⁸⁰ apart, a function whose
interval extension is hopelessly wide (overestimation defeating the method), and the
precision ladder hitting its cap.

### Sketch

```rust
/// What a box was proved to hold.
pub enum Certified {
    /// Exactly one zero, enclosed here (K(X) ⊆ int(X)).
    OneRoot(Interval),
    /// No zero in the box (K(X) ∩ X = ∅).
    NoRoot,
    /// Undecided at this precision and width.
    Unknown,
}
```

with `certify(f: &Expr, var: Var, x: &Interval, p: Precision) -> Result<Certified>` as the
one-variable entry and `roots_in(f, var, a, b, limits) -> Verdict<Vec<Interval>>` as the
loop that makes an answer of it.

## 6. Not in this front, and why

The fence. Each of these was considered and is out of scope; recorded so the question does
not have to be reopened, and so the front cannot drift into them.

- **CAD / real quantifier elimination beyond two variables.** Doubly exponential, and
  implementations die on delineability, curtains and well-orientedness. The one- and
  two-variable case may be worth a measured spike later because it would decide polynomial
  guards, but it is not part of V and is not a commitment.
- **Zero testing conditional on Schanuel's conjecture.** Deep logic, and the payoff is a
  handful of constants. The honest `Reason::Undecidable` of §4 gets the same benefit for
  none of the cost.
- **A proof kernel / the de Bruijn criterion.** A small trusted verifier re-checking
  witnesses from an untrusted engine is how proof assistants earn trust, and it is the
  endless hole the user named. §3's per-answer checks already give most of the confidence
  for a fraction of the effort. **Do not build a kernel.**
- **Proving mathcore itself correct** (Rust verification tooling, Kani, Creusot, refinement
  types). A priori verification of the method, which is the thing this front is defined
  against.
- **Machine-checked theorems about arbitrary propositions.** A different project, and one
  that would eat this one.
- **Galois groups, Kovacic, WZ certificates, validated ODE integration.** All genuinely
  attractive and all *produce* answers rather than check them — so they belong to fronts C,
  I and S on their own merits, not to V. They were listed in the deleted draft as
  verification work; that was a category error. If they arrive, V checks their answers like
  anything else.

## 7. Open questions for the user

1. **Runtime or suite-only** for the certifying checks (§3)? Leaning runtime for the
   trivial ones — "every answer on screen was checked" is the front's point, and the cost
   is below typesetting.
2. **A failed certifying check: panic (CLAUDE.md's rule for our own bugs) or degrade to
   `CantTell` and fail loudly in tests?** Leaning degrade. This bends an existing rule and
   so wants an explicit call.
3. **Order:** V-reason's audit (§4, cheap, half built, most directly what was asked) before
   V1 (§5, more interesting)? Leaning §4 first, then the §3 substitution helper, then V1.
4. **Is `simplify`'s refuting-only check acceptable forever** (§3), with Richardson's
   theorem recorded as the reason? It is the one answer in the project that cannot be
   certified, and saying so plainly is itself a V-reason result.
5. **Does V own `exact/interval.rs`** going forward, or does it stay with C where it was
   built for guards?

## V1 as built (2026-12-25), one variable

`cas/certify.rs`: `roots_in(f, var, inner, outer)` gives one box per root, all of them, or
a `CantTell`; `narrowed` halves a box for a root the float search missed. `solve_call.rs`
runs it after the scan, unless the scan was truncated or saw an interval of roots. A range
decided everywhere is `Approximate(Enclosed)`, `Coverage::All`, "all the roots in …"; an
empty one is `Verdict::None(Proof::NoneInRange)`, "no roots in …" (`Proof` is no longer
`Copy`; `document/src/window.rs` lets such a row follow the view). Otherwise the answer is
the scan's, `Estimated`, "not proven to be all the roots: …" with why: the function is flat
there, it may have no value there, a zero of the denominator, no interval rule, too costly.

**What differs from §5.**

- **The operator.** In one variable Krawczyk's two conclusions are implied by two cheaper
  tests that decide larger boxes: f′(X) excludes 0 and the signs at the ends (one root or
  none), and the mean value form f(x̂) + f′(X)·(X − x̂) excludes 0 (none). K(X) ⊆ int X
  needs the first; K(X) ∩ X = ∅ needs the second to exclude 0. So there is no K(X) in the
  code. The n-dimensional form (critical points, equilibria) will need the operator itself.
- **Cuts** are at 63/128 (else 65, 48, 80, 71), where f's sign is known, so no root is on
  one and no root is counted twice.
- **f is read as a quotient** (tan is sin/cos): roots are the numerator's where the
  denominator isn't 0, so a pole is no longer a box that can't be decided. A polynomial as
  written is replaced by its square-free part.
- **Smoothness is checked on f**, not read off f′: every |u| and √u needs u ≠ 0 on the box.
- **The range's ends.** The search starts 2^-40 past them, so a root at an end is inside a
  box, and each boxed root is then placed inside or outside by f's sign at the end. A root
  outside but within that sliver, or inside the range as shown (six digits), is "can't
  tell": `solve(…, x, 0, pi)` with a root at π isn't claimed complete.
- `cas/enclose.rs` got `Fail::Undefined` (proven to have no value), apart from `Never`
  (no rule). `Never` had also covered asin at ±1 and 0^(1/2), where there is a value.

**Found.**

- Not decided, though the roots are simple: a domain's edge inside the range
  (`ln(x) = cos(x)` over −10..10, `sqrt(x) = cos(x)` over −10..10), or a root exactly on an
  edge (`sqrt(x) = x`). Deciding these needs intervals that enclose over the part of a box
  inside the domain, with infinite ends for ln. A default view straddles 0, so this is the
  next thing worth building.
- Not enclosed at all: cbrt, floor, ceil, sign, gamma, erf and the inverse functions
  besides asin, acos, atan.
- Timings (release): ordinary equations 1–15 ms with the exact attempt and the scan; the
  work limit (`MAX_WORK`) stops hostile ones by about 150 ms. Debug is 5–8 times that.
- A quotient writes parts twice, so nested sums of quotients doubled at every level (the
  stress test ran out of memory before `fraction` was bounded).

## V1 at a domain's edge, as built (2026-12-25)

A function whose domain ends inside the range is now proven where it can be:
`solve(ln(x) = cos(x), x, -10, 10)`, `sqrt(x) = cos(x)`, `ln(x) = x - 2`, `x^x = 2`,
`sqrt(4 - x^2) = e^x/2`, `x*ln(x) = 1` and `acos(x) = x` all say "all the roots in …".

**What it does.** A box over the edge has no interval (`Fail::Maybe`), and halving never
ended. `certify` now also asks `enclose::zeros_inside` (`cas/enclose/inside.rs`), which
reads f on the part of the box inside the domain. Its three answers are: f has no value
there, f isn't 0 where it has one, or it may be. The first two discard the box. It never
says f is defined, so `over`, `holds_between`, `sign` and `is_defined` mean what they did.
A root is still only proven in a box where f has a value and a derivative all over.

**Its own bounds type.** ln near 0 has an infinite end. `Interval` stays finite, since its
rounding and arithmetic (and `decimals.rs`, the guards) assume it; the bounds that may be
infinite are private to `inside.rs`.

**What it reads.**

- A logarithm, square root, asin or acos is taken of the part of its argument inside its
  domain. 1/a is taken of the part of a that isn't 0.
- Where `ln x` or `√x` (of the variable itself) is anywhere in f, the box is first cut to
  x ≥ 0: x·ln x over [−a, b] is then bounded above.
- aᵇ is e^(b·ln a) for a > 0, then 0 or 1 at a = 0, then the whole powers for a < 0
  (x^x has values at −1, −2, …). When a is the variable, b is read only where a has that
  sign, so x^x stays bounded near 0.

**Also enclosed now:** cbrt, floor, ceil and sign (`enclose::call`). A box holding a jump
of floor, ceil or sign, or a zero of cbrt's argument, is never taken to hold a proven root.

**What it leaves** (all "can't tell", "roots found in …"):

- A root on the edge (`sqrt(x) = x*cos(x)` at 0, `asin(x) = pi/2`), or at a point where
  only isolated values exist (`x^x = 1/4` at −2).
- −∞ + ∞ beside an edge (`ln(x) + 1/x = 3`; decided since round 34, below), and 0·∞ where the other side reaches 0
  (`x*ln(x) = -1/5`: x·ln x has no lower bound to intervals beside 0). A bound that knows
  x·ln x → 0, or the mean value form on one-sided boxes, would be needed.
- A jump from one side of 0 to the other (`floor(x) = x - 1/2`): no root there, but the
  bounds hold 0 at every width.
- An edge of `ln(x - c)` or `√(x − c)` is read on the part inside, but the box itself is
  only cut to the domain for the bare variable.
- gamma, erf and the inverse functions besides asin, acos, atan.

**Found.** The examples take 2–15 ms each (release, exact attempt and scan included).
Intervals are only as good as their soundness, which `inside.rs`'s test checks function by
function against `f64` at points by each edge.

## A root on the edge, as built (2026-12-27)

`sqrt(x) = x*cos(x)`, `asin(x) = pi*x/2`, `x*ln(x) = -1/5` and `x^2*ln(x) = -1/10` now say
"all the roots". `cas/certify/edge.rs`, asked only where the search would give up (a box with an edge in it
that can't be decided or cut), so every range decided before is decided the same way. The
neighbourhood it decides is skipped from then on, and the search then has 8000 more work.

**An edge** x₀ is a rational root of a polynomial that must not be negative: u under √u,
ln u or u^q, 1 ∓ u under asin and acos. f must have a value on one side only (its g falls
below 0 on the other, so there is no root there). On the side with values, (x₀, x₀ + δ] is
decided by one of two things, for δ = 2^-1 down to 2^-20:

- **f(x₀) = 0 exactly**, f continuous on [x₀, x₀ + δ] and differentiable inside (checked
  part by part), f′ never 0 there (`zeros_inside`): by Rolle x₀ is the only root. asin and
  acos at ±1 are written out for this, Canon keeping them as calls.
- **x₀ = 0 with ln x**: a term x^a·ln^m x with a > 0 keeps between 0 and its value at δ
  (δ below e^(−m/a)), so bounds on each term can keep f off 0. No limit is taken.

The rest of the box, outside the neighbourhood, goes back to the search.

**Round 34: not fifty cuts first.** Halving a box over such an edge went on until it was too
narrow (47 cuts, each dearer than the last: `asin(x) = pi*x/2` took 160 ms, now 18). Once a
box holding an edge is stuck and no wider than 1/16, `certify` decides a box 2^-56 beside
the edge. Every box the halving could reach holds it, so when it can't be decided neither
can they, and the neighbourhood is carved at once. The question isn't charged, and the work
allowed afterwards includes what the cuts would have cost, so what was proven before still
is. A range that halving does decide goes as it did.

The same is asked at a whole number q where f is exactly 0 and a narrow box is still stuck:
when the box 2^-56 about q can't be decided (a flat root, `ln x + 1/x = 1` at 1; a |u| corner
with slopes of two signs) no box holding q can, and the search ends there.

**Round 34: a denominator that is 0 at the edge only** (the x under `ln(x) + 1/x`, which the
quotient puts there) no longer stops the bounds: f has no value at x₀ then, and num = x·ln x +
1 − 3x is bounded term by term. `ln(x) + 1/x = 3` is "all".

**Round 34: corners** (`cas/certify/corner.rs`). |u| and ∛u have no derivative where u = 0,
so a root there was never proven (`x*ln(x) = cbrt(2x - 2)` at 1: 450 ms, "found"; now 47 ms,
"all"). A function continuous on a box whose derivative has one sign wherever it has a value,
and has one at all but finitely many points, goes one way: the signs at the ends decide. u
must be a polynomial, everything else smooth on the box. The sign is read by the intervals as
max(f′, 0) or min(f′, 0) never being 0; the slope of |u| is read as sign u, not u/|u|.

**Left** (all "can't tell"):

- Flat at the edge (`x^(3/2) = x*sin(x)`: f′ → 0 at 0). f = x·(√x − sin x), whose second
  factor is 0 there too, so proving it positive needs sin x ≤ x, a bound on a function's
  leading term (Taylor with remainder) that the intervals don't have.
- An edge that isn't rational (`sqrt(x^2 - 2)`), a limit at a point other than 0, isolated
  values, a jump that changes the sign, a root at the corner of a |u| whose slopes have two
  signs.

## V2 as built (2026-12-25), two equations in two unknowns

The numeric searches for critical points of a surface and for equilibria in the plane now
prove what they list. `cas/certify/plane.rs`: `zeros_in(f, names, domain, inner, outer,
seeds)` gives one box per zero, all of them, or a `CantTell`. `critical/proven.rs` holds a
search's points against it. Exact answers are unchanged; three dimensions aren't proven.

**What is said.** "all the critical points in R, approximate:" and "no critical points in
R", the same for equilibria. Otherwise today's words with the reason: a last line "not
proven to be all the critical points: …", or after an equilibria header "(not proven to be
all: …)". The plot rows' notes say "no critical points in R" or "no equilibria in R" when
proven.

**The operator** is Krawczyk's, as §5 has it, with the mean value form of f and of g as a
cheaper exclusion. A box that holds one zero is cut out of every later box, so no zero is
counted twice. A zero on a cut or on a box's side is caught by a wider region laid around
it. The search's points are tried first, each with the widest region around it that holds
one zero, which leaves little to cut.

**What differs from the plan.**

- **The intervals** are not `Interval`'s. A sine took 57 µs on fractions, so a proof of a
  search's points would have taken seconds at each pan. `exact/dyadic.rs` has short ones
  (a 48-bit mantissa, rounded outward, whole-number work only; still no floats), some
  hundreds of times cheaper. Its test compares each function with `Interval` at 128 bits.
  `enclose/tape.rs` runs f, g and J over them, each shared part once.
- **A shared exponential factor is divided out** (x·e^(−x² − y²)'s partials): it is never
  0, and over a box far from 0 its range hid the sign of the rest. The function as written
  still has to have a value where a zero is claimed.
- **Where the search saw a curve** and every zero is proven, there was none: e^(−x² − y²)
  is flat to rounding far out. The proof's points are listed.
- **A zero the search missed** is added, its box's middle, and the answer is still "all".
  A point the search lists that isn't a proven zero is "can't tell"
  (`UnprovenPointListed`). Seen: x·y·e^(−x² − y²) over ±10, where the search lists 1 of 5
  (the app answers that one exactly).
- **A zero on the view's edge** is never claimed, though an exact one could be: only
  strictly inside.
- A point where the surface has no finite value is dropped from the search's list (ln x's
  partial 1/x has values where ln x doesn't).

**Cost** (release; debug is about 6 times that). The search alone, then with the proof:
sin x·cos y + x/3 (84 points) 0.8 ms → 7 ms; e^x·sin y + x² + y² 0.8 → 3 ms;
x³ − 3xy + y³ 0.6 → 0.8 ms; a pendulum 0.2 → 0.3 ms. A surface it can't finish
(sin(xy) + x/5) 1.6 → 23 ms. The cap is 300,000 operations and 5,000 boxes.

**What it leaves** (all "can't tell").

- Degenerate zeros and curves of them; a zero on the view's edge.
- A domain's edge where f and g both may be 0 to the bounds: ln(x² + y²) − x (the origin),
  and ln x − x²/2 + y², whose partial 1/x is read on both sides of 0. Cutting a box to the
  domain, as `inside.rs` does in one variable, would decide the second.
- Many zeros with strong oscillation: cos(xy/4) + x²/30 + y²/40 (25 points) is past the
  cap; about twice the work proves it, with 4 points the search missed.
- Corners and jumps at a zero (|x| in a rate), and the functions with no range here
  (gamma, erf, the inverse functions besides asin, acos, atan).

## Known signs clip, as built (round 35)

The critical points of ln x − x²/2 + y² are now "all": one saddle at (1, 0). Its partial 1/x
was read on both sides of 0; the domain says x > 0.

**The rule.** Each u > 0 or u ≥ 0 among the domain's conditions (`simplify::domain`, either
way round) says u is never below 0 where the function has a value. An operation in the tape
whose canonical form is u's or −u's has its range over a box cut to that side, closed at 0.
A range cut to nothing means the box has no point of the domain.

**Only to exclude.** A box is read as before, uncut. Where that doesn't settle it, and some
range reaches past its side, f and g are run again cut (`Tape::clip`, `enclose/tape/signs.rs`),
into a list of their own that is only asked whether there is no zero. The values a zero is
claimed from, the flags `whole` and `smooth`, the operator and the mean value forms never see
a cut range. The second run counts in the work; the caps are unchanged.

**Checked** (release, a scratch test, not kept): 2100 random surfaces with ln, √ and
fractional powers, shifted and mirrored, 400 of them restricted by `{u > 0}` and the like,
about 1380 of them "all", each held against Newton from 62,000 starts crowded onto the edges:
no zero outside a proven box, no proven box without one. On 600 of the surfaces "all" went
from 252 to 399, and none that was "all" before changed. Without a domain the searches take
what they took (within 3%, timing noise). With one, setting up costs up to about 0.03 ms
more, and a surface that stopped at its first edge may now be searched further: at worst from
0.3 ms to 31 ms, ending at the cap.

**What it leaves** (all "can't tell").

- A partial that writes the edge another way: ln(2x − 4), ln(x/2) and ln(x − 1/3) say
  u > 0 for a u that their partials, read as 1/(x − 2) and so on, don't contain; ln(x²)
  gives x² > 0 and the partial 2/x.
- A sign of a product says nothing of its factors: ln(x·y) − x − y (ln x + ln y − x − y is
  "all").
- Conditions with no 0 on a side ({x > 1}, −1 ≤ x ≤ 1), and `≠`.
- An edge where f and g both may be 0 however it is cut: ln(x² + y²) − x at the origin,
  √x·y − x along x = 0, and a zero on the domain's own edge (x² + y² {x ≥ 0}).
- Equilibria give the proof no domain, so no signs are known there.
