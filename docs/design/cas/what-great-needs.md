# What a great CAS needs: an assessment

Status: review — nothing decided here · Front: C · Touches: mathcore
Dates: assessed 2026-12-23 (Claude, at the user's request)
Checked by: nothing. This file states no invariant and no test enforces it. What it says
is *built* was read off the files it names; what it says is *missing* was searched for by
algorithm name across `crates/mathcore/src`. The ordering in §7 is a recommendation, not
a decision: which fronts to take, and in what order, is the user's call.

An outside read of how far the CAS is from great, written after an audit of `cas/`,
`exact/` and `numeric/`. It names what already leads, what is load-bearing and missing,
and why the one idea the CAS has that no mainstream system has — `Verdict` — is absent
everywhere else. Two claims made in conversation before the audit finished were wrong and
are corrected in §4 and §2.

## 1. Three meanings of "great", and only two worth taking

The question "how far from a great CAS" has three different answers, and conflating them
is how this kind of project goes wrong.

**(a) Great for a math degree's coursework.** Every operation a course asks for, answered
exactly where exact is possible, with the answer shown honestly. Measured against: can it
do the problem sets through real analysis, ODEs, linear algebra and complex variables
without the user reaching for Wolfram Alpha. **Distance: 2–3 months of rounds.** The
blockers are §5's gaps 4 (limits) and 6 (symbolic ODEs), and nothing deep.

**(b) Great as a system a graduate student would reach for in a specific area.** Not
broad, but best-in-class at something nameable, and trustworthy enough that its answers
can be cited. Measured against: in its chosen area, does it beat SymPy on correctness and
on knowing the limits of its own knowledge. **Distance: ~6 months.** This is the right
target, and §8 says what the area should be.

**(c) Maple/Mathematica-class breadth.** Not a distance; a category error. Mathematica has
~6000 built-in functions and several hundred special functions with correct branch cuts,
built over 35 years by a large paid team. The special-function layer alone (Meijer G,
the hypergeometric transformation network, the asymptotic expansion machinery) is decades
of person-years. **Do not aim here.** Breadth is the one axis where a single person loses
by default, and every hour spent chasing it is an hour not spent on (b), where a single
person can actually win.

## 2. Where the CAS already leads

### `cas/risch/` — a real decision procedure

Sixteen files: Hermite reduction, the logarithmic part, the Risch differential equation
(`rde.rs`), the parametric logarithmic derivative (`parametric.rs`), structure theorems
(`structure.rs`), exponential and primitive towers (`tower.rs`, `exponential.rs`,
`primitive.rs`), and ℚ(√w) through `surd.rs`. That is the transcendental case of Risch,
taken seriously, with the algebraic case approached from the radical side.

**Correction to what was said in conversation.** It was claimed this is "a better
transcendental-case integrator than SymPy's." That overstates it. SymPy's `risch.py` is a
mature implementation of the same transcendental case from Bronstein, including RDE and
the parametric problems, and it is better tested by sheer exposure. The honest claim is
narrower and still strong:

- **Comparable in scope** to the best open-source implementation of the transcendental
  case, reached in five weeks by one person.
- **Better positioned in the architecture.** In SymPy, `integrate()` runs heuristics and
  Meijer-G first and falls back to Risch; Risch's verdict is therefore not the system's
  verdict, and "no elementary antiderivative" is easy to lose on the way out. Here Risch
  is the deciding path and its negative result surfaces as `Proof::Risch` — a theorem the
  user is shown, not an internal state.

That second point is not a small difference. It is the whole thesis of §8.

### `Verdict` — the idea nobody else has

`lang/verdict.rs`: every answer is `Found { value, exactness, coverage }`, `None(Proof)`,
or `CantTell(reason)`. `Proof` must be earned (`Risch`, `Contradiction`, `NotReal`,
`Exhausted(Methods)`). `Coverage::Some(CantTell)` carries *why the rest isn't known*.
`Exactness` is tracked and `and`-ed through a computation so that one approximate step
infects the result.

This is the most valuable thing in the project, and §3 is about why it is unique.

## 3. Why no other CAS has a verdict structure

It is not that nobody thought of it. It is that the decision is only available at the
start, and nobody who was at a start had both the type system and the motive. Eight
reasons, roughly in order of how much each one actually explains:

### 3.1 Retrofitting is impossible, and the window closes early

This is the real answer and the rest are details. If `integrate` returns `Verdict<Expr>`,
every caller must handle three cases. In a rewriting system *everything* is a caller:
`Simplify` calls `Integrate`, a user rule calls `Simplify`, a plot calls the user rule.
Adding a third kind to the answer type of a system with thousands of interoperating
functions means rewriting all of them, and no commercial or volunteer project can justify
that against shipping features.

So the choice is only ever available in the first months of a system's life. Macsyma
(1968), Reduce (1968), Maple (1980), Mathematica (1988) and SymPy (2005) each passed
that window decades ago. **This project is five weeks old and took it.** That is the
entire explanation, and it means the advantage is structural and permanent, not a trick
the others can copy.

### 3.2 The founding systems predate the type systems that make it cheap

`Verdict<T>` with exhaustive matching and a compiler that refuses a missing arm is a
1970s ML idea that reached mainstream engineering in the 2010s. The founding CAS systems
were written in Lisp and in-house languages: dynamically typed, no sum types, no
generics, no exhaustiveness checking. In that setting, a three-kinded answer is a
convention maintained by discipline across a million lines — which is to say, not
maintained. The natural Lisp encoding of "I couldn't" is *return the input unevaluated*,
and that became the convention precisely because it was the only cheap one.

### 3.3 The unevaluated form is load-bearing and hostile to verdicts

In Mathematica, `Integrate[f, x]` returning itself **is** the failure signal — and it is
the same object as the request. This is deliberate and genuinely clever: failures
compose. An unevaluated integral sits inside a larger expression, gets carried along, and
may be picked up later by a different rule, a supplied assumption, or a numeric path. The
system never has to decide "did this fail"; it just keeps rewriting.

The cost is that the design has **nowhere to put a reason**. An unevaluated
`Integrate[f, x]` cannot distinguish "no elementary antiderivative exists" from "my rule
table has no entry" from "I hit a recursion limit" — the three cases this project calls
`None(Risch)`, `CantTell(OutsideScope)` and `CantTell(TooCostly)`. SymPy inherited this
convention wholesale (`Integral(...)` returned unevaluated) along with its defect.

### 3.4 Proving "none" requires decision procedures, which most of a CAS does not have

`None(Proof)` can only be populated by a method that can prove a negative. Risch is one
of the very few true decision procedures in symbolic computation. Sturm's theorem is
another (`cas/real_roots.rs`). Interval arithmetic deciding a guard's sign is a third
(`exact/interval.rs`, `cas/enclose.rs`).

Most of a CAS is heuristic rule-matching, which can *never* justify a `None`. A system
whose integrator is a rule table has nothing to put in the `Proof` field — the variant
would be unreachable, and an unreachable variant does not get built.

**Which means the verdict structure and the decision-procedure-first architecture are the
same choice.** This project can afford `None(Proof)` only because it built Risch, Sturm
and interval-decided guards rather than a bigger rule table. That is the deep point, and
it is also the constraint: every future `None` has to be bought with a decision
procedure. It is why §7 puts factoring first — Cantor–Zassenhaus and Hensel are
procedures that *decide*, and each one widens what the CAS is allowed to assert.

### 3.5 The commercial incentive runs the wrong way

Maple and Mathematica are sold on breadth, demonstrated in demos and compared in feature
tables. An answer with a named caveat attached looks *weaker* in both than a bare answer,
even when it is strictly more informative. There is no market pressure toward epistemic
honesty; the pressure is toward confident output. This is why `Simplify` will return
something wrong on a branch cut rather than a guarded answer — a guard is a worse demo.

A personal project has exactly the opposite incentive, because its only user is the
person who will be bitten by the wrong answer.

### 3.6 Assumption systems are the bolted-on half of the idea

Mathematica's `Assumptions` and `ConditionalExpression`, Maple's `assume`, SymPy's
assumptions system are all reaching for the same thing from the other side: rather than
the answer saying "I can't tell, this guard is undecided", the *user* is asked to
pre-declare enough that the question becomes decidable.

`ConditionalExpression[expr, cond]` is genuinely close to `Found` + a guard — this
project's `Expr::Guarded` (`cas/domain.md`) is the same idea. But it is one construct
among thousands rather than a total account of what an answer is, it has no `None` and no
reasoned `CantTell`, and crucially it is **not what `Integrate` returns when it fails**.
The pieces exist everywhere, scattered; what is absent is the claim that *every answer is
one of three kinds*, enforced at the type level.

### 3.7 Where the discipline does exist, it is in provers, not CAS

Coq, Lean and Isabelle have exactly this epistemics — proved, refuted, or open, and
nothing may be asserted without a witness. That is also precisely why they are painful to
compute with, and the CAS/prover split exists because the two communities made opposite
trades. This project is attempting the unusual thing: prover-grade honesty about answers
with CAS-grade willingness to compute. Not many have tried it from the CAS side.

The instructive case is **Axiom/FriCAS** — the one strongly-typed CAS, with a genuine
algebraic type hierarchy in SPAD. It gets *domains* right (see §4) and still does **not**
do verdicts on answers. That is the best evidence that this is an orthogonal, deliberate
idea rather than something a good type system hands you for free.

### 3.8 The numerics world has the sibling idea, and it is respected

Interval arithmetic and validated numerics — INTLAB, and above all **Arb**, whose ball
arithmetic makes every number carry its own rigorous error bound — are the numeric
analogue of exactly this position. Arb is widely respected *because* of it, and is now
the computational backend other systems trust.

That is the proof the position is valuable and that there is an audience for it. Nobody
has done the symbolic equivalent. `exact/interval.rs` deciding guards is already this
project standing with one foot on Arb's side of the line.

## 4. What is already in place — correcting the "no domain tower" claim

**This was the second thing said wrong in conversation.** It was claimed there is no
domain tower and that generics should be introduced. The audit found the opposite: the
tower exists and is well made.

- `exact/field.rs` defines `Field`: `zero`/`one` asked *of a number, not the type* (so
  `ModP` carries its p and a tower element its level — the right call), fallible
  `checked_*` returning `None` rather than a wrong answer past `MAX_BITS`, `times(k)` for
  derivative coefficients, and `size()` so work bounds can count the cost of one
  operation.
- `cas/poly.rs` is `Poly<K = Rational>`, written once over any `Field` and used over
  four: `Rational`, `ModP`, the Risch `Tower`, and `Surd` (ℚ(√w)).
- `cas/mpoly.rs` is `MPoly<K>`, with `MPoly::gcd` already a **multivariate modular GCD**
  (residues per monomial, CRT-rebuilt).
- `cas/modular.rs` has prime generation below 2³¹, CRT reconstruction over up to
  `MAX_PRIMES` primes, and — the part that matters most — the discipline that **a rebuilt
  answer is only a candidate until checked exactly against the input**, so an unlucky
  prime can cost time or yield `None` but never a wrong answer.
- `cas/real_roots.rs` is Sturm over exact rationals; `exact/interval.rs` and
  `cas/enclose.rs` decide guard signs at 64/128/256 bits.

This is most of the substructure that the §5 algorithms stand on, and it is better
foundations than the earlier advice assumed. The remaining structural gap is narrow and
specific, and §6 states it.

## 5. The gaps, ranked by blast radius

### Gap 1 — Univariate factoring over ℤ is pre-modern. The highest-leverage item.

`cas/factor.rs` is: one denominator → common factor → `Poly::square_free` (Yun) →
**rational roots** → Kronecker for quadratic factors. Line 349 says it outright: cubic
and higher factors "would need Hensel's, not built."

Rational roots finds only linear factors. Kronecker is exponential and is why the
quadratic case is special-cased. So `x⁶ + x⁵ + x⁴ + x³ + x² + x + 1`'s split into two
cubics is invisible, and so is every irreducible-factor structure above degree 2.

This is the primitive everything stands on. Factoring feeds `solve` (C4a factors first),
`apart`, Risch's logarithmic part, resultant post-processing in `stationary.rs`, and any
future algebraic-number work. Every one of those is capped at the same place.

**What it needs**, and how much is already there:

1. **Squarefree** — built (`Poly::square_free`, Yun).
2. **Distinct-degree then equal-degree factorization mod p** (Cantor–Zassenhaus; or
   Berlekamp for small p). `Poly<ModP>` already works, so this is gcd-with-xᵖ-powers and
   a randomized split — on the order of 200 lines, and the randomness is a passed-in seed
   as the rules require.
3. **A Mignotte bound** on the coefficients of any factor, to know how far to lift.
4. **Hensel lifting** p → p² → p⁴ to exceed that bound. **This is the piece the current
   algebra layer cannot express** — see §6.
5. **Recombination**: try subsets of the mod-p factors. Brute force 2^r is fine to about
   r = 12; beyond it, van Hoeij's LLL-based recombination is the known answer and is a
   project of its own.

Prime selection needs a prime not dividing the leading coefficient or the discriminant —
`cas/modular.rs` already iterates primes and the "candidate checked exactly" discipline
already handles unlucky ones.

### Gap 2 — Multivariate *factoring* (the GCD is done)

`MPoly::gcd` exists. Factoring does not, and ROADMAP has "roots in x that depend on
parameters (multivariate factoring)" as C's next step. The route is multivariate Hensel:
evaluate all but one variable at a good point, factor the univariate image by Gap 1, lift
the variables back one at a time. **It is downstream of Gap 1 by construction** — it
calls it as a subroutine — which is a second reason to do Gap 1 first.

### Gap 3 — No Gröbner basis

`cas/stationary.rs` solves two equations in two unknowns by factoring both and taking
pairwise resultants, with a separately written three-unknown path for up to four
equations. Resultants blow up in degree, and the pattern does not generalise: a
four-unknown system would need a fourth hand-written path.

Buchberger with the Gebauer–Möller criteria over degrevlex, then FGLM to convert to lex
for actually reading off solutions, is well-trodden and about the size of `risch/`'s
smaller files. F4 is the serious version and can wait.

What it unlocks is not one feature but a capability: *elimination*. General polynomial
systems in any number of unknowns, implicitisation of parametric surfaces, ideal
membership, and the honest answer to "critical points in n variables" instead of three
special cases. It would let `critical/` and `constrained/` be written once.

### Gap 4 — No limits at all

Searched; there is no limit operation anywhere in mathcore. This is the most conspicuous
hole relative to target (a): limits are the second week of calculus I, and they block
asymptotes, improper integrals, series convergence tests, L'Hôpital, and residues.

The right algorithm is **Gruntz's** (comparability classes and the mrv set), not
L'Hôpital-by-rewriting, which loops and lies. Gruntz needs Gap 5.

### Gap 5 — No power series engine

`derivatives/taylor.rs` gets Taylor coefficients by repeated differentiation. Correct,
and the wrong shape: the work is exponential in the order, it dies at a singularity, and
it cannot represent a fractional exponent. A lazy or sparse **series ring** — plus
Puiseux series for fractional exponents — is the one component that feeds the most other
things: Gruntz limits, asymptotics, series solutions of ODEs, and residues (which in turn
improves integration).

### Gap 6 — No symbolic ODE solving

`ode.rs` is numeric only (no hits for separable, integrating factor, Bernoulli, exact).
With an ODE course ahead, this is the best course-payoff-per-line front available:
separable, first-order linear by integrating factor, exact equations, Bernoulli,
constant-coefficient linear, undetermined coefficients, variation of parameters, and the
Laplace transform. All well-specified, all testable, none research-grade. Kovacic's
algorithm (second-order linear with Liouvillian solutions) is the decision-procedure
version and the one that fits §8's thesis — it can prove *no* Liouvillian solution
exists, which is another earned `Proof`.

### Gap 7 — Integer factoring is trial division only

`Integer::trial_limit` (`exact/integer.rs:103`) even *shrinks* the bound quadratically as
the number grows. `cas/modular.rs`'s `is_prime` is deterministic trial division, used for
generating primes. There is no Miller–Rabin, no Pollard rho, no ECM.

This bites `square_part` and radical simplification now, and will bite Gap 1's prime
selection. Miller–Rabin with the known deterministic witness set for u64 is ~40 lines and
strictly better than what is there; Pollard rho is ~60.

### Gap 8 — Bigint arithmetic is schoolbook

`exact/nat.rs:73` is the O(n²) double loop; `div_rem` is schoolbook long division with
add-back. Entirely fine at current sizes, and it becomes the ceiling the moment Gap 1,
Bareiss (`fraction_free.rs`) and resultants start producing the coefficient blowup they
are known for — which is exactly what the next two fronts do. Karatsuba above a ~32-limb
threshold is ~80 lines and is the cheapest performance work in the project. Toom-3 and
Newton division only if measurement asks.

### Gap 9 — No symbolic summation

`cas/rational.rs` does rational sums. Gosper's algorithm (indefinite hypergeometric) and
Zeilberger's (definite) are integration's direct siblings — and Gosper, like Risch,
**decides**: it proves no hypergeometric antidifference exists. Another earned `Proof`,
and a natural companion piece to §8.

### Gap 10 — Algebraic number fields are not a first-class domain

`Surd` (ℚ(√w)) and `root_sum`/`root_sum_tower` are clever partial answers. The general
thing is ℚ(α) for α a root of any irreducible polynomial: arithmetic in the field,
factoring *over* it, primitive element reduction for ℚ(α, β), and Trager's algorithm for
integrating with algebraic constants. This is what turns "exact answers containing √2 and
i" from a collection of cases into one mechanism. It is downstream of Gap 1 (factoring
over ℚ(α) reduces to factoring over ℚ by the norm).

