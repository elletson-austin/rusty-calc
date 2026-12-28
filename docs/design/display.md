# The display column: lines typeset as written by hand

Status: decided; nothing built · Front: U · Touches: a new pure crate `typeset` (a display tree, built from mathcore's `Syntax` and `Expr`, laid out into boxes), document (what each row displays: the line as written, its result, the types of its names), app (the column beside the rows, painting the boxes; a bundled math font; syntax coloring; readable messages), mathcore (`nabla`, `vec`, `ihat`/`jhat`/`khat`; later `[[…]]` matrices)
Dates: discussed and decided 2026-12-04 (two rounds of menus and a mockup canvas)
Mockups: https://claude.ai/artifact/8CK7kNTd2dVvcfYwtq38Ls (1 · under each row, 2 · a column beside, 3 · notation)

The editor stays plain one-line text, typed on a keyboard with no markup. Beside each row,
a display column shows what the line means as it would be written by hand: the
definition, the function, and for a line that is worked out, its result. The text stays
the source of truth; the display is only drawn from it.

## Decisions (2026-12-04, the user's)

1. **A column beside the rows** (mockup 2), each display level with its row. (Offered: under
   each row, mockup 1; only the focused row.) The editor panel widens to hold it.
2. **Rows stay one plain line; no Desmos-style editor.** Typeset math appears only in the
   display column, never in the row being typed. (Offered: rows typeset when not focused.)
3. **Symbols are typed as names, never with a backslash, and shown, not stored.** The text
   and files hold `theta`, `nabla f`, `div(F)`; the column shows θ, ∇f, ∇·F⃗. Greek names
   stay ordinary names (`theta = 2` is a slider shown as θ = 2); `nabla` is reserved.
   Operations are words that display as their notation: `div(F)` → ∇·F⃗, `curl(F)` →
   ∇×F⃗, `grad(f)` → ∇f, `dot(F, G)` → F⃗·G⃗, `cross(F, G)` → F⃗×G⃗, `norm(F)` → ‖F⃗‖
   (`field-operations.md`, decision 3 revised to match). (Offered: LaTeX backslash names;
   symbols replaced in the text as typed; LaTeX structure `\frac{a}{b}`.)
4. **Written form, then result.** A line with an operation shows what was asked, then
   `=` and what it was worked out to: `y = taylor(e^x, x, 0, 3)` → y = T₃[eˣ](0) =
   1 + x + x²/2 + x³/6; `G = curl(F)` → G⃗ = ∇×F⃗ = (0, 0, 2). A plain line shows just
   itself. (Offered: the result only; as written only.)
5. **A vector gets an arrow, from its type (A1).** Anything whose type is a vector (a 9a
   field, a vector value) is drawn F⃗ wherever it appears; nobody marks it. (Offered:
   bold, Stewart's print, A2.)
6. **Marks you can ask for (B2):** `vec(p)` draws an arrow over anything (display only:
   `vec(p)` means p); `ihat`, `jhat`, `khat` are the unit vectors, shown î, ĵ, k̂ (plain
   `i` stays √−1). (Offered: names only, B1.)
7. **Matrices in either spelling (C1 and C2, the user's follow-up):** lists of rows,
   `A = [[1, 2], [3, 4]]`, and MATLAB's `A = [1, 2; 3, 4]`; a column vector
   `[[1], [2], [3]]` or `[1; 2; 3]`; shown as the same bracketed grid. Told apart by the
   first thing inside `[`: another `[` is the nested form, else `;` ends a row; `[1, 2, 3]`
   is a row in both. Mixing them (`[[1, 2]; [3, 4]]`) is an error naming both forms. The
   text keeps what was typed; what the program writes (results, `show`) uses `[[…]]`.
   Neither `[` nor `;` means anything yet, so the grammar is free. Built with Step 9's
   matrices; decided now so the notation is one. **Square brackets are never an
   interval** (the user's, 2026-12-04): `[0, 5]` is always a 1×2 matrix; ranges are
   written as comparisons (`{0 <= x <= 5}`, as guards read them) or as separate bounds
   (`solve(…, x, -5, 5)`).
8. **A vector value is shown as a column (D2); points stay tuples.** `show F(1, 2, 3)` →
   F⃗(1, 2, 3) = a column of −2, 1, 0.9. (Offered: a tuple like a point, D1.)

Also chosen for this round (the first menu): a bundled math font, syntax coloring in the
rows, and readable messages. Turned down for now: preferences, recent files, export,
autocomplete, a help panel, examples, and viewport changes.

## The design (to refine when building)

- **The `typeset` crate (pure; the user's choice of home).** Depends on mathcore only;
  only the app depends on it. Three parts:
  - *A display tree*, `Math`: rows of atoms (identifier italic or upright, number,
    operator, symbol), fraction, super/subscript, root, big operator with limits (Σ, ∏),
    cases (piecewise), matrix, accent (arrow, hat), fences (parentheses, ‖ ‖). Plain
    owned data, like `Expr`.
  - *From the line*: `Syntax` (what was written, lang/parser.rs's first pass) → `Math`,
    so `sum(1/n^2, n, 1, x)` becomes Σ with its limits and `a/b` a stacked fraction;
    `Expr` → `Math` for results. Names' types (which are vectors) come in as an explicit
    argument, never looked up.
  - *Layout*: `Math` + font size → positioned glyphs and rules (fraction bars, radicals,
    brackets), in points. Glyph sizes come from the font the app bundles; layout takes
    them as an argument (tests give fixed metrics), so it stays pure and is tested
    without a GPU: boxes don't overlap, baselines line up, a fraction's bar spans its
    wider part.
  - Bounded like everything else: depth by `MAX_DEPTH`, size by a cap on atoms; past it
    the display says "too big to show" and the row still works.
- **The document's part.** For each row, a `Display`: the written form, the worked-out
  result if any, and the vector names in scope. Pure, from the reading the document
  already does. Rows that don't display (blank, comments, errors) say so: an error's row
  shows its message in the column instead.
- **The app's part.** The column right of the rows, each display level with its row
  (a tall display, Σ or a matrix, makes its row taller); paints `typeset`'s boxes with
  egui; clicking a display puts the cursor in its row.
- **A bundled math font.** STIX Two Math (SIL Open Font License), embedded as egui's
  fallback and used by the column, so ℝ, ∇, ⚠, ‖, î show everywhere (`values.md`,
  decision 15). Nothing to download at run time.
- **Syntax coloring in the rows.** Numbers, known functions, the user's names, keywords
  (`plot`, `from`, `nabla`), and brackets matched by depth; the span of a parse error
  underlined at the error's position (MathError already carries one). Colors from one
  table in the app.
- **Readable messages.** The small gray, red and yellow lines under rows become legible:
  body-size text, an icon (⚠, ⓘ), long ones cut to one line with a click to see all.
  Where the column shows a row's error, the line under it isn't repeated.

## Order and collisions

The `typeset` crate (tree, conversions, layout) stands alone: it can be built beside
anything. The column needs it and the document's `Display`; the font, coloring and
messages touch only the app and can go beside both. Symbols by name (`nabla`, `vec`,
`ihat`) touch the tokenizer, so they go with 9b (round 6), not alongside it.

## Later

Matrices themselves (Step 9); bold as a setting; typeset hover readouts and plot labels;
copying a display as LaTeX.

## As built: the `typeset` crate (round 7, step A)

Built as designed, `crates/typeset` (mathcore only, no other dependency). Files: `math.rs`
(`Math`, the caps), `build.rs` (precedence, parentheses, names, numbers, infix forms),
`calls.rs` (calls shown as their notation), `from_syntax.rs`, `from_expr.rs`, `layout.rs`.

- **API.** `from_syntax(&Syntax, &BTreeSet<String> vectors) -> Math`, `from_expr(&Expr,
  vectors) -> Math`, `layout(&Math, size_pt, &Metrics) -> Layout`. `Math::tuple` (points) and
  `Math::column` (a vector's value) build decision 8's forms. mathcore exports `Syntax`,
  `SyntaxCondition` and `read_syntax` (the parser's `read`, now `pub`).
- **Metrics** is a struct holding one function pointer, `fn(char, Face) -> GlyphSize`
  (advance, ascent, descent in ems); `Metrics::FIXED` is the tests'. Layout adds the TeX-like
  constants (axis 0.25 em, rule 0.05 em, scripts 0.7, never below 0.45 of the asked size).
- **Layout** gives `Glyph`s (baseline y, size), `Rule`s (fraction bars, radical tops) and
  `Stroke`s (a radical's slants); y grows down from the top, `Layout::ascent` is the baseline.
  Brackets, braces and big operators are one glyph drawn larger (the font needs ( ) [ ] | ‖ {
  Σ ∏ ∫ → ˆ; no assembled-from-pieces stretching).
- **Added to the design:** `BigOpKind::Integral` (limits at the side), so `integrate` shows ∫;
  `Math::Space`; `diff(f, x)` shows d/dx f, `diff(f)` f′; `exp(x)` is eˣ; `asin` is arcsin;
  `a + -b` shows a − b; `1/3` is a stacked fraction, `1e20` is 1×10²⁰.
- **Caps.** `MAX_MATH_DEPTH` = 3·`MAX_DEPTH`, `MAX_ATOMS` = 5000; past them `Math::TooBig`
  (a display built by hand past them lays out as the words "too big to show").
- **Not here.** `nabla f` is rewritten to `grad(fᵛ)` by the document's pre-pass before reading,
  so typeset sees `grad`; it strips the `ᵛ` mark from names. Parentheses aren't in `Syntax`:
  they are put back where precedence needs them. `vec(p)`, `ihat`, `jhat`, `khat` are shown
  by typeset already; the tokenizer reads them in step 2.

### As built: `vec`, `ihat`, `jhat`, `khat` (round 7, step A2)

`vec` is in the tokenizer's CALCULUS names (so a built-in name, not definable); `work_out`
turns `vec(p)` into p (one argument, else the usual count error). `ihat`, `jhat`, `khat` are
`mathcore::UNIT_VECTORS`: the tokenizer reads each as one name (so it isn't i·h·a·t), and
`definitions::check_name` refuses them. As a value they are not yet anything: using one in a
formula is an error saying it is a unit vector, a mark for the display, and a vector is written
(x, y, z); they can't be added or scaled until vectors can be. Plain `i` is unchanged. In
`HELP` as a line under `norm(F)`; `RESERVED_NAMES` is for command words, so unchanged.
Tests: `crates/mathcore/tests/display_marks.rs`, `tests/display.rs` in typeset.

## Step C as built: the display column (round 8)

The document's part and the app's part, built as designed. What differs, and what was found:

- **`document::display`** (`document/src/display.rs`; `Document::display_of(id)`, computed
  once per document value on first use, a `OnceLock` beside the reading). `Display` is an enum:
  `Nothing` (blank, comment, an indented line: its row shows the formula), `Error(message)`,
  `Shown(Shown { written: Vec<Written>, result: Option<Worked>, vectors })`. `written` is the
  line's sides between `=` signs (`a = 2` has two; split at the top-level `=` only, not in
  brackets or braces, not `<=`); each side is `Written::Formula(Syntax)`, `Tuple(Vec<Syntax>)`
  (a point, a curve, a field's components) or `Text(String)` (what the reader refuses; in
  practice rare, `y'` reads as a name). A definition's left side is built by hand
  (`Name` / `UserCall`), not read. A shorthand row shows its formula, not the word `plot`,
  with its restriction on the last side. `result` is there when the last side calls an
  operation worked out while parsing (`approx expand factor apart taylor tangent hessdet diff
  integrate`): the `Expr` from `parse_with`; for a field made by an operation
  (`G(x, y, z) = curl(F)`) a `Worked::Tuple` of its components, each got as `G(x, y, z).x`.
  No result for a function definition with an operation (its parameters aren't known to
  `parse_with`). `vectors` is every vector field's name. No typeset types in the document:
  the app turns a `Shown` into `Math` (`app/src/display_math.rs`, pure, tested).
- **Reading for display without mathcore's pre-pass.** mathcore rewrites `nabla f`, `|F|` and
  a function name used as a value (`div(F)`) before reading, privately (`rewrite_fields`).
  The document does what the display needs by name: `nabla f` → `grad(f)`, and a defined
  function not followed by `(` gets the `ᵛ` mark (the char is copied, as a constant in
  `display.rs`) and is read as a name. Since round 8 the display reads through the
  exported `rewrite_fields`, so `|F|` for a field is `norm(F)` and shows ‖F⃗‖ (tested in
  `tests/display.rs`; `|x|` stays bars); nothing more was needed in `display.rs`.
- **The painter** (`app/src/typeset_paint.rs`) is the one place a `typeset::Layout` is measured
  and drawn. `Typeface::math()` (STIX Two Math; italic letters are its math-italic code
  points, `𝑥`) and `Typeface::mono()` (JetBrains Mono and its italic, for the legend).
  `Metrics` is filled from the bundled fonts' own tables with `ttf-parser` (a new app
  dependency, already in the build through egui): a glyph's advance, and its ascent and
  descent from its bounding box. Drawing is one galley per glyph at its baseline (egui's
  `Glyph::pos.y` is the baseline), rules as rectangles, strokes as lines.
- **The column** (`app/src/display_column.rs`, in `editor.rs`): half the editor's width
  (140 to 600 points), right of the text box and the "+". A cell is as tall as its display, so
  the row grows (the row's other parts center in it). A display wider than its cell is set
  smaller, down to 10 points, then clipped. A row with no display (blank, comment, indented)
  keeps the full-width text box. An error shows in the cell (the same message widget, red)
  and is not repeated under the row; warnings and notes still are. Clicking a display puts
  the cursor at the end of its row's text. A past-the-caps display lays out as "too big to
  show". The sidebar's default width went from 380 to 700 (range up to 1400).
- **Found, and fixed.** `taylor`'s result printed `0.5x²` beside `1/6 x³`. The
  coefficients were exact all along; only the printing of an exact ½ as a factor was a
  decimal. `taylor.rs` now writes an exact fraction as `x^2/2` (analysis.md, 7b).
- Tests: `document/tests/display.rs`, unit tests in `display_math.rs` and `typeset_paint.rs`,
  `ui.rs` (click a display; an error shown once), `screens.rs`
  (`the_display_column_shows_each_row_as_written_by_hand`, images `display_column_*.png`).

## Step B as built: fonts, syntax coloring, readable messages (round 7)

App only. What differs from the design, and what was found:

- **Fonts** (`app/src/fonts.rs`, files in `app/assets/fonts/` with their OFL texts, 1.4 MB):
  JetBrains Mono 2.304 Regular is first in egui's `Monospace`; its Italic is the family
  `fonts::MONO_ITALIC`; STIX Two Math (STIX2Math.otf, stixfonts v2.0.2) is last in
  `Monospace` and `Proportional` (ℝ ∇ ‖ î ⚠ ⓘ draw everywhere) and the family
  `fonts::MATH`. Installed on the first `CalcApp::show` (not in `new`), so the egui_kittest
  harnesses get them too. The row height follows the font; cursor and text lined up in
  the screenshots.
- **Syntax coloring**: `syntax.rs` is pure (text, the user's names, an error position →
  spans in characters that cover the text), with unit tests; `highlight.rs` holds the one
  color table and builds the `LayoutJob` for `TextEdit::layouter`. A row isn't tokenized
  whole (the tokenizer refuses `=` and command words): the module walks past digits and
  brackets and gives each run of letters to `tokenize_with`, so what is a function, a
  name or a variable is the tokenizer's call; `RESERVED_NAMES` (+ `nabla vec ihat jhat
  khat`) are keywords; a `#` line is a comment. Defined names come from
  `doc.definitions()`. Brackets cycle through 4 colors by depth.
- **Parse-error underline**: `LineReading::error_at` (document) is the error's position in
  characters of the row's own text, set in `reading.rs` (`position_of`) from the
  `MathError`'s position: it finds the parsed formula in the row and adds the offset after
  its first `=` (an equation's sides are parsed apart). `Item::Error` itself keeps its
  string (a field beside it, not in it, to leave its ~40 users alone). `None` for errors
  with no position, a name's error on another line, and indented lines' errors. Tested in
  `document/tests/reading.rs`. The app only underlines it.
- **Messages** (`messages.rs`): body size, icon ⚠ (errors, warnings) or ⓘ (notes), cut at 80
  characters or at a line break with `…`, a click expands and cuts again. The command log
  under the command bar is unchanged.

- **Columns as built (9c):** `Written::Column`/`Worked::Column` hold a vector's or a vector
  field's entries; `Math::column` paints them, with v⃗ for a defined vector. A point stays
  a tuple. `vector(a, b)` is a column, `vector(P)` is P with an arrow accent.

## Worked-out rows, fixed (2026-12-05, found by the user)

- **The result column didn't take derivatives.** Parsing keeps `diff` as d/dx until it's
  compiled, and the column showed the parsed formula, so `diff(x^2, x)` read d/dx x² = d/dx
  x². `show` and the column now share `display::worked_out` (parse, `expand_calculus`,
  simplify; the form kept for `factor`/`expand`/`apart`). A function's definition shows its
  result too, worked out as the function called on its own parameters.
- **An answer in another variable was an error.** A bare row is checked by drawing it, and
  plots use x, y, z, so `diff(sin(t)*t, t)` said "unknown variable t". A row that calls an
  operation which works out is now an answer even when it can't be drawn
  (`bare_rows::check`, `display::is_an_answer`); a `plot` under it still says why.
- **A function without parentheses ran into the next factor.** `sin(t)*t` was typeset
  `sin tt` (read: sin(t·t)), `sin(x)*cos(y)*3` as `sin x cos y · 3`. A call shown bare
  (`sin t`) now carries its parenthesized form (`Piece::closed`), used when a factor, an
  exponent or `!` follows: `sin(t) t`, `sin(x) cos(y) · 3`, `sin(x)²`; last or alone it
  stays `t sin t`.
- **Checked by** `typeset/tests/display.rs`
  (`a_function_without_parentheses_never_runs_into_what_follows`), `document/tests/
  display.rs` (`derivatives_are_taken_in_the_result_as_show_takes_them`,
  `an_operation_in_any_variable_shows_its_answer`), and the screenshot
  `worked_out_rows_show_their_answers` (`editor_worked_out_rows`), which was looked at.

## Solve rows as built (2026-12-05, asked by the user)

`solve(sin(x) = 1/2, x)` typed as a row used to be a failed definition of `solve(sin(x`
(`shape_of` reads any top-level `=` as a definition). Now a row that is one `solve(…)` call,
the whole line (`solve_rows::is_solve_call`, the same test `Command::Solve` uses), is a
`Shape::Solve` / `Item::Solve { call, answer }`:

- **Solved with `solve_in`**, as `actions::solve` does, against the editor's resolved
  definitions (`solve(f(x) = 0, x)` sees `f`; a slider or definition it uses changes the
  answer, since it is read with the lines). Systems too. It draws nothing (no "+", nothing
  may be indented under it: a message says so). Code in `document/src/solve_rows.rs`
  (`reading.rs` is at its cap).
- **No view in `reading`**, so a numeric search with no range written searches
  `DEFAULT_RANGE` (-10 to 10) and the answer says it (`roots in -10 ≤ x ≤ 10, approximate:
  x ≈ 0.7390851332`); `solve(cos(x) = x, x, -5, 5)` uses the range given. (The command bar
  still searches the view's x range.)
- **The display is structured**: `Worked::Solved(Answer)` (a `Shown` with no `written`
  sides: the row's own text is already beside it), typeset by `app/src/solved_math.rs`:
  `x = π/6 + 2πn or x = 5π/6 + 2πn, n ∈ ℤ` (the families share one `n ∈ ℤ`), `t = −2 or
  t = 2`, `x = 2, y = 1`, `x = −√2 or x = √2`, "no solutions", "in ℂ also: …", "not solved
  exactly: f = 0". A numeric answer is its words (the roots are `f64`s, few). An error is
  the row's ⚠ and its message in the column, like any row.
- **Saved as typed** (the line's text); `PIECES` in `document/tests/script.rs` round-trips
  three solve lines.
- A root that carries conditions shows them after it (`x = −1, a ≠ 0 or x = 1, a ≠ 0`),
  as the printed answer does; folding equal conditions into one is not done.
- **Checked by** `document/tests/display.rs` (`a_solve_row_*`), `app` `display_math`'s
  `a_solve_row_is_its_answer_typeset`, and the screenshot `solve_rows_show_their_answers`
  (`editor_solve_rows`), which was looked at: exact roots with √2, the family with
  fractions and `n ∈ ℤ`, `t` as the unknown, a system, the numeric line, the ⚠ row.

## Dots under a solve row (round 35, P2)

A solve row still draws nothing (the user's words). An indented `dots` line under it draws a
dot at (r, the right side's value at r), the left side's where the right has none, for each
real root r of one equation in x; only in the xy view. The row's "+" offers it, and nothing
else does. It is a plot kind (`PlotKind::Roots`, `document/src/plot/roots.rs`) like
`critical points`: plain dots in the line's color, a legend row with the solve call and no
value, saved as its word.

- **What is drawn.** Listed roots; a family's members in the range
  (`mathcore::members_in`, families linear in n); a numeric answer's roots, searched again
  over the range. A family that `members_in` can't list makes the call be solved again with
  the range written in it (`solve_preimage.rs` lists those), and that answer gives all of
  the row's dots. A call with its own range keeps the part of it in view.
- **The range** is the sampling window the mesh is built for (1.5 times the view), so it is
  solved once per window, not per frame, and "the first 100 from the left" counts from the
  window's left. In release each of `sin(x^2) = 0`, `sin(1/x) = 0`, `sin(ln(x)) = 0`,
  `cos(sqrt(x)) = 0`, `sin(x^3) = 0`, `sin(e^x) = 0`, `sin(2^x) = 1` and `tan(1/x) = 1`
  takes under 3 ms at the default view.
- **Notes**, joined by "; ": "roots with letters in them aren't drawn" (a letter in a
  root's value or conditions, so `solve((x - 1)*(a^2 + 1) = 0, x)` draws none: solve keeps
  the condition on a), "intervals of solutions aren't drawn", "some roots aren't drawn:
  this family can't be listed over the view", "only the first 100 roots are drawn", and
  "no roots to draw here" when there is nothing else to say. A numeric search that stops at
  its own limit (`MAX_ROOTS`, 50) says "only the first 50 roots are drawn"; where both
  limits apply there is one note, with the smaller number.
- **Errors.** A system: "dots draws one equation's roots; line N is a system". Another
  unknown: "dots draws roots in x; line N solves for t". Under any other row: "dots draws
  the roots of a solve row".
- **Checked by** `mathcore/tests/members.rs`, `document/tests/dots.rs`, `render/tests/dots.rs`
  and the screenshot `dots_at_a_solve_rows_roots`.

## A listed point's digits short of the units (round 35, P3)

A listed point's coordinate, value, multiplier or eigenvalue (critical points, extrema,
equilibria) known to two digits prints `1.2e+02`, not `120`, as `show` does. `Told`'s numbers
are `(value, digits)` from `supported_digits`, and `held::told_number` writes that many.
Solve's numeric roots and a formula's coefficients are as before. Seen and not changed: an
exact method's point whose value holds an uncertain constant prints every digit of it
(`critical(x^2 + y^2 + 44000*a)` says `z = approx(121825.66516111401)`, with `a` known to
five digits).

## Greek names read as one name (2026-12-05, found by the user)

Decision 3 said Greek names "stay ordinary names", but an ordinary name was only one name
once defined: an undefined `theta` was read as t·h·e·t·a, with Euler's `e` in it (colored as
a number in the row, set as a product in the column). Now:
- **One table, in mathcore** (`lang/greek.rs`, `GREEK_LETTERS`): the 40 Greek names
  (lowercase, capitals, `var…`). The tokenizer reads each as one variable, defined or not
  (`thetax` is θ·x, longest first). `typeset` reads the letters from there; its own table
  keeps only the other symbols (`hbar`, `ell`, `aleph`, `infinity`, `inf`, `partial`).
- **Built-ins keep their meaning:** `pi` is the constant; `gamma` and `beta` are the
  functions when a `(` follows and the letters otherwise (`alpha + beta` is α + β). The
  editor's coloring sees the `(` too (`syntax.rs`, `word`'s `called`).
- **`xi` stays x·i** unless defined (`NOT_READ_UNLESS_DEFINED`): a product with √−1 was its
  meaning before (`tests/complex.rs`), and ξ is rare; `xi = 2` is ξ, `Xi` is always Ξ.
- **Changed on purpose:** `tests/definitions.rs`'s Step 4a test held `rho` as r·h·o; its
  point (a name is its letters unless defined) is kept with `rad`, and `rho` is one name.
- **Still not:** `gamma` and `beta` can't be defined (`gamma = 2` is refused, a built-in
  name). (Typed Unicode letters were refused as definitions; fixed, see the end.)
  Checked by `mathcore/tests/parser.rs` (`greek_names_*`, `calculus_in_a_greek_variable`),
  `typeset/tests/display.rs`, `app/src/syntax.rs`'s tests, and the screenshot
  `editor_greek_names`.

## U bundle (2026-12-05)

- **Bare `jacobian(F)` row.** `"jacobian"` is in `OPERATIONS`, and the matrix is looked for by
  `vector_rows::matrix_of` (the one home of "may this text be a matrix": a matrix is defined, a
  `[`, or `jacobian`; `names_a_value` and `formula_result` both use it). Test `a_bare_jacobian_row_shows_its_matrix`.
- **Wrapping.** A display wider than the column wraps (it used to shrink to 10 pt and clip).
  `display_math::pieces_of` cuts the typeset row at its top level (nested rows flattened, nothing
  inside a fraction, fence or script): before a binary `+`, `-`, `=` or another relation, after a
  comma or semicolon (a prefix minus is a symbol, so it never starts a line). `display_column::wrapped`
  fills lines greedily at 17 pt by the pieces' own widths (linear, no re-layout per piece), the
  later lines indented 18 pt, at most 12 lines; a single piece wider than a line still shrinks
  to 10 pt, then clips. Looked at: `editor_long_answer_wraps_*.png` (a Taylor series, an expand, a
  solve). Matrices, cases and columns are never broken inside. Tests: `display_math.rs`
  `a_long_line_breaks_*`, screenshot `a_long_answer_wraps_in_the_display_column`.

**Constant rows show their value (2026-12-05, the user's report).** A row with no operation
showed only what was written, so `sin(theta)` under `theta = 2` (or `a + 1`, `f(3)`) had no
`= …`. Now `constant_value` (`display.rs`) gives a row whose expression has no variable left
its value: the exact number when it simplifies to one (`a + 1 = 3`, `f(3) = 9`), else the
decimal to six significant digits, as the log prints one (`sin θ = 0.909297`). Nothing for a
bare number (`2`, `a = 2`), a row with a variable (`sin(x)`) or a value that isn't a finite
real (`sqrt(-1)`). Tests: `display.rs` `a_row_whose_value_is_a_constant_shows_it`, screenshot
`constant_rows_show_their_values` (looked at).

**Greek characters typed directly (2026-12-05, as built).** A Greek letter typed as a
character is its spelled name, through the one table (`lang/greek.rs`: `greek_name` and
`spell_greek`, beside `GREEK_LETTERS`). The tokenizer's `read_word` reads `θ` as the token
`theta` would give (so `π` is the constant, `γ(5)` the function, a `γ` with no `(` the
letter, and `θ'` the variable `theta'`); the letter ξ is always the one name `xi` (the word
`xi` is still x·i unless defined, so typing the letter is the way to get it).
`definitions.rs` spells the left side first (`is_definition`, `parse_definition`), so `θ = 2`
defines `theta` and `theta = 2` then `sin(θ)` works. Error positions stay the typed
characters'. Tests: `parser.rs` `greek_characters_are_their_spelled_names` (every letter
against its name), `display.rs` `a_row_whose_value_is_a_constant_shows_it` (`θ = 2`, `sin(θ)`
shows 0.909297, in all three mixes). No property test: the loop over the table covers all.

## A tangent row shows its plane (round 22, as built)

`tangent z = (x^2 + y^2)/8 at (2, 4) {…}` showed the graph it touches, with the guards.
The column now shows what the line draws: the plane (or a curve's tangent line) as the
editor's note writes it, `z = 2.5 + 0.5(x − 2) + y − 4`, then the line's guards. An indented
`tangent at …` still shows nothing, like every line that draws the row above (its note has
the plane). Tests: `document/tests/tangent.rs`; screenshot `a_tangent_rows_display_is_its_plane`
(`display_column_tangent_*.png`).

## Signs and exponents (round 25)

The column shows what was written, so a negated factor after a sign keeps its parentheses:
`1 - (-x)*y` is 1 − (−x)y, never 1 − −xy; −(−x) likewise. Alone it stays −xy. In a worked-out
result an exact exponent that isn't whole is its fraction (x^(¼), as a small stacked
fraction), as the text prints it; not a fourth root, since no convention here asks for one.
An exponent the user typed as `0.25` shows as typed.

## Wrapping words (round 26, as built)

Solve answers that are words (numeric roots, can't tell), a list's "found in" header and a
point's sentence were one upright atom, so they shrank and clipped. `display_math::pieces_of`
now cuts upright words after a comma, semicolon or colon and before "or" (and before `≈`
between cells); a piece too wide for an indented line is cut between its words (`words_of`),
in the same `display_column::wrapped`. A cell holds at most 48 lines (`MAX_CELL_LINES`, a
list's rows together; it was 12, which a wrapped list reached after a few points); a row
still wraps to at most 12. A numeric answer's range prints to six digits (the view's ends
printed with 17). Screenshot `a_long_solve_answer_wraps`.
