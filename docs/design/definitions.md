# Definitions, sliders, parametric curves

Status: built · Front: — · Touches: mathcore (definitions/parse.rs, plot/parametric.rs), document
Dates: Step 4, built before 2026-11-21
Checked by: `mathcore/tests/definitions.rs`, `resolve_each.rs`, `parametric.rs`, `properties.rs` (`definitions_inline_to_the_same_value`, `resolve_each_accounts_for_every_definition`); `document/tests/definitions.rs`, `parametric.rs`; `app/tests/ui.rs` (sliders).

Moved from ROADMAP.md word for word.

## Step 4: Definitions and variables beyond x, y, z ✅

The Python roadmap's Step 4: `a = 2`, `f(x) = x^2 + a`, sliders, and parametric curves.
Rules as in the Python plan (names, "`f(x) = …` only defines", atomic changes, no
shadowing). How it's landing here:

- [x] **4a. The tokenizer and parser take names.** `Tok::Variable(String)` and
      `Tok::UserFunction(String)`; `tokenize_with(text, variables, functions)` matches
      defined names by the same longest-match rule as `sin` and `pi` (`rhox` is `rho*x`
      with `rho` defined). `parse` and `tokenize` are unchanged without names.
- [x] **4b. `mathcore::definitions`.** `parse_definition` (shape and names only),
      `Definitions::new(&[Definition])` (resolves in any order; duplicates, a parameter that's
      also a defined name, cycles with their path, and bad bodies are errors naming the
      definition), `parse_with` / `parse_equation_with`.
      - **Inlined while parsing,** not by an `Expr` variant: the compiler, `diff` and
        contours never see a definition, and no `match` on `Expr` changed.
      - **A constant inlines as its value** (`k = 2*pi` → `6.283…`), always one node.
      - **A call inlines its body** with all arguments substituted at once
        (`substitute_all`: `f(y, x)` with `f(x, y) = x - y` is `y - x`), renaming an
        integral's variable that an argument would capture. Each call's size is checked
        *before* it's built (and calls in one expression add up to at most `MAX_SIZE`),
        and the result must fit `MAX_DEPTH`, so nested calls can't blow up.
      - **A definition can only use names that are defined** (in any order): `b = 2*a`
        with no `a` is refused. The Python plan's "order doesn't matter" holds for the
        document's list; `to_script` writes dependency order, so files always load.
      - At most `MAX_DEFINITIONS` (200), since every name is tried at every letter.
      - Tests: `mathcore/tests/definitions.rs` (23), a property (`f(a, b)` with random
        `f`, `a`, `b` equals evaluating directly, arguments swapped too), and stress
        cases (a 200-long chain, a 200-long cycle, functions that double at every level,
        calls nested 200 deep).
- [x] **4c. Definitions in the document.** `Document` holds `definitions` (ids shared
      with objects) and the resolved `Definitions`, set together by one private
      `with_definitions`, which also re-reads every plot from its typed text
      (`Plot::with_text`). A change that doesn't resolve, or that would break a plot, is
      refused with nothing changed: "Can't remove a: used by y = a*x, contour z = a*x*y",
      "Can't change f: contour z = f(x)*y would stop working (…)". Actions `define` (an
      existing name is changed in place), `edit_definition`, `remove_definition`; typed
      `a = 2` / `f(x) = …` define, `remove a` removes. `show` and plots read against the
      definitions. `clear` and `new` remove definitions too. Command words
      (`RESERVED_NAMES`: every command in `HELP`, checked by a test, plus `every`, `color`,
      `auto`, `slider`, `lorenz`, kind names, …) can't be defined.
      Tests: `document/tests/definitions.rs` (16), including undo.
- [x] **The `Command` type** (decided 2026-11-19). `commands::parse(line) →
      Result<Command, ParseError>`, `run_command(&doc, Command)`, and `Display` printing
      the line back, beside the parser. `run` is now parse, then run. `ParseError` is a
      message, or `UnknownAxis` (`range q 1 2`), whose wording depends on the view, so
      `run` finishes it (the parity test checks that order). `to_script` is
      `script_commands(doc)` printed. Tests (`document/tests/parse.rs`): lines read as
      commands, errors, printed lines look typed, and a **property**: every kind of
      command reads back as printed, `parse(&cmd.to_string()) == Ok(cmd)`. Shown to fail
      on a planted bug (contour intervals printed to 6 digits). Every message is
      unchanged: the parity test passes as it was.