## 6. `Field` stops exactly where factoring begins

The one real structural gap, and it is narrow.

`Field` requires that every non-zero element divide. That is true of `Rational`, `ModP`,
`Tower` and `Surd` — the four it is used over. It is **not** true of the two domains
Hensel lifting lives in:

- **ℤ**, where factoring over the integers actually happens (Gauss's lemma makes this the
  real problem, not factoring over ℚ), and
- **ℤ/pᵏ**, which is the entire point of lifting and is *not a field* for k > 1 — p has
  no inverse there.

So Gap 1 step 4 cannot be written against the current abstraction at all. What is needed
is not "introduce generics" (they are there) but **a ring layer beneath `Field`**:

- A `Ring` with `checked_add/sub/mul`, `zero`/`one`-of-a-value, `negate`, `times`, `size`
  — i.e. `Field` minus `checked_div`. `Field: Ring` then adds division, and every
  existing `impl<K: Field> Poly<K>` method that never divides moves down to
  `impl<K: Ring>` unchanged.
- A `GcdDomain: Ring` adding `gcd` and exact division, which ℤ satisfies and a field
  satisfies trivially. `MPoly::gcd`'s content/primitive-part handling wants this.
- `ModPk` in `exact/`, alongside `ModP`, carrying p and k, for the lifting ladder.

