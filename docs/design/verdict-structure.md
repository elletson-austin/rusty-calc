# The structure of an answer: what `Verdict` must carry

Status: assessed 2026-12-23; §4.4 and §7 built 2026-12-23, §4.1 built 2026-12-24, §4.2
built 2026-12-25, the rest not decided · Front: V (restructures what O9a built in [verdict.md](verdict.md), front O) ·
Touches: mathcore (`lang/verdict.rs` and every module that answers), document (the rows
that show answers and reasons)
Dates: assessed 2026-12-23, §4.2 built 2026-12-25
Checked by: §4.4 by `mathcore/tests/verdict.rs` (the five zero-test reason tests). §7's
net is `mathcore/tests/refusals.rs` (42 cases, "7 as built"; one line's wording sharpened in
"4.1 as built" — `no_common_root` in `cas/stationary.rs`, §7's own flagged finding). §4.1 by
two tests in `tests/verdict.rs`. §4.2 by `lang/cause/tests.rs` and `tests/refusals.rs`. §1's measurements are greps and the commands are given, so
they can be re-run against any later state of the tree.

[verdict.md](verdict.md) (O9a) built the answer type and asked every feature to use it.
This file asks the next question: **is the type carrying enough to make the claim true?**
The answer is mostly yes and in four specific places no — and separately, reasons are being
lost on the way out of the CAS, in a way that is structural rather than careless, and that
every other CAS shares.

Companion files: [confidence.md](confidence.md) is front V (checking answers, auditing
reasons); [cas/what-great-needs.md](cas/what-great-needs.md) is what the CAS can't yet
solve. This one is about the shape of the answer, not about producing more of them.

## 1. Three measurements

Taken 2026-12-23 against `crates/mathcore`, before §4.4 was built and before round 26
landed. Re-runnable, and **re-taken below** — two of the three have already moved, which is
§7's argument arriving early: a number nobody re-checks is a number that quietly goes wrong.

```bash
# Zero tests that reach a reason rather than guessing one (§4.4)
grep -rn "cannot_decide_zero" src/ | grep -v "lang/verdict.rs:" | wc -l

# Refusals carrying free text
grep -rno "outside_scope(\|too_costly(\|CantTell {" src/ | wc -l

# Answer paths that can only say "no", not "no, because"
grep -rn "fn .*-> Option<Expr>\|fn .*-> Option<Poly" src/cas/*.rs | wc -l
```

| | At the assessment | After §4.4 and round 26 | What it means |
|---|---|---|---|
| `Undecidable` / `Unknown` reachable | **no** (0 constructors anywhere in `src/`) | **yes**, from 3 sites | §4.4 — *built*; see "4.4 as built" |
| `CantTell` sites carrying `detail: String` | **79** | **82** | §4.2 — the part that actually tells the user is untyped, and growing |
| `Option`-returning answer paths in `cas/` | **41** (candidates) | **44** | §5.1 — each one a place a reason can die |

Round 26 added three of each while this file was being written. Neither number is a defect
on its own — the work that added them was right to — but both grow with every round, which
is the case for §4.2 and §5.1 being done sooner rather than later.

On the first row: `Theorem::Richardson`, `Theorem::Matiyasevich` and
`OpenProblem::Schanuel` were defined in `lang/verdict.rs`, cited to their original papers,
and matched in `tests/completeness.rs` to label the report's columns, while nothing in
`src/` ever built one. `CantTell::cannot_decide_zero` now does, from three sites in
`cas/stationary.rs`. Note the first grep excludes `lang/verdict.rs` because the one
constructor lives there: counting constructions *including* that file would always have
read as non-zero and hidden the original defect.

## 2. The position (the user, 2026-12-23)

> "The main strength of this project does not come from its breadth but that it will never
> lie about what it does not know. Improvements will enhance what problems it can solve or
> will give better reasons as to why there isn't an answer. I want it damn near bulletproof
> when it answers with certainty and to give me a clear reason when it doesn't. That
> distinction is what allows for progress."

Two consequences this file takes seriously:

1. **A reason that misdescribes what happened is worse than no reason**, because it is
   believed. §4.4 is a live instance.
2. **"Improvements are either more solved or better reasons" is a testable claim** — but
   only if refusals are written down somewhere a diff can be read. §7.

## 3. What other CAS are not doing, structurally

Not algorithms (that is `what-great-needs.md`) — shape.

### 3.1 Dispatch by try/catch is *why* reasons are lost everywhere

Every CAS runs "try method A; on failure try method B". When B answers, A's reason is
discarded. When all decline, the user gets the last one's message or a generic shrug. The
information is destroyed by the control flow, not by carelessness — which is why no system
can say "these four methods were tried, and here is what each one said".

This project has the same shape, and the confirmed instance is `cas/integrate.rs:160`:

```rust
let found = match work.integrate_or_risch(&integrand.expr, x) {
    Some(found) => found,
    None => match decide(&integrand.expr, x) { … }
};
```

`integrate_or_risch` returns `Option<Expr>`. Whatever the table path knew about why it
declined is gone before Risch is consulted, so an integral that no method handles reports
only Risch's view of it.

### 3.2 The cost budget is never part of the answer

Every system either hangs or silently truncates a search. None reports its own effort.
`CantTell(TooCostly)` already beats a hang, but it is still a dead end rather than an
actionable answer: the user cannot tell whether the limit was missed by a hair or by three
orders of magnitude. §6.

### 3.3 Refusals are never specified as test data

Every CAS test suite is input → expected answer. Refusals are *observed*, never specified.
So reasons drift silently, and an improvement to a method can turn a true reason into a
false one with nothing to catch it. §7.

### 3.4 Two that this project already got right

Worth naming, because they are the same kind of structural choice and they are already
made here:

- **Assumptions attached to the value, not ambient.** `Expr::Guarded` (`cas/domain.md`)
  against Mathematica's `$Assumptions` and Maple's `assume`, which are global mutable
  state that answers do not carry with them.
- **Soundness and completeness separated in the type.** `Exactness` and `Coverage` are
  independent axes. Nobody else can express "approximate, but provably all of them", which
  is exactly what V1 will produce.

## 4. Four defects in the answer type

### 4.1 `Approximate` says nothing about how approximate

```rust
pub enum Exactness { Exact, Approximate }
```

A unit variant: an admission with no content. Meanwhile `exact/interval.rs` provides
rigorous enclosures at arbitrary precision, and V1 (`confidence.md` §5) will produce them
for roots.

The distinction worth making visible is not the width — that belongs with the value, since
a list of roots needs one enclosure each — but **whether the approximation is rigorous at
all**:

```rust
pub enum Exactness {
    Exact,
    Approximate(Rigour),
}

/// Whether an approximate answer is backed by an enclosure or is only an estimate.
pub enum Rigour {
    /// The value encloses the true answer (V1's certified boxes, interval evaluation).
    Enclosed,
    /// A float estimate from sampling or iteration: no bound is claimed.
    Estimated,
}
```

`Rigour` is `Copy`, so `Exactness` stays `Copy` and `Exactness::and` still works (the less
rigorous of two, as it already takes the less exact). The enclosures themselves live in
`T` — V1 changes `find_roots` to hand back `Interval`s rather than floats, and that is
where the width belongs.

Today every approximate answer in the program is `Estimated` and nothing says so. That is
the gap between "approximate" and "bulletproof when it answers with certainty": an
enclosed answer *is* certain, about an interval. An estimated one is not, and the user
cannot currently tell them apart.

### 4.1 as built (2026-12-24, round 28, step 3)

Built as designed: `Exactness::Approximate` now carries a `Rigour` (`lang/verdict.rs`);
`Exactness::and` takes the less exact of two, then (new) the less rigorous where both are
approximate, via `Rigour::and` of its own (estimated if either is); both stay `Copy`.
`Rigour` is exported from the crate root alongside `Exactness` (nothing outside mathcore
mentions either, so this stays a one-crate change, as the design expected).

The eight sites §4.1 named were the exhaustive set: `solve_call.rs`'s numeric root scan,
`exact_points.rs`'s floating-point `sign_how` (the CAS's exact-sign path stays `Exact` and
is untouched), `critical/space.rs`'s floating-point Hessian test, `lang/verdict.rs`'s own
`and` and `Verdict::approximate`, and the two test files. Every one is `Rigour::Estimated`,
truthfully — none of them touches `exact/interval.rs`, so `Enclosed` is written but
unreachable, exactly as §10 question 6 expects until V1 exists to produce one. Checked:
`exactness_and_takes_the_less_exact_then_the_less_rigorous` in `tests/verdict.rs` is
exhaustive over `Rigour`'s two variants (not sampled — the whole truth table fits in nine
cases), and `every_approximate_answer_today_is_estimated_not_enclosed` pins
`Verdict::approximate`'s choice, since it is the shared constructor every other crate's
numeric/sampling code calls into (`constrained/`, `critical/numeric.rs`,
`critical/hessdet.rs`): none of those call sites needed to change, because they never
construct or match on `Exactness` directly, only pass a value through typed as `Exactness`
(`.and()`, `found_as`) — the eight literal-construction sites really were the whole
surface.

