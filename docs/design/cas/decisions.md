# Track C: the homemade CAS, and its decisions

Status: decided · Front: C · Touches: mathcore
Dates: decided 2026-11-22
Checked by: `mathcore/tests/properties.rs` and `stress.rs` (decision 3: how the CAS is tested), `regression.rs` (was `parity.rs`), and the per-step files named in `c1-canon.md` and `c2-polynomials.md`; `layers.rs` (the CAS uses no `numeric/`).

What Track C is, the three decisions every CAS step builds on (simplify with guards, exact numbers everywhere, how it's tested), and reading. The steps: c1-canon.md, c2-polynomials.md, domain.md. Moved from ROADMAP.md word for word.

## Track C: a homemade CAS (alongside everything else)

mathcore already has a small computer algebra system's core: an expression tree, symbolic
`diff`, `simplify`, `substitute`, user functions inlined while parsing, `linearize`. This track
grows it out of passion, toward completeness (the user, 2026-12-06): each area is taken
as far as a decision procedure goes inside a stated scope, as I3 did for integration,
whether or not a course needs it. Nothing else waits on it. Each item follows the rules
(tests first, properties, bounded loops) and decision 4 (three kinds of answer).

### Track C decisions (the CAS discussion, 2026-11-22; the user accepted all three; decision 4 added 2026-12-06)

1. **Domain policy: simplify freely, but remember what was cancelled.** The canonical form
   cancels like a textbook (x/x → 1), and the result carries **guards**: the pieces of the
   input that disappeared and must still be defined (x ≠ 0). Printed results say
   "for x ≠ 0"; a computed result that gets plotted (a derivative, hessdet's D) keeps its
   holes because the compiled function is NaN wherever a guard fails. This replaces the
   current rule-by-rule care ("no x/x → 1"), which three existing rules already break:
   `0·(1/x) → 0`, `(1/x)^0 → 1` and `(1/x) − (1/x) → 0` each lose the hole at x = 0.
2. **Exact numbers everywhere** (revised the same day, after comparing with Mathematica,
   Maple, SymPy and Maxima, which all split numbers into exact and approximate):
   `Expr::Num` holds a `Number`, either exact (a rational) or approximate (an f64), and
   exact combined with approximate gives approximate. Rationals only inside the CAS were
   rejected: integers past 2⁵³ (C2's expanded coefficients) would round on the way out,
   and numeric results (integrals, roots) would pass for exact. **Typed decimals are
   exact** (the user's choice: 0.5 means one half, as in Desmos; Mathematica and SymPy
   read 0.1 as approximate instead), and **`approx(…)` marks something approximate**
   (chosen over a `~0.1` prefix: it works on any expression, `approx(1/3)`).
3. **Start with C1 and the random-point oracle.** Readable printing (hessdet's D,
   `show diff(…)`) comes immediately, and every later item builds on the canonical form.

### Decision 4: three kinds of answer (the user's rule, 2026-12-06)

"Strip the opinion out of math." It applies to every answer the program gives, numeric
ones included, not only the CAS. Every answer is exactly one of:

1. **The answer.** Exact, or approximate and marked as approximate (`Number::Approx`,
   "≈", ", approximate"). An approximate answer says what it covers: roots *found* in a
   range, not *the* roots in it, unless that they are all of them is proven.
2. **"None", only when proven.** A proof inside a decision procedure: Risch's "has no
   elementary antiderivative" (I3), an equation or system reduced to a contradiction
   (C4), "no critical points, exact" when the exact system is solved completely.
3. **"Can't tell", with the reason.** Outside the method's scope, a work limit reached,
   a guard that can't be decided, a numeric search that found nothing ("no roots found in
   …"). Where it can, it says which: SIN's "no antiderivative found … undecided because …"
   is the model.

**Why "can't tell": four reasons.** Completeness can't mean never saying "can't tell":
some questions are proven undecidable. It means every "can't tell" names its reason, one of:

- **Undecidable**: no algorithm can decide it, proven. Zero-equivalence of expressions
  with x, π, ln 2, sin, exp and |·| (Richardson 1968); whole-number solutions of
  polynomial equations (Hilbert's 10th, Matiyasevich 1970).
- **Unknown**: it depends on an open problem. Whether e + π is rational; zero tests of
  constants mixing π, e and logs (Schanuel's conjecture).
- **Too costly**: decidable, but a work limit was reached (`TooBig`, the ~40 limits of
  O8g; CAD and Gröbner bases are decidable and can be doubly exponential).
- **Outside the scope**: decidable, but not built here (yet). Tan and roots in Risch
  (I3 decisions 1–2), parameters' roots in C4.

**Undecidable and unknown must name their source** (the user, 2026-12-06): the theorem
(`Undecidable(Theorem::Richardson)`) or the open problem (`Unknown(OpenProblem::Schanuel)`),
from a short list where each entry cites its paper. The honest reasons cost something to
claim; the lazy ones (too costly, outside the scope) stay visible.

Within a stated scope, an area is **complete** when its only "can't tell"s are
undecidable or unknown; too costly and outside the scope are the to-do list.

A heuristic's failure is never reported as kind 2. Decision 7 of `i3-risch.md` (constants
decided exactly, else "undecided", never a wrong "none") was the first instance of this
rule; it now holds everywhere.

**The random-point oracle** (the tests' judge for every CAS item). Whether an expression is
zero can't be decided in general (Richardson's theorem), but evaluating it at random points
is overwhelming evidence: a nonzero polynomial of degree d vanishes at a random point with
probability at most d/|S| (Schwartz–Zippel). So every rewrite is tested by comparing values
at seeded random points, and an answer that should be zero (`diff(F) − f` for an integral)
is checked the same way. It is a *test* and a *check*, never a definition of equality:
`x/x` and `1` agree at every random point, yet are different plots.

Items, in order:

- [x] **C1. Exact numbers and canonical forms** (design below; done 2026-11-23). `Number` (exact or
      approximate) in `Expr`, `approx(…)`; then flatten sums and products, collect like
      terms (x + x → 2x, x·x → x²), a fixed term order, guards.
      `simplify` becomes "into the canonical form and back"; `meaning` starts treating
      `x + 1` and `1 + x` as the same plot.
- [x] **C2. Polynomials** (design below, decided 2026-11-23; done 2026-11-24). Expand in `Canon`
      ((x + 1)² → x² + 2x + 1); a dense one-variable `Poly` with exact coefficients; factor
      the easy cases over the rationals: content and primitive part, rational roots
      (rational root theorem); square-free factorization by gcd(p, p′) (polynomial
      Euclid); `simplify` cancels common factors; `meaning` compares expanded forms;
      partial fractions `apart` (for C3).
- [x] **C3. Symbolic integration of basic forms** (done 2026-11-25: `c3-integration.md`; its own front, I, since), as Moses's SIN did: linearity and a table;
      derivative-divides (automatic u-substitution: for a subexpression u, if f/u′ has no x
      outside u, integrate in u); integration by parts for polynomial × exp/sin/cos/ln
      (tabular); partial fractions for rational functions. Every answer is checked by
      differentiating it (the oracle); otherwise the numeric integral that exists is used.
- [ ] **C4. Solving** (decided 2026-11-25: `c4-solving.md`). One `solve`, exact first, a
      printed answer: polynomials by factoring and formulas, ℂ roots noted, families in
      n ∈ ℤ for periodic equations, one occurrence undone step by step, linear systems now.
      Step 7c adds numeric roots inside the same `solve` later.
- [ ] **C5. Trig identities by polynomial reduction.** Replace sin u, cos u by s, c and
      reduce modulo s² + c² − 1 (a first taste of Gröbner bases), or go through Euler's
      formula and back.
- [ ] **Later, if ever: e-graphs** (the `egg` paper). Greedy rewriting can get stuck: the
      best answer sometimes needs a step that first makes the expression bigger
      (x(y+1) − xy needs distributing before it collapses to x). An e-graph keeps every
      form shown equal at once (an e-class is a set of equal expressions; children point
      at classes, so forms are shared, not copied), applies every rule everywhere until
      nothing new appears, then picks the smallest. Rule order stops mattering. The
      canonical form gets most of the benefit far more cheaply, so this waits.

The hard parts real CASes spend years on (one "simplest form", general integration, general
solving) are out of scope. Reading, when wanted: *Structure and Interpretation of Computer
Programs* §2.3.2 (a symbolic differentiator about mathcore's size); Joel Cohen, *Computer
Algebra and Symbolic Computation* (building one from scratch); the `egg` paper on e-graphs
(rewriting without getting stuck on rule order).
