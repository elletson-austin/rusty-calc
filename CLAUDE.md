# rusty-calc

The Calcutorium, rewritten in Rust (eframe + wgpu). A personal math workbench that grows with
a math degree. The Python version in `../the-calcutorium` was frozen on 2026-11-21: this is
the only version that changes now. Its DESIGN.md still explains the vision and principles, and
they all carry over. **ROADMAP.md is the map**: its "Start here" says what's next, and it has
one entry per front (status, next, the crates it touches). It only says what's current.
Designs, decisions and "as built" notes live in **`docs/design/`**, one file per topic
(indexed in `docs/design/README.md`); read the design file of the area you're working in.
History is `docs/history.md`. **Todos.md** is the feature checklist.

When a step finishes, record it in its design file (an "as built" note: what differs from
the design, and what was found) and change its line in ROADMAP.md to done. Keep
ROADMAP.md's "Start here" short: what's next on each front and only the most recent step;
it grew back into a changelog twice, and the old versions are in `docs/history.md`.
`document/tests/doc_budget.rs` caps this file, its architecture block and "Start here"
(O8a): over budget, move text out; raising a budget is the user's call. A new design is
a new file in `docs/design/` with the same header as the others, plus a line in its README.

## Commands

- Fast test tier, on every change (~15 s warm): `cargo test`. It skips the stress tests.
- Full test tier, when a step finishes (~2 min): `cargo test --workspace --all-features`
  (adds every `tests/stress.rs`; debug on purpose, since the 1 MB stack limit is about
  debug builds), then `PROPTEST_CASES=20000 cargo test --release --test properties`.
- Lint (must be clean): `cargo clippy --all-targets --all-features -- -D warnings`
  (`--all-features` so the stress files are linted too)
- Format: `cargo fmt`
- One test file: `cargo test -p mathcore --test calculus`
- Run the app: `cargo run -p rusty-calc`
- GPU screenshot tests (render, check pixels at 1× and 1.5×, save PNGs to
  `crates/app/tests/output/`): `cargo test -p rusty-calc --test screens -- --ignored`
  (about a minute: they run one at a time, because DX12 crashes when several tests create
  GPU devices at once). `cargo test` skips them (they need a GPU). Run them after any change to `render`, the
  viewport or the UI, and look at the images: the UI tests check behavior, not layout (a
  layout bug once passed every test).
