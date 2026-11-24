# Track O: organization and foundations

Status: O1 built; O2–O5 open · Front: O · Touches: docs, Cargo workspace, tests
Dates: recorded 2026-11-24; O1 built 2026-11-24

Moved from ROADMAP.md word for word; "O1 as built" added after.

## Track O: organization and foundations (recorded 2026-11-24)

From the "fronts" discussion of 2026-11-24: the architecture scales (crates pointing down,
closed enums matched exhaustively, pure functions, determinism lints); what strains first is
how the project is organized. Five items, in the user's order:

- [x] **O1: the docs are a map, not a log.** ROADMAP.md (~2,800 lines) mixes plan, design
  write-ups, "as built" notes and history, and "Start here" has become a changelog. Split:
  a short ROADMAP (one entry per front: status, next, the crates it touches); finished and
  decided designs move to `docs/design/`, one file per design; history to its own file.
  Moving text only, no rewording. The structure is drafted in the O1 discussion.
- [ ] **O2: split `mathcore` by kind of work.** Its 28 flat modules hold three things: the
  language (tokenizer, parser, expr, number, rational), exact symbolic work (canon,
  simplify, poly, factor, apart, linear, meaning) and numeric work (compile, sampling,
  grid, contours, quadrature, special, …). Crates `lang` ← `cas`, `lang` ← `numeric` make
  each front's territory visible and let the compiler enforce "the CAS never touches
  floats". One mechanical step, no behavior change; best done while it's ~7,500 lines.
- [ ] **O3: design "what is a value?" before Steps 5 and 9.** Vectors, matrices, complex
  numbers and ODE systems all ask whether a result is a scalar `Expr` or a value with a
  shape (n, m) (Revision R). Write the R3 / Step 9 design first, even if it's built later;
  Step 5's ODE systems (vector fields, shape (n, n)) are then designed in its vocabulary.
- [ ] **O4: a design record for numbers.** Whether i128 stays or bigints come later only
  matters if it stays swappable: `Rational`'s internals private behind its `checked_*`
  API. Write that down, with the three open i128 limits (stack margin C2c′, gcd C2d,
  solver C2e).
- [ ] **O5: tiered tests.** Fast tier on every change (target under a minute); the 200k
  property runs and stress tests when a step finishes.

How the fronts run together: parallel in planning, serial in shared changes. Only one front
at a time changes `Expr`, `Number` or the file format. Known collisions: `solve` (Track C's
exact solving vs Step 7's numeric roots; critical points need it) and Step 8 (complex) vs
exact `Number` (Step 8's design predates C1 and needs a second look).

**O1 as built** (2026-11-24). The user chose topic names over step ids, moving text word
for word, and Todos.md kept as the checklist (its "Next" paragraph dropped). ROADMAP.md went
from 2,808 lines to ~110: "Start here", one entry per front (O, C, R, M, S, F, U),
collisions, how sessions go, and Steps 5, 7 and 9 (not yet designed, kept as they were).
Every other line moved to `docs/` unchanged, under a header (status, front, crates, dates);
a script checked each file against its source line ranges byte for byte. Two places were
reordered, not reworded: the old "Start here" went to the top of `docs/history.md`, and the
C2 material that sat after the C2c′ design (decisions 1–12, C2d and C2e as built) moved into
`cas/c2-polynomials.md`, leaving `cas/domain.md` as C2c′ alone. Code comments, CLAUDE.md and
Todos.md now point at the docs files instead of ROADMAP sections.