What was found: no fourth decision needed, because the fence already drew the only line
that matters — "is this estimate backed by a proven bound" — and every current producer
answers no. `Rigour::Enclosed` staying unreachable until V1 is not a gap in this step; it
is the honest state of the program today, same as `Undecidable`/`Unknown` before "4.4 as
built" made them reachable.

Alongside: §7's flagged finding — `cas/stationary.rs`'s `no_common_root` conflating "a
proven shared root" with "a zero test nothing can settle" under one `OutsideScope` message
— is fixed, the same way "4.4 as built" fixed its sibling `holds_at`: `Some(true)` (proven)
stays `OutsideScope`, "a root of both: a curve of solutions"; `None` (undecided) now goes
through `CantTell::cannot_decide_zero`. `x' = sin(x), y' = sin(x) - sin(1)` now answers
`Undecidable(Richardson)` instead of the old blended wording; `refusals/expected.txt`'s
line for it was updated, and the commit says why (the ratchet moving is the progress §7
measures). The proven branch (`Some(true)`) isn't separately exercised by a new case:
every rational shared root tried in this round was caught earlier by `solve_pairs`'s "same
factor" shortcut (`g == h`) before `no_common_root` runs at all, so a case that reaches
`Some(true)` needs a shared root the factorer doesn't surface as a literal common factor —
not found this round; noted in `refusals/cases.txt`'s comment for whoever looks next.

