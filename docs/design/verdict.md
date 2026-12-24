# One answer type: `Verdict<T>` (O9a, with O9f A and O9b)

Status: done 2026-12-22 (O9a, O9f A, O9b) · Front: O · Touches: mathcore (lang/verdict.rs, cas/risch/, cas/integrate.rs, cas/solve*.rs, cas/system.rs, cas/stationary.rs, cas/words.rs, the top's solve_call.rs, critical/, constrained/, equilibria.rs, exact_points.rs, work_out.rs), document (the rows that show answers), app (solved_math.rs), render (the exact points it draws)
Dates: accepted 2026-12-06 (O9a), 2026-12-10 (O9f A), 2026-12-22 (O9b: a report); designed 2026-12-22
Checked by: `mathcore/tests/verdict.rs`; the regression tests (printed answers unchanged); `mathcore/tests/completeness.rs` (O9b's report)

The spec is the user's rule in CLAUDE.md, "Every answer is one of three kinds", and
`cas/decisions.md`, decision 4. Today each feature says it its own way: Risch's `Decided`
and `Undecided`, a system's `NoSolution`, the top `solve`'s `Answer` and `NumericRoots`,
an error that `gave_up` recognises by its words, `if let Ok(exact)` for "no exact method
answered", hessdet's and the constrained test's `Fails`. O9a gives them one type.

## The type

In `lang/verdict.rs`: below `cas/` (which produces most answers) and above `exact/`; it
uses only `lang/error.rs`. Plain owned data; the one generic is `Verdict<T>` itself.

```rust
pub enum Verdict<T> {
    Found(Found<T>),     // (1) the answer
    None(Proof),         // (2) none, proven
    CantTell(CantTell),  // (3) can't tell, and why
}

pub struct Found<T> {
    pub value: T,
    pub exactness: Exactness,   // Exact | Approximate
    pub coverage: Coverage,     // All | Some(CantTell): only those found, and why not all
}

pub enum Proof {
    Risch,                 // the Risch algorithm: no elementary antiderivative (I3)
    Contradiction,         // the equations reduce to 0 = c ≠ 0, or the domain fails at the solution
    NotReal,               // every solution would be non-real (sin(x) = 2), and the unknown is real
    Exhausted(Methods),    // an exact method that gives every solution gave none in the domain
}
pub struct Methods { pub isolation: bool, pub resultants: bool }  // cas/stationary.rs's two

pub struct CantTell { pub reason: Reason, pub detail: String }
pub enum Reason { Undecidable(Theorem), Unknown(OpenProblem), TooCostly, OutsideScope }
pub enum Theorem { Richardson, Matiyasevich }     // each cites its paper
pub enum OpenProblem { Schanuel }
```

- `Coverage::Some` carries a `CantTell`: an answer that lists only some says why the rest
  isn't known (a numeric search sees only what it samples; a factor of degree 5 left
  unsolved). "All" is the claim that needs proof.
- `CantTell::detail` is the words that say why, as the user reads them: today's message
  (`Undecided`'s clause, solve's "can't solve … exactly yet"). The reason is what O9b counts.
- `Undecidable` and `Unknown` name their source (decision 4). Since "4.4 as built"
  (2026-12-23) `CantTell::cannot_decide_zero` claims them: `Undecidable(Richardson)` when the
  expression is in Richardson's undecidable class, `Unknown(Schanuel)` when deciding it waits
  on Schanuel's conjecture. It is called from three places in `cas/stationary.rs` — though
  round 27's refusals file could not construct an input that reaches those three, so they are
  claimed in code and unconfirmed from the outside (`tests/refusals.rs`'s inventory).
- `Display for Verdict<T: Display>`: the value, the proof's words (`no solutions`,
  `no real solutions`, `no elementary antiderivative`), or the detail.
- Constructors: `Verdict::exact(v)`, `Verdict::approximate(v, coverage)`,
  `CantTell::outside_scope(detail)`, `CantTell::too_costly(detail)`; `found()` gives the
  value of a `Found`.

**Inside mathcore, a method that stops** returns `Result<T, Stop>`, `Stop` being
`Error(MathError)` (bad input: still an error) or `CantTell(CantTell)`; `?` turns a
`MathError` into a `Stop`. The function that answers turns that into
`Result<Verdict<T>>` (`Stop::into_verdict`). So "bad input" and "can't tell" stop being one
type told apart by its words (`gave_up` goes). Risch keeps `Undecided` as its own `Stop`:
ten files use it with `?`, and it names the reason precisely; it becomes a `CantTell` where
Risch answers (`decide`), its `Display` the detail, `TooBig` too costly, the rest outside
the scope.

## Each shape

| Today | After |
|---|---|
| `risch::Decided { Found, None, Undecided }` | `Verdict<Expr>`: exact found; `None(Proof::Risch)`; can't tell from `Undecided` |
| `risch::convert::Undecided` | Risch's internal stop, as above; `Undecided::reason()` gives the `Reason` |
| `antiderivative → Result<Integrated>`, "no antiderivative found" an error | `Result<Verdict<Integrated>>`; the messages are made in one place (`integral_message`) for `work_out` and `steps` |
| `definite → Option<Expr>` | `Verdict<Expr>`: exact found, or can't tell why (O9f A) |
| `cas::solve::Solutions` + errors that `gave_up` matched | `solve_equation → Result<Verdict<Solutions>>`: nothing listed and no cases is `None` (`NotReal` when `not_real`, else `Exhausted`); an unsolved factor or `unlisted_non_real` is `Coverage::Some`; "can't solve exactly yet" and approximate numbers are can't tell. A case's answer is a `Verdict<Solutions>` too: a case is a question of its own |
| `SystemSolutions::NoSolution` | `Verdict::None(Proof::Contradiction)`, also inside `Cases` (main and each case are `Verdict<SystemSolutions>`); the refusals (not linear, approximate, too big, a leftover it can't state) are can't tell |
| top `Answer { Equation, System, Numeric }` | `Verdict<Solved>`, `Solved { Equation(Solutions), System(SystemSolutions), Numeric(NumericRoots) }`: the found value's shape |
| `NumericRoots` | the value of an approximate `Found` with `Coverage::Some` (a search never proves all); none found is can't tell ("no roots found in …, approximate", decision 4) |
| hessdet's `Verdict { Saddle, Min, Max, Fails }` | `Verdict<Extremum>`, `Extremum { Min, Max, Saddle }`; "test fails" is can't tell (outside the scope: no higher-order test). Exact where the signs were decided exactly, approximate where in floating point (`exact_points::sign` says which) |
| `ConstrainedVerdict { Max, Min, Neither, Fails }` | `Verdict<CurveExtremum>`, `CurveExtremum { Max, Min, Neither }`, the same way |
| `ExactCritical`, `ExactConstrained`, `ExactEquilibria` + `if let Ok` | `exact() → Result<Verdict<…>>`: found (points listed); `None(Proof::Exhausted(methods))` ("no critical points, exact (isolation)"); can't tell from `cas/stationary.rs`'s stops ("a curve of solutions", "too many points": too costly) |

`EquilibriumKind`'s `LinearCenter` and `Degenerate` already say "can't tell" with a reason
and aren't in O9a's list: left for a later step.

## O9f A: the held integral

`Expr::Integrate` keeps one meaning, "the user wrote an integral". Whether an exact value
was found is `definite`'s `Verdict<Expr>`, beside it: `work_out` puts the found value in
the user's integral's place, and otherwise keeps the user's integral, which is shown as
written and computed numerically when compiled (as today). The verdict's reason is there
for whatever shows it later; nothing prints it yet. An indefinite integral with no
antiderivative is not held: it is the verdict's message, as today.

## What the user sees

In O9a nothing changed: where a can't-tell was an error, it was still shown as that
error with the same words (the top `solve_in` turned a can't-tell of the exact methods
that no numeric search follows into `Err` with the detail, in one place, so the command
bar and the solve rows behaved as before); where it was an answer ("no roots found in …"),
it was still that answer. Since 2026-12-23 (the user's decision) a `solve` can't-tell is an
answer row too, its reason after "can't tell: "; `integrate`'s refusals are still errors.

## The answer's words in one home (stage 3)

`cas/solve.rs` and the app's `solved_math.rs` both write the solve answer's words
("no real solutions; in ℂ: ", "not solved exactly: ", "free", the cases' "; for a = 0: ").
mathcore gives the answer as a list of pieces, `Vec<Piece>` (`Words(String)`,
`Equals(name, Expr)`, `Value(Expr)`, `Comma`, `Space`), from one function per shape;
`Display` joins them as text, and the app sets each piece as math. The words live only in
mathcore.

## O9b: completeness, reported

`mathcore/tests/completeness.rs`: for each area (solve, systems, integrate, definite,
critical, constrained), a fixed seeded set of the property tests' kinds of question, and a
printed table: found (exact / approximate × all / some), none, can't tell by reason. It
fails only on a panic or a malformed verdict (a `Found` with nothing in it and coverage
`All`, a `CantTell` with no detail). Not a ratchet (the user, 2026-12-22).

## O9a as built (2026-12-22)

Built in four commits, as staged: the type with Risch and the integrals; the second
derivative tests and the exact points; solve (equations, systems, cases, numeric); the
words in one home with O9b. No printed answer changed: every regression line holds.

What differs from the design:
- **Integrals.** `antiderivative` still returns `Result<Integrated>` with the message the
  user sees ("… has no elementary antiderivative", or why it couldn't tell), made in that
  one place; `antiderivative_verdict` is the verdict beside it. There is no
  `integral_message`: `work_out` and `steps` already called `antiderivative`, so the
  message had one home.
- **Constructors.** `Verdict::approximate(v)` takes no coverage (it is `All`);
  `Verdict::found_as(v, exactness)` is for a classification whose signs were decided one
  way or the other; a `Coverage::Some` is built as a `Found` literal (numeric roots,
  `cas/solve.rs`'s `judge`).
- **Errors kept as errors.** In `cas/solve.rs` "numbers too big", the parameter refusals,
  a case that is an equation in the parameters and "too many special cases" stay
  `MathError`s: as can't tell they would send more equations to the numeric search, a
  visible change. A system's refusals are can't tell (nothing searches after them).
- **The numeric "no roots found in …"** is the one can't-tell that reaches a solve row
  (as words, as before); every other one of the exact methods becomes the error it was in
  `solve.rs`'s `as_before`.
- **The pieces** have two more than designed: `Zero(Expr)` (`factor = 0`, an unsolved
  factor) and `Whole(Expr)` (the families' whole number: ` {n in Z}` as text, `, n ∈ ℤ` as
  math). Text and math differed there already; `Whole` keeps both. The pieces are in
  `cas/words.rs` (which also holds `Display` for `Solutions` and `SystemSolutions`);
  `solved_pieces(&Verdict<Solved>)` in the top's `solve_call.rs` is what the app calls. The app's
  `solved_math.rs` (210 → 63 lines) only sets each piece; an answer of one piece of words
  (numeric roots, "none", why) is set as those words alone, as before.
- **Equilibria's "none"** is shown in the document as an empty exact list (the row's
  words, "no equilibria, exact", were already that), rebuilt from the proof's `Methods`.
- `display.rs`'s `Worked::Solved` holds a `Box<Verdict<Solved>>` (clippy's
  `large_enum_variant`: a found value now carries its coverage).

Found:
- `Display for Solutions` and the app disagreed when an answer had families, non-real
  roots and no plain roots: the text said "no real solutions; in ℂ: …" and dropped the
  families. The pieces follow the app (the families, then "; in ℂ also: …"). It is not
  reachable today (solve can't factor `sin(x)*(x^2 + 1)`), so no line changed.
- The search that found nothing was the only "can't tell" shown as an answer; a property
  (`numeric_roots_are_roots_in_range`) had read it as found with no roots, and now checks
  that it says "no roots found in" and is never "none".
- O9b's first table (organization.md, "O9b as built"): no method claims Undecidable or
  Unknown yet; every can't-tell is outside the scope, none too costly at these sizes.

Checked by `mathcore/tests/verdict.rs` (each producer's seams: Risch's none, a definite
integral never none, a contradiction, a nonlinear system's can't tell and its unchanged
error, numeric roots approximate and only some, none found not none, the pieces) and the
property `solve_pieces_are_the_printed_answer`.

## Integrals with no answer on their rows (round 26, as built)

`integrate(sin(t)/sqrt(t), t)` on a row, or as a definition's body, answers in the display
column instead of a ⚠: "e^u^2 has no elementary antiderivative" (none, proven) or "can't
tell: no antiderivative found for … (… undecided because …)". The parser still returns the
`MathError`; when a formula or definition row fails, `work_out::integral_refusal` works each
`integrate` call in it out again (at most 8) and, where its words are the error's, the line
reads `Item::Unanswered(Refusal)` (`Worked::Unanswered`). Actions still refuse such a line
(`Item::failure`); a drawing row (`plot y = integrate(…)`) and the lines under an unanswered
row are errors, since they ask for a value. A definition that is unanswered is still a broken
name to what uses it ("uses g, which has an error on line n"). The command bar's `show` still
prints the sentence as an error.