- GPU compute tests (front G: the GPU's stepping against mathcore's `step_all`):
  `cargo test -p rusty-calc --test flows -- --ignored`. Run them after any change to
  `viewport/flow.wgsl`, `numeric/ode.rs`'s methods or `numeric/wgsl.rs`. A running flow
  repaints every frame, so a GPU UI test pauses it before `Harness::run` (screens.rs,
  `toggle_particles`, `play`). Those tests, like the screenshot tests, run on a software
  rasterizer (egui_kittest's default); timings come from
  `cargo test -p rusty-calc --test perf -- --ignored --nocapture --test-threads=1`, which
  asks for the GPU the app gets (`WGPU_POWER_PREF=low` for the integrated one).

"Done" means all three are clean: `cargo fmt`, clippy with `-D warnings`, `cargo test`, plus
the screenshot tests when the change touches drawing or the UI. When a step finishes, the
full test tier too. A new stress test goes in its crate's `tests/stress.rs`, which only the
full tier runs (organization.md, "O5 as built").

## Architecture (crates; dependencies only point down)

```
rusty-calc  (binary)  eframe app: the editor (one row per line; keys   [done]
                      in editor_keys.rs, colors in syntax.rs, both pure;
                      fonts.rs), the Interactive panel, the View tab,
                      command bar with the log under it, and the viewport
                      (viewport/gpu.rs is the only GPU code). File menu,
                      save/open prompts. files.rs is the only disk access:
                      the one place that opts out of the determinism bans.
typeset               Math, Syntax/Expr → Math, layout by Metrics; pure [done]
render                meshes + labels (inside the 3D box), legend       [done]
                      (values at the cursor), cameras (one per view mode,
                      framed on the box), navigate (input → camera), frame
                      (document + camera → draw items), picking (cursor →
                      ray, dot, where a drag goes), flow (document → the
                      GPU's particle flows); meshes/fields.rs is the one
                      arrow code (gradients, ODEs, vector fields). Pure;
                      no wgpu dependency (glam, bytemuck only).
document              Document (one immutable value: the editor's       [done]
                      lines, and their reading: reading.rs turns lines
                      into definitions, plots and errors, purely),
                      pure actions (incl. moving points),
                      commands (text → Command → action, and back),
                      Session (undo, gestures, log),
                      script (Document ↔ .calc text; pure).
mathcore              Pure math, the heart of the program: where the  [done]
                      math the user needs gets done. One crate, its
                      concerns in folders (organization.md, O6), each
                      using only those below it (tests/layers.rs):
                      the top (work_out, definitions, equation,
                      parametric, restrict, tangent, hessdet, meaning,
                      taylor, vector, field_ops (9b), critical,
                      solve, sampling) ← numeric/ ←
                      cas/ ← lang/ ← exact/. vector.rs: a vector
                      field, a shaped definition above Expr (9a);
                      `F(…).x` is rewritten by lang/components.rs.
                      Parse in two passes (lang/parser.rs reads
                      text into Syntax, what was written;
                      work_out.rs gives it its meaning, an Expr:
                      definitions inlined, expand/factor/apart/
                      approx/tangent/hessdet/taylor worked out),
                      Expr::Sum and Expr::Piecewise (Step 7), diff,
                      compile, sample,
                      contours, parametric curves and points, special
                      functions, derivatives at points by dual
                      numbers (numeric/dual.rs, eval_jvp; the rules
                      from diff), tangents (linearize), meaning (when
                      two plot texts are the same plot), numbers
                      (Number: exact Rational or approximate f64;
                      pi, e and i are Expr::Const symbols; Canon
                      has i² = −1 and exact a + b·i (C4b);
                      `{n in Z}` guards make n whole for
                      Canon: (−1)ⁿ, trig at r + π·n (C4c); the
                      real compiler refuses i; Track C;
                      exact/ holds Integer, Rational and ModP (mod a
                      prime), and Field (I3b), the only
                      code that knows what's inside: an i64, or
                      limbs up to MAX_BITS = 32768 bits, I3a),
                      canonical forms (Canon: like terms collected,
                      kept in print order; expand multiplies out,
                      bounded by terms and work), simplify (into Canon and
                      back; what cancelled becomes guards, x ≠ 0;
                      common polynomial factors cancel by gcd; the
                      expanded form when strictly smaller),
                      the domain in the tree (Expr::Guarded: a value
                      and its Conditions, `x {x ≠ 0}`, lifted to the
                      top when parsed; compiles to NaN where one
                      fails; expand, factor and diff return what
                      cancelled as conditions; the same braces as a
                      drawing line's restriction), polynomials (Poly:
                      one atom, dense, Poly<K> over any Field, Poly
                      alone Poly<Rational> (I3b); div_rem,
                      gcd modulo primes, square-free, subresultants
                      and resultants (work-bounded); None on
                      overflow), factor (over the rationals: common
                      factor, rational roots, homogeneous in two
                      atoms; worked out while parsing, like expand),
                      apart (partial fractions by an exact linear
                      system: linear.rs, solve_linear, modulo primes
                      first, then Gauss–Jordan over Rational),
                      modular.rs (primes, residues, Chinese
                      remainders, rational reconstruction: the
                      numbers on the way stay the answer's size),
                      mpoly.rs (polynomials in several variables,
                      their gcd by Brown's modular algorithm: what
                      the Risch tower's gcd runs on, its symbols
                      being independent),
                      integrate.rs (C3: antiderivatives by SIN's
                      methods, table, u-substitution, parts,
                      partial fractions; exact definite integrals
                      where f and the answer are defined everywhere;
                      worked out while parsing), solve.rs (C4: exact
                      roots, a command's printed answer, not an Expr;
                      then numeric/find_roots.rs in a range, 7c;
                      polynomials factored first, rational roots and
                      quadratic factors by Kronecker, then the
                      formula; Canon makes √q exact, √8 = 2√2;
                      non-real roots listed after the real ones, C4b;
                      isolate.rs, C4d: x once, undone step by step,
                      trig giving families {n in Z}; system.rs, C4e:
                      linear systems by solve_linear),
                      risch/ (I3: the Risch algorithm; rational.rs
                      the rational case, I3c1: Hermite, Lazard–
                      Rioboo–Trager, ln and atan; its fields: a
                      tower's numbers, Tower (I3d; level 1 is
                      ℚ(t)), and K(√w), Surd; the integrator's
                      last method; for roots of degree 3 or more,
                      Expr::RootSum, `rootsum(p, z, f)`, I3c2, Σ f
                      over the roots of p, evaluated in numeric/
                      root_sum.rs by numeric roots, continuous on ℝ;
                      the tower, I3d: levels.rs, what each level
                      adds (x, ln, exp, atan) and D; structure.rs,
                      whether a new one is new (the structure
                      theorems), and every rational relation
                      among tower numbers; convert.rs, Expr ↔
                      tower, and why an integrand is undecided, for
                      the "not found" message; hermite.rs, Hermite
                      reduction for any field and derivation (I3c's
                      and I3e's), and its split in a tower (an exp's
                      special part, powers of t, taken out first);
                      log_part.rs, the residue criterion and the
                      log part, shared by both cases below;
                      primitive.rs, I3e: any tower of ln and atan
                      decided, level by level, the residue
                      criterion and polynomial reduction, so "none"
                      is a proof; parametric.rs, I3e2: the
                      parametric problem Σ cᵢfᵢ = Db, limited
                      integration in any tower, exp levels too;
                      exponential.rs, I3f: exps in any tower
                      decided, each power of the Laurent
                      polynomial by rde.rs, the (parametric) Risch
                      differential equation Dy + f·y = Σ cᵢgᵢ over
                      a tower; logderivative.rs, which sums can be
                      Dz/z, for rde.rs's degree bounds;
                      mod.rs's `decide`, what the integrator calls
                      after SIN; tested in src/risch_checks.rs,
                      at the top since it parses and evaluates).
                      No dependencies.
```

## Rules

- **mathcore is pure.** Same input → same output. No state, no I/O, no UI or GPU types.
  Every input is an explicit parameter (`diff(expr, var)`, never guess the variable).
  Functions take `&Expr` and return new trees.
- **Nothing that can't be replicated.** The same inputs always give the same outputs: no clock,
  environment, files, stdin/stdout, threads, printing, or `HashMap`/`HashSet` (their order is
  random per run; use `BTreeMap`/`BTreeSet`). Randomness is passed in as a seed. `clippy.toml`
  bans these workspace-wide at deny level. Only the app may opt out: `#[allow(...)]` on the
  single function that needs it, with a comment saying why (file I/O lives in
  `crates/app/src/files.rs`). Clippy can't see inside dependencies, so a new dependency in a
  core crate needs the same check by hand: ask before adding one.
- **Everything that recurses or loops over user input is bounded.** Trees are at most
  `MAX_DEPTH` deep (every operation must fit a 1 MB stack, even in a debug build), loops over
  values have a fixed maximum count, and expensive work has a cost limit. Hostile inputs go in
  `tests/stress.rs` (mathcore, document, render; full tier only), which run on a 1 MB
  stack with a timeout.
- **Pure functions are `#[must_use]`.** Ignoring a result is a bug; clippy's
  `must_use_candidate` and `return_self_not_must_use` (workspace lints) enforce it in
  mathcore, render and document; the app opts out. A deliberate drop is `let _ =` with a
  comment (O8e).
- **Bad user input is a `MathError`, never a panic.** Panics (`expect`, `assert!`,
  `unreachable!`) are only for bugs in our own code, with a message saying which invariant broke.
- **Make bad states unrepresentable.** Prefer an enum variant over a string or a runtime
  check (`Expr::Integrate { var: String, .. }`, not a call with an arbitrary 2nd argument).
  Match exhaustively on our own enums: no `_ =>` arm that would hide a newly added variant.
- **One home per helper.** Before writing a helper (a gcd, a bound, a conversion), search
  for an existing one; if it's private where it lives, make it shared there instead of
  copying it. Integer arithmetic lives in `Integer`, fraction arithmetic in `Rational`,
  arithmetic modulo a prime in `ModP` (I3b)
  (both in `mathcore/src/exact/`; `docs/design/numbers.md`: four copies of gcd had grown,
  one per CAS step). Outside `exact/`, no code does arithmetic on the parts of numbers
  (since I3a they're limbs; trial division loops over `u64`s with
  `Integer::magnitude_rem`, bounded by `Integer::trial_limit`). A bound on work over
  exact numbers counts their size (`Poly::size`, `Poly::work`): with bigints nothing
  overflows early to stop it (`cas/i3-risch.md`, "I3a as built").
- **The math stays in mathcore; its concerns stay separate.** The parser and all symbolic
  work belong in `mathcore`, not in crates of their own (the user's call, O6). Inside it,
  a module goes in the folder of its concern, and a folder uses only itself and those
  below it: `exact/` ← `lang/` ← `cas/` ← `numeric/` ← the top. The CAS never uses
  `numeric/`. `tests/layers.rs` checks this.
- **Keep it easy to picture.** Plain owned data and `Clone`. No `Rc`/`RefCell`, no lifetimes
  on public structs, no trait objects or generics unless a second real use exists. If a
  design needs them, stop and ask.
- **Actions are pure; `Session` is the only mutable state.** An action is
  `fn(&Document, args) -> Outcome`. Buttons and typed commands both go through
  `session.apply(|doc| actions::…)`: never put action logic in a widget or in `commands.rs`.
- **The document is a value.** `Document`'s methods return a new document; plots are identified
  by `ObjectId`, never by position or by reference.
- **No `unsafe`** (forbidden in the workspace lints).
- **Tests first for math.** Any change to `mathcore` or `render` gets a
  test. New invariants get a property test in `crates/mathcore/tests/properties.rs`.
- **The parity tests guard the behavior ported from Python.** New features don't need to
  match anything, but changing something the parity tests cover (a message, a derivative, a
  mesh decision) needs a `KNOWN_DIFFERENCES` entry and a line in
  `docs/python-differences.md`, like before the freeze.
- Edit files with the Edit/Write tools, not PowerShell string replacement (it corrupts UTF-8
  like `×` and `→`).

## Adding things

- **Operations and plotting are separate** (`docs/design/the-model.md`, decided 2026-11-21): an
  operation (gradient, tangent plane, Hessian, …) applies to a function and gives a typed
  result (a function, vector field, point or number); plotting shows a result by its type
  (a function as a graph or contours, a vector field as arrows). Functions are defined once.
  Stage R1 is done: a new way to draw a function is a subplot style, an indented line
  under a formula row, offered by the row's "+" (`actions::Subplot`); `hessdet` (M5) is
  the model: an operation in mathcore, written out while parsing as a function
  (`hessdet(f, x, y)`), plus a plot kind holding its own data, like a tangent.

- New one-argument math function: a `Func` variant in `lang/expr.rs`, plus its entry in
  `Func::ALL` and `name()`. The compiler then points at the two other places to update:
  `derivative_of` in `cas/calculus.rs` and `apply` in `numeric/compile.rs`. Add a finite-difference
  case to `derivatives_match_finite_differences`. Dual numbers (`numeric/dual.rs`) take its
  derivative from `derivative_of` by themselves: the rule has one home (derivatives.md, D1).
  The compiler also points at `exact_value` in `cas/canon.rs` (its value at 0, if exact);
  if it has a textbook antiderivative, add it to `call_table` in `cas/integrate.rs` (C3).
- New two-argument math function: a `Func2` variant (in `Func2::ALL` and `name()`); the
  compiler points at `derivative`, `cas/canon.rs` (an atom unless it's defined everywhere),
  the evaluator's `apply2`, `node_cost` (both `numeric/compile.rs`) and `by_diff` and
  `apply2` in `numeric/dual.rs` (its dual rule: `diff`'s partials, or written there if
  `diff` refuses it, like `min`) (measure it against `sin` in a debug
  build; give it its own cost if it's far slower, like `POLYGAMMA_COST`). Its derivative
  goes in its own function, reached from `two_argument_rule` (`diff_beta`,
  `diff_bessel_j`). `derivative` itself only dispatches: in a debug build a frame holds
  every temporary of its function, and one `match` doing everything once took ~9 KB per
  level, ~900 KB of the 1 MB stack for `hessdet` (derivatives.md, "derivative's stack").
  Keep new work out of the recursive frames; `tests/stress.rs` holds `hessdet` and parsing
  of the deepest expressions to half the stack. A node with a heavy frame on a recursive
  path counts extra levels in `depth()`, as `Sum` and `Piecewise` count 3 (Step 7).
  Add it to the function list in `HELP` (`document/src/commands.rs`).
- Parity with the Python version: `tests/parity.rs` in document, mathcore and render. When
  behavior changes on purpose, add the case to the test's `KNOWN_DIFFERENCES` and explain it in
  `docs/python-differences.md`; to add cases, edit the fixture and rerun the Python script next to it.
- New command: a `Command` variant in `crates/document/src/commands.rs`. The compiler points at
  `Display` (printing it back) and `run_command` (calling a pure action in `actions.rs`);
  reading it in `parse` is up to you, and `command()` in `tests/parse.rs` checks the two agree,
  so add the variant there. Add it to `HELP` and `RESERVED_NAMES` (a test checks they match).
- New state in the document: a file is the editor's lines (written as they are, plus a
  line's style as trailing words) and then a settings section of commands (sliders, the
  view). A new kind of line is saved by its text already; new style on a line needs a
  trailing word in `script::to_script` and `line_from`; a new setting needs a command that
  `to_script` writes after the settings marker and `load_script` accepts there. Cover it in
  the round-trip properties in `crates/document/tests/script.rs` (`command()` for typed
  commands, `PIECES` for editor lines).