### 4.2 `detail: String`, 79 times

```rust
pub struct CantTell {
    pub reason: Reason,
    /// What stopped it, as the user reads it: "roots aren't decided".
    pub detail: String,
}
```

`reason` is typed and has four well-chosen variants. The field that actually tells the
user what happened is free text. A string cannot be matched on, cannot be audited for
truthfulness, cannot be refactored safely, and drifts — and the honesty claim rests
entirely on it.

The fix is the project's own rule ("make bad states unrepresentable", "match exhaustively
on our own enums"): a `Cause` enum whose variants carry their specifics, with `Display`
generating the words.

```rust
pub struct CantTell { pub reason: Reason, pub cause: Cause }

pub enum Cause {
    NoRuleFor(Func),
    RootsNotDecided,
    LimitReached { what: Limit, cap: u32 },
    GuardUndecided(…),
    SymbolicCoefficient(Var),
    …
}
```

Three things fall out beyond type safety: the wording stops drifting (one `Display`, not
79 string literals); `document`'s rows get consistent phrasing for free; and a refusal can
be *tested by identity* rather than by string comparison, which §7 needs.

The 79 sites are mechanical to convert and the conversion is where the real audit happens
— writing the variant forces the question "is this reason actually true here?", which is
§4.4's bug found 79 times over rather than once.

### 4.2 as built (2026-12-25, round 30)

`CantTell { cause: Cause }`. `Cause` is in `lang/cause.rs`, grouped by area (§10, question
1: one enum), 77 variants; its words are in `lang/cause/words.rs`, the only place a refusal
is written, and the Risch algorithm's own list, `Undecided`, moved beside it
(`cause/undecided.rs`). About 110 sites make one.

- **The reason follows from the cause.** `CantTell` has no `reason` field: `reason()` asks
  `Cause::reason()`, an exhaustive `match`, so no site can pair the two wrongly. Every
  variant has one reason. Those that vary carry what decides it (`ZeroTest`, `Undecided`),
  and composed ones (`NoAntiderivative`, `NotAllProven`, `NothingProven`, `CantTellThat`)
  take the reason of what stopped them. The constructors `outside_scope` and `too_costly`
  are gone: a `Cause` converts into a `CantTell` or a `Stop`.
- **Words are read** with `Display`; identity with `matches!` on `why.cause`.
- **No free text.** Variants hold `Expr`s, `Var`s, `Func`s and numbers. Two exceptions:
  `Error` keeps a `MathError` (definite integrals, the stationary solvers, a plot's exact
  answer), and `EigenLettersTooLarge` keeps the matrix as the user typed it.