- [x] **4d. Sliders and the Definitions tab.**
      - A constant that's a plain number (`a = 2.5`, not `k = 2*pi`) has a slider, -10 to
        10 by default (widened to include its value), 100 steps. `slider a 0 5 [step 0.1]`
        sets the range (`Slider`, valid by construction: finite, `lo < hi`,
        `0 < step ≤ hi - lo`). A range stays while the constant stays a number.
      - `actions::slide(doc, id, value)` sets the constant to the value, tidied to 12
        digits (0.1 + 0.2 is written `0.3`), and the plots follow.
      - **A drag is one undo step** (`Session::begin_gesture`, `apply_in`): steps of one
        gesture change the document in place after the first, so undo goes back to before
        the drag; each step's message replaces the last, so the log shows one line. Any
        other change, undo, redo or message ends the gesture; dragging back to the start
        leaves nothing to undo. The Python plan's `coalesce=` key, as a value from the
        session. Tests in `document/tests/session.rs`.
      - **The Definitions tab** (`crates/app/src/definitions_panel.rs`): a box to define,
        one editable row per definition (like plot rows), × to remove, and a full-width
        slider under each numeric constant. The gesture lasts while the pointer is held on
        the slider (pressing on the rail already moves it); dragging stays inside the
        range, a value typed in the number box may go outside it. UI tests: defining,
        removing, and the Python plan's done-when check (`a = 2`, `y = a*x`, drag `a`'s
        slider: the plot follows, one log line, one undo restores `a = 2`), shown to fail
        when slides aren't part of a gesture. In the `tour` screenshots.
- [x] **4e. Save/load.** Definitions are saved first, each after the ones it uses, then
      `slider` lines (with the step written out), then objects. The round-trip property
      test defines, redefines and removes constants and functions, sets slider ranges,
      and plots with them (5 000 cases pass); shown to fail on a planted typed-order bug.
- [x] **4f. Parametric curves** `(cos(t), sin(t), t/4) [for t from 0 to 2*pi]`.
      - **`mathcore::parametric`**: `is_parametric` (a `(…)` with a top-level comma;
        `(x + 1)*2` and `max(x, 1)` aren't), `parse_parametric_with` (2 or 3 components,
        split at top-level commas, read against the definitions; the only variable is `t`,
        which can't be defined, so nothing shadows it), and `sample_parametric`. The
        range is optional (default 0 to 2π); its ends are expressions with no variables
        (`2*pi`, or a defined `k`), finite, `lo < hi`. `to` is now a reserved name, with
        `for`, `from` and `parametric`.
      - **`PlotKind::Parametric`.** A `Plot` holds a private `Source` (an `Equation`, or a
        `Parametric` for this kind only); `plot.equation()` is an `Option`.
        `Plot::from_text` is "what typing this plots", so typing a list plots a curve,
        editing a row turns curves, surfaces and parametric curves into each other, and a
        definition change re-reads it (a change to `k` moves the range; removing `r` that
        it uses is refused). Saved as `plot <text>`: `Command` didn't change.
      - **Drawn** over its own t range (500 points, like curves), in 3D, and in a 2D plane
        when its out-of-plane component is missing or simplifies to 0
        (`(cos(t), sin(t))` in xy, `(cos(t), 0, sin(t))` in xz). Asymptote breaking is
        shared with curves (`curve_segments` now tests every coordinate); a jump counts
        as big against the curve's own extent, so a coarse 16-turn spiral stays whole and
        `(t, tan(t))` breaks (test shown to fail with breaking turned off). No readout
        line: a curve can have several values at the cursor.
      - Tests: `mathcore/tests/parametric.rs` (9) + a never-panics property,
        `document/tests/parametric.rs` (8), the round-trip property plots parametric
        curves, render meshes (5) and readout, stress cases (5 000 components, nesting,
        huge ranges and values), a UI test, and a GPU test of the done-when check (helix
        in 3D; ellipse in xy, where the helix doesn't show). In the `tour` screenshots.

The file format stays 1: a file without definitions reads the same as before. An older
build opening a file with definitions reports each definition line as an error.