Two things to hold onto while doing it. First, `Field`'s decision to ask `zero()` and
`one()` *of a value* rather than the type is what makes `ModPk` expressible at all — keep
it. Second, `size()` feeding `Poly::work` is how bounded-work survives bigints
(`i3-risch.md`, "I3a as built"); a `Ring` without it would quietly remove the project's
only defence against a factoring run that never ends.

This is a refactor of the bottom of `exact/`, not a rewrite, and it is a prerequisite for
Gaps 1, 2 and 10 — which is why §7 puts it first despite being invisible to the user.

## 7. A suggested ordering, and what each costs

Estimates are in rounds at the pace of rounds 1–25, and assume the usual gates. **The
ordering is the user's call**; this is one defensible path, built so that each step is
unblocked by the one before it.

| | Step | Why here | Rough cost |
|---|---|---|---|
| 1 | §6's `Ring`/`GcdDomain` layer + `ModPk` | Prerequisite for 2, 3, 8. Invisible, unavoidable. | 1–2 weeks |
| 2 | Gap 1: Cantor–Zassenhaus + Mignotte + Hensel + brute-force recombination | The primitive everything waits on | 2–3 weeks |
| 3 | Gap 7 + Gap 8: Miller–Rabin, Pollard rho, Karatsuba | Cheap; step 2 makes them matter | 1 week |
| 4 | Gap 6: symbolic ODEs | Best course payoff; independent of 1–3, so it can run in parallel or move earlier if a course needs it | 3–4 weeks |
| 5 | Gap 5 + Gap 4: series ring, Puiseux, Gruntz limits | Closes the conspicuous hole; feeds asymptotics and residues | 4–6 weeks |
| 6 | Gap 2: multivariate Hensel factoring | Calls step 2 | 3–4 weeks |
| 7 | Gap 3: Buchberger + Gebauer–Möller + FGLM | Lets `critical/` and `constrained/` be written once | 3–4 weeks |
| 8 | Gap 10: ℚ(α), Trager | Calls steps 2 and 6 | 4–6 weeks |
| 9 | Gap 9: Gosper, Zeilberger | Another decision procedure; a natural §8 piece | 2–3 weeks |