- **`solve`'s "can't tell:" prefix** was a test on the words (`contains("can't")`); it is
  `Cause::says_cant`, which the variant test holds to the words.
- **Size:** a `Cause` is at most 32 bytes (a test), what the string and reason were.
- **Listed:** `lang/cause/tests.rs` numbers every variant by an exhaustive `match` and has
  an example of each, so a new one can't be forgotten.
- `Stop` is exported from the crate root, so a test can match `solve_stationary3`'s.

What the audit found and changed (the other words are byte for byte as they were):

| Input | Was | Now |
|---|---|---|
| `x' = x^2+y^2+z^2, y' = x^2+y^2+z^2, z' = z` (one equilibrium) | fewer equations than unknowns: a curve of solutions | fewer equations than unknowns, which isn't solved here |
| `x' = x^2+y^2, y' = (x^2+y^2)*(x+2)` (one equilibrium) | the resultant is 0: a curve of solutions | the resultant is 0: the equations have a factor in common |
| `integrate(e^(x^2)/0)` | TooCostly: … past the Risch algorithm's bounds | OutsideScope: … it divides by zero |

Left, and not certain or not this step's:

- "a factor of both equations: a curve of solutions" and "an equation that holds
  everywhere: a curve of solutions" claim more than is proven (x² + y² is one point;
  `x' = 0*x, y' = 1` has none). Both lines are in `refusals/expected.txt` for inputs where
  they are true.
- "solve needs exact numbers (numeric roots are for later)": a range written in the call is
  searched numerically now.
- A `MathError` turned into a can't-tell is filed `OutsideScope`, though some are limits
  ("the numbers got too big", from `cas/solve.rs`).
- The Risch algorithm's `TooBig` also covers an integrand that reads as a rational function
  after logs cancel (`1/(x^5 - x - 1 + ln(x^2) - 2*ln(x))`), where no bound was reached.
- "two points that may be one" and "can't tell whether a point is where the function is
  defined" may rest on a zero test nothing can settle (§4.4).
- Not this type's: `integrate(x/0)` is found, `0.5*x^2/0`.

### 4.3 `Found` cannot say it was checked

```rust
pub struct Found<T> { pub value: T, pub exactness: Exactness, pub coverage: Coverage }
```

Front V's entire output — "this answer was re-checked against its input and passed"
(`confidence.md` §3) — has nowhere to live. This is the one place front V touches the
answer type, and it is missing. A third axis beside exactness and coverage:

```rust
/// Whether the answer was verified against the input it came from (confidence.md §3).
pub enum Checked {
    /// Re-checked and passed: differentiated, multiplied back, substituted.
    Verified,
    /// No certifying check exists for this kind of answer (simplify: Richardson).
    Uncheckable(Theorem),
    /// A check exists and was not run (a work limit, or the check is suite-only).
    Unchecked,
}
```

Note `Uncheckable(Theorem)` is the honest answer for `simplify`, and it makes
`Theorem::Richardson` reachable in the `Found` case rather than only as a refusal —
"here is your answer, and here is why nothing can certify it" is a stronger thing to say
than either half alone.

### 4.4 `Undecidable` and `Unknown` are unreachable, so today's reason is false

The sharpest honesty bug in the codebase, and the one most worth fixing first on its
merits.

`Reason::Undecidable(Theorem)` and `Reason::Unknown(OpenProblem)` are never constructed
(§1). So a Richardson-class question — two expressions that cannot be compared for
equality — comes back as something else, and the best case is
`Reason::OutsideScope`, documented as *"Decidable, but not built here (yet)"*.

Every word of that is wrong for this case. It is not decidable. It will not be built. The
"(yet)" promises a future that provably cannot arrive. A user reading it would reasonably
file a feature request, and the honest answer is a 1968 theorem.

The same holds for constants mixing π and e: reported as not-built, actually waiting on
Schanuel's conjecture.

Fixing it needs no new machinery — only the admission at the site where the comparison
gives up. It is the cheapest honesty win available and it makes two cited, carefully
designed variants real.

### 4.4 as built (2026-12-23, the user's call: this one first)

