# R3: typed results (O3 built)

Status: decided 2026-12-10, not built · Front: R (and S: next semester's courses) · Touches: mathcore (a `Type` for every value; operations as rules on shapes; parametric surfaces; shaped inputs), document (styles checked against types; `PlotKind` becomes a style; ODE systems as fields; the `types` setting), render (parametric surfaces, `contour bold`), typeset (types in math notation), app (the type caption under a row, the "+" menu writing defaults)
Dates: decided 2026-12-10 (the user, in menus and their own words, at the start of winter break)
Checked by: nothing yet (a design only).

Revision R's stage R3 (`the-model.md`), which builds O3 (`values.md`, decisions 1–19): a
value's type is a space → a space, a drawing is a value plus a style, the type decides
which styles fit. Step 9 built the values (vector fields, points, vectors, matrices) but
not the types: today every check asks what a name is on its own (`defs.shaped(..)`,
`defs.matrix(..)`, `defs.vectors().contains_key(..)` in `reading.rs`'s `draw` and
`read_indented`), each with its own message. R3 replaces those with one `Type` and one
table. Complex fields (ℂ, decisions 16–18) stay Step 8's: the type carries the field so
they slot in later.

## Decisions (2026-12-10, the user's)

1. **Built by the main session itself, not a parallel round.** In the user's words: "use
   an opus bot and do full O3 so that everything remains in context. I could see mistakes
   in this session really messing everything up further down the road." The main Opus
   session builds every stage below, in order, with no subagents.
2. **Full O3.** Types, styles by type, operations as rules on shapes, `PlotKind` becomes a
   style (`Gradient`, `Tangent`, `Hessdet` stop being kinds: operations whose results draw
   by type), parametric surfaces, shaped inputs.
3. **The rule: a line draws its value in its style, and nothing else.** The user: "I am
   worried about the mini scripting language in the editor becoming too opinionated (ex.
   tangent shows a patch, hessdet bolds the 0th contour). I'd like to strip some of this
   out while maintaining how readable it is and uses few lines." Anything more than value
   + style is a word or a guard you can see on the line. A default is fine when it is a
   neutral value a word overrides (`method rk4`, `density 10`); it is an opinion when the
   drawing adds something unseen or depends on something not on the line (the camera, a
   convention). To keep lines short, the "+" menu writes the defaults out when it makes a
   line (as `morph s` already defines `s`); a bare typed line still means the same. Every
   style is audited against this rule (stage R3d).
4. **A tangent is a whole plane.** `tangent(f, P)` is a function ℝ² → ℝ, drawn like any
   function: the whole plane in the box. Its default look comes from visible domain
   guards: the user, "it would be the whole plane but tangent(f, P) should by default put
   in some domain guards {a ≤ x ≤ b} or something like that." The line that makes a
   tangent writes the guards on it, around the point, so it still looks like today's
   patch and the guards can be edited or deleted. Dragging the point keeps the patch
   around it (guards in terms of a named point, `P.x - 1 ≤ x ≤ P.x + 1`, or rewritten
   with the point's text when it's a literal).
5. **Any contour can bold a level:** `contour bold 0` for every function. `hessdet` is the
   function D = f_xx·f_yy − f_xy², drawn as contours; the line the "+" menu writes is
   `hessdet bold 0`, so the bold level is on the line. A bare `hessdet` bolds nothing.
6. **Parametric surfaces ℝ² → ℝ³, in u and v:** `(cos(u)*sin(v), sin(u)*sin(v), cos(v))`,
   each of u and v from 0 to 2π unless `for u from a to b, v from c to d` says otherwise.
   A tuple in t alone stays a curve. A mesh over the uv square, shaded like surfaces.
7. **ODEs: one table for fields and systems** (O3 decision 5: a solution is a way to draw
   a field):
   - A vector field `F(x, y) = (…, …)` takes `from`, `slopes` and `particles` under it,
     as a prime-notation system does (gradient flow lines for `g = grad(f)` come free).
   - A system is typed and checked by the same table: `x' = y, y' = -x` is ℝ² → ℝ².
   - **Time is read from the text:** the variable on the right that is neither a state
     nor a constant (`y' = x - y` is in x; `y' = t*y` in t); none, t; two, a ⚠ naming
     them and asking to define the other as a constant. (Replaces "one equation is in x,
     a system in t", a convention one had to know.)
   - **`from (1, 0)` without a range is t from 0 to 10, forward**, the same for every
     system, never from the camera (today one equation runs across the view's x range).
     The "+" menu writes `for t from 0 to 10` (in the system's time variable).
   - **A system with time on the right is ℝ × ℝ² → ℝ²** (time kept apart from the state);
     a second-order equation shows its first-order system over (y, y′): ℝ² → ℝ², so a
     `from` tuple's order is on screen.
   - Kept as they are (already the rule): `phase` as a word per line, arrows' scaling with
     `normed`/`density`, particles' options.
8. **Types show under each typed row** (option C of the mockup,
   https://claude.ai/artifact/BAfxDNq3ryWbdGUzjHdt6E): a small caption line beneath the
   row's display, in a quiet grey, class notation: `f : ℝ² → ℝ`, `g : ℝ² → ℝ²`,
   `P ∈ ℝ²`, `A ∈ ℝ^(2×2)`, a system's `ℝ × ℝ² → ℝ²` (no name). Drawing lines show none.
   **`types on | off`** toggles it, on by default, saved in the file's settings section.
9. **Type errors name both types and what fits** (O3 decision 14): "contour draws a
   function ℝ² → ℝ; g is ℝ² → ℝ² (line 2). It draws as: arrows, from, slopes,
   particles". Only the dependents of a broken value get ⚠.

## Stages (each its own commit, every gate clean before the next)

- **R3a, the type.** mathcore: `Type { input, output }`, each side a `Space` (number set
  ℝ, later ℂ; shape scalar, vector n, matrix m×k; ℝ × ℝⁿ for time apart). Every resolved
  value has one (`Resolved` → one `ty()`; rows get theirs when read). Printed in math
  notation (typeset). Nothing visible changes. Property test: an operation's result type
  is its rule's.
- **R3b, operations as rules on shapes.** grad, div, curl, jacobian, dot, cross, norm,
  det, `A*B`, `A*v`, evaluating at a point, tangent, hessdet: one table of rules, one
  message form ("div needs a field ℝⁿ → ℝⁿ; f is ℝ² → ℝ"). Regression lines that change
  are edited on purpose, the reason in the commit.
- **R3c, styles by type.** document: one function checks a `Style` against a `Type`
  (default style first, O3 decision 12's table), replacing the scattered checks in `draw`
  and `read_indented`; decision 9's messages; `plot <name>` draws any value in its
  default style (`plot g` as arrows, `plot P + v`); `show curl(F)`.
- **R3d, `PlotKind` becomes a style, and the rule's audit.** Gradient, Tangent, Hessdet
  become operations; decisions 4 and 5 (tangent guards, `contour bold c`, `hessdet bold
  0`); every style listed with any hidden decision and its fix (recorded here). Old files
  keep opening: a line whose look would change converts once on load to the explicit form
  (as an old `lorenz` line did in 5e5); confirm with the user before building it.
- **R3e, ODEs** (decision 7). Systems as typed fields, time from the text, fields with
  `from`/`slopes`/`particles`, the fixed default range; the GPU flow tests
  (`--test flows -- --ignored`) after any change near `ode.rs`.
- **R3f, parametric surfaces** (decision 6); render's mesh over the uv square;
  screenshots.
- **R3g, shaped inputs** (O3 decision 7): R(θ) : ℝ → ℝ^(2×2) (evaluated to a matrix,
  `R(pi/4)*v`), f(A) for a matrix A, the top layer naming A's entries as scalars so
  `Expr` never sees a matrix. What ℝ → ℝ^(2×2) draws, if anything: ask.
- **R3h, types in the app** (decision 8): the caption line, `types on|off` (a `Command`,
  `HELP`, `RESERVED_NAMES`, the settings section, the round-trip properties);
  screenshots, looked at.

After R3, the same session: **the known small bugs, by their root causes, not patched**
(the user: "work on finding the root of these problems instead of a quick patch"):
`c^(1/4)` left unreduced by C4d's isolation (`a*x^4 - 16*a = 0` gives `16^0.25`);
`sec(pi*s) {s in Z}` read back without its guard (`canon_reads_back_as_itself`);
`taylor` printing `+ -sin(1)/2*(x - 1)^2`; the ℂ pair missing (no note) from
`eigen([[0,0,2],[1,0,0],[0,1,0]])` and `solve(x^3 = 2)`. Each: find why, say it, fix
there, a test for the cause (not only the case).