Steps 1–5 reach target (a) comfortably. Steps 1–9 reach target (b). Call it five to seven
months, which for one person going from nothing to that is fast enough to be worth saying
plainly: the bottleneck will be mathematical understanding, not code, and that is the
part that is also the point.

Two notes on sequencing against the existing rules. Each of these steps is a loop over
user input and so needs its bound stated up front (`MAX_POLY_DEGREE` is the model, and
`Poly::work`/`size` is how to count): Hensel needs a lift-count cap, recombination a
subset cap, Buchberger an S-pair and degree cap. And each needs its hostile input in
`tests/stress.rs` — the Swinnerton-Dyer polynomials are the standard adversary for
recombination (every mod-p factor is a quadratic, so brute force sees 2^r), and they
belong there from the first commit of step 2.

## 8. The lane: the CAS that never lies about what it knows

Coverage is the wrong goal and the one that cannot be won. The position to take is the
one the project has already half-taken without naming it:

> **Every answer carries a proof or a named reason. Nothing is asserted that was not
> decided.**

Nobody holds this ground. §3 explains why: the founding systems cannot retrofit it, the
commercial ones are paid not to want it, the typed one did not think to, and the provers
that have it cannot compute. Arb (§3.8) demonstrates both that the position is reachable
and that a field will respect a system that takes it.