`CantTell::cannot_decide_zero(&Expr)` in `lang/verdict.rs` picks the reason from what the
number is built from, and the three sites that asked "is this constant zero?" and got no
answer now use it (`cas/stationary.rs`: a candidate point, a number among the equations, an
equation at a family's samples). Checked by five tests in `tests/verdict.rs`.

The classes, and why each is the honest reason:

| Built from | Reason | Why |
|---|---|---|
| sin, cos, tan (sec, csc, cot) or \|·\| | `Undecidable(Richardson)` | Richardson's 1968 class; a superset of an undecidable class is undecidable, so one `sin` settles it |
| exp, ln, log, the hyperbolics, or π **and** e together, or a power with a transcendental exponent | `Unknown(Schanuel)` | decidable given Schanuel (Macintyre–Wilkie); π − e is not known to be non-zero |
| rationals, roots, π alone, e alone, a power with an algebraic exponent | `OutsideScope` | genuinely decidable — π and e are known transcendental, real algebraic signs fall to Sturm — just not built |
| Γ, erf, Bessel, polygamma, floor, inverse trig, i | `OutsideScope` | **the remaining gap**, below |

What was found:

- **A wrong expectation of my own, caught by the test.** `e² − 7` was first put in the
  Schanuel group. It is not: e is transcendental (Hermite), so zero tests in ℚ(e) are
  decidable, and `OutsideScope` is the true reason. The same for `2^√2` (Gelfond–Schneider).
  Writing the classes down is what exposed it — which is the argument of §7 in miniature.
- **Powers needed their own rule.** `e^2` parses as `Bin(Pow, Const(E), 2)`, not as a
  `Func::Exp` call, so the function-name walk missed it entirely. The rule built: aᵇ is
  e^(b·ln a) *unless b is algebraic*, where the power stays in the base's class. So `π²`
  stays decidable and `e^e` and `2^π` wait on Schanuel.
- **The hyperbolics are exp and ln**, so `sinh`, `cosh`, `tanh` and their inverses go in
  the Schanuel class, not with the trig functions. Inverse trig went to the gap below: not
  Richardson's cited class, and not exp-log either.
- **One site held two failures.** `no_common_root`'s loop returned one reason for both "this
  zero test can't be settled" and "the family's samples disagree". Split: the first is
  §4.4's, the second is honestly `OutsideScope`.

**The remaining gap, stated rather than hidden.** Γ, erf, Bessel and friends have no known
decision procedure *and* no theorem naming them, so none of the four reasons is true for
them; they keep `OutsideScope`, whose "(yet)" is still a promise nothing can keep. Closing
it needs either a fifth reason or an `OpenProblem` variant for "no decision procedure is
known", which is a different kind of thing from a named conjecture. Left for the user
(§10, question 6).

Not touched: `exact_points.rs:63` ("can't tell whether a point is where the function is
defined") is a definedness question, not a zero test, and wants its own pass.

## 5. Where reasons die on the way out

### 5.1 The `Option` boundaries

41 candidate paths in `cas/` return `Option<Expr>` or `Option<Poly>`. Most are internal
helpers where `None` honestly means "this rule does not apply" and no reason is owed —
the count is an upper bound on suspects, not a defect list. The audit is to find the
subset where **a caller needed a reason the signature could not carry**;
`integrate_or_risch` (§3.1) is the confirmed one.

The conversion target already exists: `Stop` (bad input, or can't tell) with
`Stop::into_verdict`, which `verdict.rs` introduced for exactly this. So this is applying
an existing mechanism at more boundaries, not inventing one.

### 5.1 as built (2026-12-25, `eigen`)

- **`eigen` and `eigen_call` give a `Verdict`.** They were `Result<Eigen>`, with `solve`'s
  can't-tell rebuilt as a `MathError` from its words alone, so
  `eigen([[approx(0.5), 1], [0, 1]])` looked like bad input. Bad input (not square, `λ` in
  the matrix) is still a `MathError`; a matrix with letters past 3×3, an eigenvector the
  method doesn't reach and numbers too big are can't tells.
- **Coverage is `solve`'s own** (its `judge`), carried through. `solve`'s "none" on the
  characteristic polynomial (λ⁴ = −2) is found, some: "no real eigenvalues; more roots in ℂ,
  not listed". It said "no eigenvalues", which no n×n matrix has.
- **Rows.** A row that can't tell shows `can't tell: why` alone (`Worked::Unanswered`, as an
  `integrate` with no answer does); an `eigen` drawing line says it as its note.
- **Two refusals in `equilibria.rs` are now `unreachable!()`** (the user's call): "not two or
  three equations" (`Equilibria::new` and the one rate per state variable rule it out) and
  "too many equilibria to list" (both stationary solvers are can't tell past
  `MAX_STATIONARY_POINTS` before that).

### 5.2 Reasons do not compose

`CantTell` holds one reason. When four methods decline, three are thrown away. But
"I tried the rule table (no entry for xˣ), integration by parts (no reduction found), and
Risch (not elementary within the tower built)" is a far better answer than any one of its
parts, and it is precisely what the user wants when nothing worked.

```rust
pub struct CantTell {
    pub reason: Reason,          // the most informative of the attempts
    pub cause: Cause,
    /// What else was tried, and what each said. Empty for a single-method answer.
    pub also_tried: Vec<(Method, Cause)>,
}
```

With a cap on the vector's length, as every collection here is capped. The printing rule
wants thought: the display column should lead with the most informative attempt and offer
the rest, not list four lines by default.

This is also the structural answer to "better reasons" as a *measurable* improvement —
a refusal that names three attempts is observably better than one that names one, and
§7's file shows the change as a diff.

### 5.3 Dispatch as a table, not a cascade

The deeper form of §5.2: make method applicability **data**, so "no method claims this
input" is a precise statement and the methods that did try keep their reasons.

**The precedent is already in the codebase** — D2's `derivative_paths::path` picks between
the Direct and Jacobian paths from a benchmark table (`derivatives.md`). The same move for
`integrate` and `solve` is a second real use, which is the bar CLAUDE.md sets.

Do it as a **table**, not a `Method` trait. A trait with declared scope is exactly the
abstraction the "keep it easy to picture" rule says to refuse — trait objects, a registry,
dynamic dispatch, and a plugin architecture nobody asked for. A `match` on the input's
shape returning which methods claim it is the same information, visible on one screen, and
exhaustively checked by the compiler.

## 6. The budget, reported

Nobody does this, and this project is uniquely able to.

Every loop here is bounded — `MAX_POLY_DEGREE`, `MAX_PRIMES`, `MAX_ROWS`, `MAX_CHAIN_WORK`,
`MAX_SIGN_DEGREE`, `FAMILY_SAMPLES`, `SQUARE_PART_LIMIT`, `Integer::trial_limit`,
`Poly::work`. The limits are real, carefully chosen, and **per-module and invisible to the
answer.** So `TooCostly` cannot say whether the limit was missed by a hair or by three
orders of magnitude.

```rust
pub enum Reason {
    …
    /// Decidable, but a work limit was reached: which one, and how much was used.
    TooCostly { limit: Limit, used: u64, cap: u64 },
}
```

What it buys, in order of value:

1. **The dead end becomes actionable.** "Used the full 20 000 units of `MAX_CHAIN_WORK`"
   invites raising the cap; "used 19 of 1 000" says the limit is not the problem and the
   reason is misattributed — which is a bug report the user can file from the answer.
2. **`TooCostly` becomes falsifiable.** A refusal claiming a work limit while using 2 % of
   it is lying, and §7's file would catch it.
3. **The limits become tunable with evidence** rather than by feel, which is front G's rule
   (measure, then act) applied to the CAS.

The cost is threading a budget through recursive calls, which is the part to be careful
about: `derivative`'s stack margin (`derivatives.md`, "derivative's stack") is already
thin, and a fat budget struct in a recursive frame is exactly the kind of thing that ate
900 KB of the 1 MB stack once before. A `&mut Budget` (one pointer) rather than a value,
and no new temporaries on recursive paths.

## 7. The net, first: refusals as specified test data

**Do this before any of §4, §5 or §6.** It needs no type changes and works against today's
strings.

`mathcore/tests/regression/` holds `cases.txt` and `expected.txt` for answers. Refusals get
the same treatment: a file of inputs with the reason and detail each must produce. The
project already has the rule that fits — *"The regression tests hold today's answers …
changing one on purpose means editing its line and saying why in the commit."*

Three things at once:

1. **A safety net** before touching 79 `detail` sites and auditing 41 signatures. Without
   it, a refactor that silently changes a reason is invisible.
2. **Evidence.** Reading 79 expected strings in one file is what makes the case for §4.2
   concrete rather than stylistic — and it is where §4.4's false reasons become visible in
   bulk.
3. **The progress metric the user described.** Every improvement becomes a reviewable diff
   in one file: a line moves from the refusals file to the answers file (*what it can
   solve* grew), or a reason gets more specific (*the reasons* got better). "That
   distinction is what allows for progress" stops being a principle and becomes a diff.

It also gives `tests/completeness.rs` (O9b) the thing it lacks. That report is generated
from a seed and is explicitly not a ratchet (the user, 2026-12-22) — good for a snapshot of
*shape*, but it cannot notice a reason turning false. The refusals file is the ratchet,
and the report stays the summary.

### 7 as built (2026-12-23, round 27)

`mathcore/tests/refusals.rs` plus `refusals/cases.txt` and `refusals/expected.txt`, in
`regression.rs`'s style exactly: one input per line, one answer per line, text matched
exactly. 42 cases, grouped by entry point (`solve_with`, `solve_equation`, `solve_system`,
`definite`, `antiderivative_verdict`, `Equilibria::exact` as the vehicle for
`cas/stationary.rs`, `solve_stationary3` directly, `CriticalSurface::find`, `eigen`), each
run against the real public API — no hand-fed `CantTell` construction, which would lock in
wording nobody can reach. Every line was produced by running the case and copying its
output, not by predicting it: several predicted inputs came back `Found` instead (a
numeric search's "some roots form an interval" and "not solved exactly" live inside
`Coverage::Some` of a `Found`, not top-level `CantTell` — `verdict_line`'s match has a
branch for that the first draft didn't).

**What's false, found by writing the net down (the round's headline):** `cas/stationary.rs`'s
`no_common_root` still has the exact defect "4.4 as built" fixed in its sibling `holds_at` in
the same file: one message, `"a root of both: a curve of solutions, or undecided"`, covers
both "proven: a shared root, so a curve" and "a zero test nothing can settle" — the latter
should be `CantTell::cannot_decide_zero`'s finer reason (here, `Undecidable(Richardson)`,
since the sample substitutes `sin(1)`). `holds_at` already shows the fix (its comment: "Two
different failures, so two different reasons"); `no_common_root` wasn't touched when that
split was made. Input: `solve_stationary(sin(x), sin(x) - sin(1), ["x", "y"])`. Not fixed
here (`cas/stationary.rs` is another agent's file this round); captured verbatim and
reported.

A second, smaller one found outside `stationary.rs` and fixed on the spot (the fence's
exception: flatly wrong, one line, no other agent's file): `cas/risch/convert.rs`'s
`Undecided::Relation` mapped to `Reason::OutsideScope` ("decidable, but not built here
yet"). Its own doc comment on `Relation::Undecided` (`cas/risch/structure.rs`) says why it
arises: "the points were singular every time, or the numbers got past a bound" — a work
limit, `Reason::TooCostly`'s own definition, not a missing feature. Moved it to join
`TooBig` in the `TooCostly` arm of `Undecided::reason`; the `Display` wording (used as the
detail, unchanged) already reads as a bound anyway ("a relation … wasn't decided"), so no
wording changed, only which of the four reasons it is filed under. Confirmed reachable with
`x/(atan(1/x) + atan(x))`.

**Inert, not false:** two sites read like they can never fire from a parsed input (checked,
not fixed — deleting dead refusal text is the user's call): `equilibria.rs`'s "not two or
three equations" sits behind a count `Equilibria::new` already enforces; its "too many
equilibria to list" is behind a cap `solve_stationary`/`solve_stationary3` already enforce
upstream, with the list only shrinking after. `matrix/eigen.rs:111` is a live site but not a
`CantTell` by the time it reaches a caller: `Verdict::CantTell(why) => return
Err(MathError::new(why.detail))` discards `why.reason` entirely, so `eigen`'s refusal is
indistinguishable from bad input (§5.1's "reasons die at the boundaries", confirmed in the
source, not fixed: `eigen`'s signature has no `Verdict` to put it back in).

**Unreached, not dead** (tried against a real input, found none): `Undecided::Cancellation`
(five rational/exponential integrands tried, all either integrate or prove `None(Risch)`);
`cas/stationary.rs`'s three `cannot_decide_zero` call sites (reaching the specific "can't
decide this constant's sign" branch needs a resultant or isolation candidate whose
coordinate is exactly such a constant, past what a few tries constructed; three attempted
systems gave "a factor with no exact roots" or the common-factor message instead); the
`cas/stationary.rs` sites behind `constrained/exact.rs`, `constrained/space.rs`,
`critical/exact.rs`, `critical/space.rs`, `critical/numeric.rs` and `exact_points.rs` (not
attempted this round: reaching them needs a real surface/constraint pair through
`ConstrainedSurface`/`CriticalSurface`'s `.exact()`, not a hand-fed call —
`constrained/curves.rs`'s `curve_of_extrema` was tried that way and excluded for exactly
that reason: its wording is confirmed, but no end-to-end input was found, so it stays out
rather than lock in untested wording). A fuller pass through those six files is open work,
not this step's.

`solve_stationary3`'s two cases are matched by `Debug` text, not `verdict_line`'s
reason/detail shape: `Stop`/`Stopped` aren't re-exported from the crate root, and a `pub
use` to tidy one test file isn't worth widening mathcore's public API (the fence holds: no
type change). The two-unknown equivalents of both messages are in the file in their normal
shape, so coverage isn't lost, only one case's legibility.

## 8. Order

| | Step | Why here | Size |
|---|---|---|---|
| 1 | §7 the refusals file | the net, and the metric; no type changes | small |
| 2 | §4.4 reachable `Undecidable`/`Unknown` | **done 2026-12-23** ("4.4 as built") | small |
| 3 | §4.1 `Rigour` | **done 2026-12-24** ("4.1 as built") | small |
| 4 | §4.2 `Cause` over 79 sites | the audit *is* the conversion; §1's net makes it safe | medium |
| 5 | §5.1 `Option` → `Stop` on the real subset | reasons stop dying | medium |
| 6 | §5.2 `also_tried` | reasons compose; needs 4 first | small |
| 7 | §6 budget reported | needs care on the stack; wants 4 and 5 done | medium |
| 8 | §4.3 `Checked` | wants front V's §3 checks to exist first | small |
| 9 | §5.3 dispatch as a table | the largest; do last, and only as data | medium |

Steps 1–3 are a round. They are also the three that most directly answer what was asked
for, which is a good sign about the ordering.

## 9. What this does not change

The fence, so this stays a restructuring and not a rewrite:

- **The three kinds of answer stay three.** No fourth variant. An ambiguous question is
  still bad input (a `MathError`), not a verdict — "never guess the variable" is a
  different rule and it is already right.
- **`Proof` is not touched.** Its four variants are earned and sufficient; growing it is
  front C's and I's business as they add decision procedures.
- **No `Method` trait, no registry, no plugin architecture** (§5.3).
- **No proof kernel and no witness-checking architecture** — `confidence.md` §6 fences
  that off and this file does not reopen it. `Checked` (§4.3) is a three-variant enum, not
  a certificate format.
- **`document` and the display column follow, they do not lead.** Every change here shows
  up as better words in a row; none of it is a UI redesign.

## 10. Open questions for the user

1. **`Cause` as one enum or one per area?** One enum is simpler to match and to print, and
   risks growing to ~40 variants. Leaning one, grouped by area with comments, because
   `document` has to print all of them anyway. **Answered:** one enum ("4.2 as built").
2. **Does `also_tried` (§5.2) show by default**, or behind the row's expansion? Leaning
   most-informative first, rest on request — four lines per refusal would make the display
   column unreadable.
3. **Is `TooCostly`'s budget reporting worth the threading** (§6), given the stack margin?
   A spike on one area (`stationary.rs`, which has the most limits) would answer it with
   evidence rather than opinion.
4. **Should the refusals file be a ratchet** (a refusal getting *vaguer* fails the build),
   or a snapshot like `completeness.rs`? Leaning ratchet — that is the whole point — but it
   is the same call made the other way in O9b, so it is worth making deliberately.
5. **The gap left by §4.4**: Γ, erf, Bessel, floor and inverse trig have no decision
   procedure *and* no theorem naming them, so all four reasons are false for them and they
   keep `OutsideScope`. A fifth reason, an `OpenProblem` variant for "no procedure is
   known", or reworded `OutsideScope` without the "(yet)"? Leaning the last: it is the
   smallest change and the "(yet)" is the only false part.
6. **`Rigour::Enclosed` before or after V1?** The variant is meaningless until something
   produces an enclosure, so possibly they are one step.