The project is already most of the way there and the pieces fit together better than
their separate design files suggest:

- `Verdict` is the frame.
- Risch is the flagship decision procedure, and the thing that makes `Proof` more than a
  nice idea.
- Sturm, interval-decided guards, and Canon's exact sign are the smaller ones.
- Guards (`Expr::Guarded`, `cas/domain.md`) are the "answer plus condition" case that
  Mathematica has as one construct among thousands and this project has as policy.
- The determinism rules mean every verdict is reproducible, which is what makes it
  citable.

What reframing changes, concretely: **a front that can prove a negative is worth a little
more than one that cannot**, other things being equal. Kovacic (Gap 6) proves no
Liouvillian solution. Gosper (Gap 9) proves no hypergeometric antidifference. Factoring
(Gap 1) proves irreducibility. Gröbner (Gap 3) proves a system inconsistent — `1 ∈ I` is a
`Proof::Contradiction` over any number of unknowns. Each buys a new thing the CAS is
*allowed to assert*.

A tiebreaker, not a filter: these fronts earn their place by answering questions, and
proving negatives is a bonus on top. Choosing steps *only* by what they let the system
prove is how this turns into the endless hole the user ruled out (confidence.md §6).

The completeness report (O9b, `verdict.md`) is the right instrument for this and is
probably under-used: it is the measure of the thesis. "What fraction of answers are
`CantTell`, and for which reason" is the number that should go down, and it is a more
honest progress metric than any feature checklist.

This is also, incidentally, the publishable version of the project. "A computer algebra
system with a total epistemic account of its answers" is a paper; "a CAS with many
features" is not.

**This is a lane, not the project's purpose.** The user's call, 2026-12-23: confidence in
the answers and honesty about the non-answers is what is wanted — pursued where it is
cheap, which is most places — and *not* formal verification as an end, which "is kind of
an endless hole that will limit the scope to an extreme degree". The work is front V,
[../confidence.md](../confidence.md), whose §6 fences off what this section's enthusiasm
would otherwise have led to. Fronts C and I keep their own reasons for existing: they
produce answers, and V checks them.

## 9. What not to chase

- **Breadth of special functions.** §1(c). `numeric/special.rs` covering what courses
  need is right; the hypergeometric network is a career.
- **Speed as a goal.** Karatsuba (Gap 8) is worth it because it unblocks correctness work
  at realistic sizes, not because it is fast. The project's performance discipline should
  stay what it is: measure, then act (front G's rule).
- **Arbitrary-precision floats.** Tempting next to `exact/interval.rs`, and mostly a
  trap — the interval work is already the rigorous version of what arbitrary precision is
  usually reached for.
- **A proof assistant.** The §3.7 line is the one to walk up to and not cross. Verdicts
  about computed answers are the goal; machine-checked proofs of theorems are a different
  project and would eat this one.
- **Parsing, pretty-printing, and UI breadth.** Already good enough, and not where the
  remaining interest is.

## 10. The short version

The foundations are better than they look from outside: `Field`/`Poly<K>`/`MPoly<K>`,
modular reconstruction with exact candidate checking, Sturm, intervals, and a serious
Risch. The one structural gap is that the algebra layer stops at fields, exactly where
factoring needs rings (§6). The one load-bearing algorithmic gap is modern univariate
factoring (§5, Gap 1), and almost everything else is downstream of it. The one
conspicuous user-facing gap is limits (Gap 4). And the distinctive thing the project
already has, now its own front rather than its thesis, is `Verdict` (§8, and front V in
[../confidence.md](../confidence.md)).
