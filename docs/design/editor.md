# The editor (stage R1)

Status: built (R1a, E1, E3, E4; E2 is in file-format.md) · Front: R · Touches: document (reading.rs, actions.rs), app (editor.rs, editor_keys.rs, interactive.rs)
Dates: decided 2026-11-22, built 2026-11-22

R1's decisions, the editor redesign, the R1 plan, and the E1 and E3 designs. Moved from ROADMAP.md word for word.

### R1 decisions (the implementation discussion, 2026-11-22)

The user's choices (a first round of questions, then revised the same day after their
examples; the revision is what's below):

- **Any formula can have subplots, named or not.** A row's formula (`z = f(x, y) + g(x, y)`,
  `z = x^2 + y^2`) is a function; its *subplots* (graph, contour, gradient, tangent) all
  plot that function, so editing the formula, or a definition or slider it uses, moves them
  all. No name is needed: subplots are added with the row's "+" menu. (This replaced a
  first choice, "a second plot needs a name first".)
- **Typing a formula always makes an independent row.** `contour z = x^2 + y^2` typed in
  the command bar is a new row with its own copy of the formula (a group with one
  subplot), even if the same formula is already plotted: edit one and the other stays put.
  Every plot that exists today is such a row, so old behavior and files are unchanged.
  `z = f(x, y)` typed with `f` defined is independent too; it follows `f`'s edits through
  the call, and removing `f` is refused while it uses it, as today.
- **Files write subplots as indented lines** under their row (chosen over `+` lines and
  over braces):

  ```text
  z = f(x, y) + g(x, y)
      contour every 5
      tangent at (1, 2)
      gradient normed
  ```

  Indenting is also how a hand-written file makes a plot a subplot: `contour z = f(x, y)`
  indented under `z = f(x, y)` belongs to that row instead of standing alone (the user's
  example). An indented line that writes a formula is allowed but marked with a warning
  (settled in the E1 design, decision 4); `to_script` writes the short form.
- **Removing a row takes its subplots**, as one undo step, and the log lists what went
  (chosen over refusing and over a confirm dialog). Removing a definition a formula uses is
  still refused ("Can't remove f: used by …").
- **The Plots tab is a grouped tree.** Each row: its editable formula, a "+" menu (graph /
  contour / gradient / tangent), ×; its subplots indented under it, each with its own hide
  toggle, options (contour interval, `normed`, the tangent's point) and ×. A row with a
  single subplot is drawn the same way (formula, then the one subplot).
- **Later, optional: `plot f` / `contour f`** as a shortcut for a row `z = f(x, y)` with
  that subplot, when `f`'s parameters are axis names (first round's "by name only" choice;
  R1a's `graph_of` is ready for it). Not needed to link plots any more, so not in R1.
  **As built (2026-12-03, the user's choice among three options):** `plot f` and `contour f`
  (also `plot f colormap`) for a defined function `f` add an ordinary row, `graph_of(f).text`
  (`z = f(x, y)`, the parameters in the order defined, the output by `infer_output`), with
  a graph or contour subplot, through the usual `add_plot`/`add_contour`: no new kind of
  line, no change to the file format. `document/src/function_shortcut.rs` (`function_row`)
  decides first: `graph_of`'s refusals as they are (parameters must be axes, at most two
  inputs), and a refusal when the body ignores a parameter, the one case where the row typed
  back differs from `graph_of`'s plot (`f(x, y) = x` is the curve z = x, not a surface flat
  in y); the message says to type the row by hand. A name that isn't a function (a constant,
  an expression) is read as before. Tests: `document/tests/function_shortcut.rs`.

- **Typed calls keep working, with any arguments** (the user, 2026-11-22). With
  `f(a, b) = a - b`, `z = f(x, y)`, `z = f(y, x)`, `y = f(x, z)` (the call says which axis
  goes in for each parameter, whatever they're named), `z = f(x, b)*y` with `b` defined (a
  surface: the axes left in it decide the shape), and `y = f(x, 2)` (a curve, drawn in the
  xy view) all plot, and follow changes to `f` and to `b`. This already worked (calls are
  written out while parsing, and plots re-read when a definition changes); tests now pin
  it: `document/tests/definitions.rs` (`a_function_is_plotted_along_whatever_axes_the_call_gives`,
  `a_function_called_with_constants_and_numbers_plots_by_the_axes_left`) and
  `render/tests/meshes.rs` (`a_function_called_with_a_number_is_drawn_in_2d`).

### The editor (decided 2026-11-22)

The user's redesign of the sidebar, to make subplots and actions on functions natural: the
Plots tab becomes **an editor, like writing a program**: lines with line numbers, holding
the definitions, plots (with their subplots indented under them) and simulations. A
separate **Interactive** space holds the live controls (sliders, simulation parameters).
Both the command bar at the bottom and the add-a-plot bar at the top of the editor stay.

```text
┌ Plots (editor) ───────────────────────┐
│ [ add a plot…                       ] │
│  1 ● a = 2                            │
│  2 ● f(x, y) = x^2 + a*y^2            │
│  3   z = f(x, y)                      │  ← a function: draws nothing itself
│  4 ○     plot                         │  ← hidden: still defined, mesh kept
│  5 ●     contour every 5              │  ← indent 1: a subplot of line 3
│  6   # notes for problem 3            │  ← a comment
│  7 ⚠ z = f(x, q)    unknown variable q│
│  8 ● add lorenz                       │
├ Interactive ──────────────────────────┤
│ a  ──●──────────  2                   │
│ lorenz rho ────●──  28                │
└───────────────────────────────────────┘
 > command bar
```

Decisions (each from a short list with a recommended option):

- **The editor is a list of lines** (chosen over one multi-line text buffer). Each line is a
  document entry: an id, its text, an indent level, a color and a hidden flag. It types
  like a code editor: Enter makes a line, Backspace at the start joins two, Tab /
  Shift+Tab indents and outdents (making a line a subplot or not), ↑/↓ move between lines.
  The scene is a pure function of the lines (`lines → scene`), the same idea as today's
  "the UI reads the document every frame".
- **Color and hidden are states of the line, shown in the gutter, not written in the
  text.** The dot shows the color; click hides, right-click picks a color. They follow the
  line by its id when lines move, so colors never shift. **Hidden is not a comment** (the
  user's point): a hidden line stays fully alive. Its function is still defined, its
  subplots and anything built on it still work, and its mesh stays cached on the GPU so
  unhiding is instant (today's cache frees what isn't drawn; it will keep hidden plots).
  A `#` comment is only a comment.
- **Files are loaded and saved, never live** (the user's worry, answered): Open reads a
  `.calc` file into the editor once; editing changes only the copy in memory; Save writes
  it. Unsaved-changes prompts stay. The file is the same lines as text, with `color #…`
  and hiding written the way they are now, comments and indentation kept; opening reads
  the styles back into the gutter, so the editor shows only the math.
- **The editor holds the math**: definitions, plots, subplots, simulations. The view,
  ranges and 3D box stay in the View tab (so orbiting or zooming never edits the program);
  files still save them.
- **A bad line is marked and draws nothing** (chosen over keeping its last good plot): ⚠ in
  the gutter with its message, every other line keeps working, so the scene always matches
  the text.
- Sliders and dragging rewrite one line's text (dragging already rewrites typed
  coordinates); the command bar and the add bar append a line; commands that don't make
  anything (`show`, `view`, `undo`, `save`) work as now.

The open points (the output log's place, pasting several lines, selecting across lines,
how undo groups typing) were settled in the E3 design.

Still waiting (not R1): named points (R2; a tangent keeps its point inline for now),
typed results and how they're named (R3, with Step 9), vector-field plotting options
beyond M4's (they stay as they are).

### R1 plan

- [x] **R1a. A named function as a graph** (mathcore, 2026-11-22). `graph_of(name, &defs)`
      in `equation.rs`, beside `parse_equation_with` (both make an `Equation`), using a
      crate-private `Definitions::function(name)` (parameters + written-out body).
      - **The parameters are the inputs**, matched to axes by name, sorted into x, y, z
        order like every `Equation`; the output is the axis left over (`infer_output`, the
        typed rule). A parameter the body ignores is still an input: `f(x, y) = x` is a
        surface flat in y, not the curve z = x.
      - Refusals: "There's no function named q", "a is a constant, not a function", "To
        plot f, its parameters must be axes (x, y, z), like f(x, y); a, b aren't", "f has 3
        inputs; a graph can have at most 2".
      - `text` is `z = f(x, y)`, a label only: typing it back can give a different equation
        (see the bullet above), so `plot f` must rebuild with `graph_of`, never from text.
      - Tests: `mathcore/tests/graph.rs` (6), a property (the graph of `f(x, y) = e` and of
        `f(y, x) = e` evaluates like e; shown to fail with the input sort removed), and a
        stress case (the deepest accepted bodies, graphed on a 1 MB stack).
  (R1a was planned for `plot f`; with the revised decisions it waits for that optional
  shortcut, and costs nothing meanwhile.)
With the editor decided, the rest of R1 *is* the editor: indentation in the editor makes
subplots. (The earlier R1b–R1d, "rows with subplots", then files, then a tree widget, are
replaced by these.) Each step starts with its own short design write-up for the user.

- [x] **E1. The document as lines** (2026-11-22, on the `Editor` branch; the design is
      below). How it landed:
      - **mathcore `Definitions::resolve_each`** (`Definitions::new` is unchanged, and still
        gives the command bar its messages): every definition that works resolves; each
        other one gets a `Problem` (duplicate, parameter that's defined, cycle with its
        path, bad body, uses a broken one, too many). A broken name still reads as a name:
        `2k` with a broken `k` is "uses k, which has an error", and `broken_names_in` finds
        them in a line. Tests: `mathcore/tests/resolve_each.rs` (10), a property (random
        lists with cycles, duplicates and bad bodies: every definition accounted for, and
        agreement with `new` when nothing's wrong), stress (200-long chain from a broken
        root, a 200-long cycle).
      - **`document/src/reading.rs`**: `Line { indent, text, color, hidden, slider }` (the
        id stays beside it in `Entry`, as before), `read(&[Line]) → Reading`, `Item`,
        `LineReading { item, warning }`, as designed. The shorthand rows are read by
        `commands::parse`, so a row reads exactly as typing it does. One forward pass finds
        every indented line's row (`rows`), shared by reading and removing. Indented
        comments belong to the block (removing the row takes them).
      - **`Document`** holds `entries: Vec<Entry { id, line }>` and the reading, set
        together by `with_entries` only. Its object-level methods (`plots`,
        `visible_plots`, `plot`, `lorenz`, `definitions` (now a `Vec` of views),
        `definition_named`, `resolved`, …) read the reading, so **render, picking, the
        viewport and the app didn't change**. `SceneObject` is gone; `add_definition`,
        `replace_definition`, `remove_definition` check the command bar's rules: the
        working definitions through `Definitions::new` (a line still being typed doesn't
        block a command), and `unless_broken` (no working line may stop working).
      - **Actions write lines**: the command bar appends the shorthand (`plot y = x^2`,
        `contour … every 2`, `lorenz rho 20`); a contour's interval, a gradient's `normed`
        and a tangent's point rewrite their own line; editing or dragging a formula
        rewrites the line that holds it (the row above an indented `plot`, so the block
        follows); removing a row takes its block ("Removed z = x*y (surface), with contour
        z = x*y"). New for the editor, quiet and never refused: `set_line_text`,
        `insert_line`, `remove_line`, `set_indent` (at most 1), `set_color`;
        `Document::push_lines` adds many lines with one read (for E2's loading and E3's
        paste).
      - **Every message is unchanged**: all the existing document tests, parity included,
        pass untouched apart from three that named `SceneObject`.
      - **Until E2, saving is as before**: each plot is written as the command that makes
        it on its own (an indented `contour 5` saves as `contour <formula> every 5`), and
        formula rows, comments and lines with errors aren't saved.
      - Speed: reading 100 lines takes under 1 ms, 1 000 about 6 ms, 10 000 about 75 ms
        (release). Fine for typing; if it ever isn't, a line's reading can be kept while its
        text and the definitions don't change.
      - Tests: `document/tests/reading.rs` (22 + a property: any lines read one to one),
        `document/tests/lines.rs` (15 + a property: random edits keep lines, readings and
        unique ids in step), `document/tests/stress.rs` (new: 10 000 lines in one block,
        past the limit, hostile line texts at every indent, removing a 2 000-line block).
        All tests, clippy and the 15 GPU screenshot tests pass; the images look as before.

#### E1 design (written 2026-11-22, for the user's review)

**The idea in one line:** the document stores *lines* (what the user wrote, plus each
line's style), and everything else (definitions, plots, errors) is *read* from them by one
pure function, kept beside them and recomputed whenever they change.

```text
Document
├── lines: Vec<Line>          what the user wrote: the source of truth
├── reading: Reading          read from lines; only `with_lines` sets either, so they agree
├── view: ViewState           unchanged (the View tab)
└── next_id: u64              unchanged: ids are never reused

Line                          one row of the editor
├── id: ObjectId              stable for the line's life: edits, moves, hiding keep it
├── indent: u8                0 = a row, 1 = a subplot of the row above
├── text: String              exactly as typed: "contour every 5", "a = 2", "# notes"
├── color: Color              shown as the gutter dot; given from the palette when made
├── hidden: bool              not drawn, read out or dragged; still defined, mesh kept
└── slider: Option<Slider>    a numeric constant's slider range (the `slider` command)

Reading                       what the lines mean, one entry per line, in the same order
├── resolved: Definitions     every definition line that works, resolved as now
└── lines: Vec<LineReading>

LineReading
├── item: Item                what the line is
└── warning: Option<String>   drawn anyway, but marked (a yellow mark, not ⚠): see decision 4

enum Item                     what one line is
├── Blank
├── Comment                   "# …"
├── Definition(Definition)    "a = 2", "f(x, y) = …"
├── Function(Source)          a bare formula row: "z = x^2", "(cos(t), sin(t))", "(1, 2)";
│                             draws nothing itself (decision 5)
├── Plot(Plot)                a drawing line: a shorthand row ("plot z = x^2", "contour z = … every 5",
│                             "tangent z = … at (1, 2)") or an indented one ("plot", "contour 5",
│                             "tangent at (1, 2)"): either way, one Plot exactly like today's
├── Simulation(LorenzAttractor)   "lorenz" or "lorenz rho 20"
└── Error(String)             what's wrong, for the ⚠ in the gutter
```

**Reading the lines** (`read(&[Line]) -> Reading`, pure, in `document/src/reading.rs`):

1. Each line is classified by its text (and indent): blank, comment, definition, plot row,
   subplot, simulation. A view command (`view xy`, `range …`) in a line is an Error ("view
   settings go in the View tab"): the editor holds the math.
2. Definitions resolve across all lines, in any order, as now, **except that a bad one no
   longer stops the rest**: it becomes an Error on its own line, and so does a line that
   uses it ("uses a, which has an error on line 3"). A duplicate name is an Error on the
   later line ("a is already defined on line 2"); a cycle marks each line in it. This needs
   one new mathcore function, `Definitions::resolve_each` (resolve what works, report each
   failure by index), test-first.
3. Plot rows are read against those definitions: the `Plot` types and parsers that exist
   (equation, contour, tangent, gradient, parametric, point).
4. A subplot (indent 1) takes its row's formula and its own style: `plot`,
   `contour [every] n` / `contour`, `tangent at (a, b)`, `gradient [normed]`. Its `Plot` is built exactly as typing
   `contour <row's formula> every n` builds one today. An indented line that writes a
   formula of its own is drawn with a warning (decision 4). Errors: no row above ("an indented
   line belongs under a plot"), a row with an error ("its plot on line 3 has an error"), a
   row that's a definition, simulation or parametric curve (not in R1), indent 2 or more.
5. Bounded like everything else: at most `MAX_LINES` lines (the script limit, 10 000).

**What stays the same, on purpose:**

- **`Plot`, `PlotKind`, meshes, render, picking, the viewport**: a plotted line is still
  one `Plot` with an `ObjectId`. `doc.plots()` and `doc.visible_plots()` keep their
  signatures (now: the lines whose item is a `Plot`), so render and the viewport don't
  change in E1. Dragging a point rewrites the text of the line that owns it (row or
  subplot), as `move_coordinates` already does.
- **The command bar's commands and messages.** `Command`, `parse` and the messages stay;
  the actions behind them are rewritten to change lines: `add_plot` appends a line,
  `edit_plot` sets a line's text, `define` changes the line that defines that name or
  appends one, `slide` rewrites `a = 2` to `a = 2.5`, `remove a` removes that line. The
  parity test should pass unchanged; anything that can't is listed in
  `KNOWN_DIFFERENCES` and below.
- **Session, undo and gestures.** The document is still one value. Typing in one line will
  be one gesture (E3), like dragging a slider: one undo step per line edited, not per key.

**What's new** (pure actions on lines, `fn(&Document, …) -> Outcome`, for the editor):
`set_line_text(id, text)`, `insert_line(after, text, indent) -> id`, `remove_line(id)`
(takes its subplots, the lines under it with more indent), `set_indent(id, indent)`,
`set_color(id, color)`, `set_hidden(id, hidden)` (it exists; it now works on any plotted
line).

**What goes away:** `Entry`, `SceneObject`, `DefinitionEntry` (their fields move into
`Line`; the slider range is a line's), and the document's `add`/`replace`/`remove`/
`*_definition` methods (replaced by line edits plus `with_lines`). Simulations become a
line: `lorenz` or `lorenz rho 20` (old files' `add lorenz` + `set lorenz rho 20` load into
one line).

**Decisions** (the user's, 2026-11-22; 1–3 as recommended):

1. **Edits in the editor are never refused; commands keep refusing.** Typing a line that
   breaks another (deleting `a = 2` while `y = a*x` uses it) just marks the other line ⚠,
   as in a program you're editing. Commands from the bar keep today's refusals and
   messages ("Can't remove a: used by y = a*x", "already plotted"), which keeps the parity
   test meaningful. (Chosen over refusing everywhere and over never refusing.)
2. **Duplicates are allowed in the editor** (two identical lines are two independent
   rows: the "typed formulas are independent" decision); the command bar keeps saying
   "already plotted", and `contour <same formula> every 2` from the bar still changes that
   contour's interval.
3. **One line per simulation**: `lorenz rho 20`, its parameters edited in the Interactive
   panel (which rewrites the line). (Chosen over indented settings lines.)
4. **The subplot words**: `plot`, `contour [every] n` (`contour 5` and `contour every 5`
   are the same; files write `every`), `tangent at (a, b)`, `gradient [normed]`. **An indented line that writes a formula is allowed, with a
   warning** (the user's answer, chosen over "short form only" and "an error"):
   - the same formula as its row (by `meaning`): drawn as the row's subplot, warning
     "repeats line 3's formula; `contour every 5` says the same";
   - a different formula: drawn from its own formula, warning "plots its own formula,
     not line 3's, so it won't follow edits to line 3".
   The app writes the short form. This replaces the "different formula is an error"
   reading in the R1 decisions.
5. **Drawing is explicit** (the user's design, given when asked about hiding). A bare
   formula row (`z = x^2`) is a function and draws nothing; its indented lines draw it:

   ```text
   z = x^2                ← a function
       plot               ← the surface
       contour 5          ← contours every 5
       tangent at (1, 2)
   plot z = x^2           ← also accepted: a row that draws itself (the shorthand)
       contour 5
       plot               ← warning: "line 6 already plots it"
   ```

   - The shorthand rows are today's typed forms (`plot z = …`, `contour z = … every 5`,
     `tangent z = … at (1, 2)`, `gradient z = …`), so old files open unchanged.
   - An indented line that draws exactly what its row's shorthand already draws (same kind
     and options) gets a warning; a different one (`contour 2` under
     `contour z = … every 5`) is a second plot, no warning.
   - **The command bar keeps plotting**: typing `z = x^2` there appends `plot z = x^2`, with
     the message as now ("Plotted …"), so the parity test holds.
   - Parametric curves and points follow the same rule: `(cos(t), sin(t))` is a function;
     `plot` under it, or `plot (cos(t), sin(t))`, draws it.
   - **Hiding is per drawing line**, so every gutter dot is exactly one thing on screen; a
     function row has no dot. (This answers "does hiding a row hide its subplots".)
6. **A new subplot gets the next palette color** (chosen over the row's color), like a
   newly typed plot.
7. **Opening a file keeps a bad line as a ⚠ line** (chosen over dropping it, as opening
   does today), so it can be fixed in place and saving writes it back. This is E2's;
   until E2, opening works as now.
8. **The `Editor` branch** isn't what keeps mathcore pure (its lack of dependencies, the
   clippy bans and the property tests do, on any branch); it keeps `main` a working
   calculator while E1–E3 rebuild the document and sidebar. Merge after E3.

**Tests first:** `mathcore` `resolve_each` (bad, duplicate and circular definitions,
dependents of a bad one); `document/tests/reading.rs` (each kind of line, subplots and
their errors, definitions in any order, a bad line not stopping the rest, hidden lines
still defining); the line actions (insert, remove with subplots, indent, color, hidden,
ids kept across edits); the existing suites unchanged (actions, commands, definitions,
script, session, parity), plus a property: random line edits never panic, and the reading
always has one item per line.

**Size and order:** document crate mostly (`document.rs`, `actions.rs`, a new
`reading.rs`; `script.rs` keeps the current file format until E2), one mathcore function,
and small app changes where it names `Entry`/`SceneObject`. The app's look doesn't change
until E3.

- [x] **E2. Files** (2026-11-22, on the `Editor` branch; the design is below). How it
      landed, in `document/src/script.rs`:
      - `to_script` writes the header, every line (4 spaces per indent level, the text as
        it is, then ` color #rrggbb` and ` hidden` on a line that *draws*: decided by how
        it's written (`Shape::Row`/`Indented`), so a line with an error keeps its style),
        then `# ---- settings ----`, `slider` lines and the view.
      - `load_script` splits at the last marker, turns everything before it into lines in
        one read (`push_lines`; a line written without a color takes the palette's next),
        runs only `view`, `range` (and `range auto`) and `slider` after it (anything else:
        "line N: only view, range and slider settings go after the settings line"), and
        reports the lines with errors by their number in the file ("2 lines have errors:
        1, 3."). Indent: leading whitespace, a level per 4 spaces rounded up, a tab is 4.
        The style comes off the end in either order; comments keep every word.
      - `hidden` is a reserved name. `script_commands`, the `Lost` warning and its kinds
        are gone.
      - "Unsaved changes" is exact now (it compares file texts): a comment counts.
      - Tests: `document/tests/script.rs` rewritten (29: the example both ways, every kind
        of line, style rules, indentation, the marker, settings errors, bad lines kept, and
        two round-trip properties, typed commands and editor edits, now *exact*: the same
        lines and the same file; the edits one was shown to fail when ` hidden` wasn't
        written), stress (a 10 000-line file, hostile suffixes), and the tests that wrote
        old-style files (`y = x` meaning a plot) now write `plot y = x`. The app test about
        the old warning became "a hand-written file keeps its comments and bad lines".
      - README's "Saving" describes the new files.

#### E3 design (written 2026-11-22, for the user's review)

**The idea in one line:** the sidebar becomes the editor (the document's lines, one row
each) with the Interactive panel under it; the Plots, Definitions and Simulations tabs go,
since everything they showed is now a line or an interactive control.

```text
┌ [Editor] [View] ───────────────────────┐
│  1 ● a = 2                             │  (no add bar: type in the empty last line)
│  2   z = x^2 + a*y^2                   │  a formula row: no dot
│  3 ○     plot                          │  indented: drawn with padding, not spaces
│  4 ●     contour 5                     │
│  5 ⚠ z = f(x, q)                       │
│        uses q, which isn't defined     │  (decision 2)
│  6 ● lorenz rho 20                     │
│  7                                     │  the empty last line: type to add one
├ Interactive ───────────────────────────┤
│ a  ──────●─────────  2      [0 to 3]   │  a slider per numeric constant
│ lorenz  rho ──●── 20  sigma ─●─ 10 …   │  the simulation's settings
└────────────────────────────────────────┘
```

**The parts (crate `rusty-calc`; the pure parts tested without a window):**

- **`editor.rs`**, replacing `plot_list.rs` and `definitions_panel.rs`. One row per line:
  - the gutter: the line number; the dot for a line that draws (click: hide/show; right
    click: a color picker), ⚠ for an error, a yellow mark for a warning; nothing for
    definitions, formula rows, comments, blanks.
  - the line's text box, indented by padding (the indent is the line's, not spaces in
    its text).
  - after the last line, an empty slot to type into; typing in it adds a line.
  - Like today's rows, a row keeps only what's being typed, and the text it last read
    from the document, so changes made elsewhere (a command, undo, a drag) show up.
- **Keys** (a pure `editor_keys` function: key + line + cursor → an edit, unit-tested):
  Enter splits the line at the cursor into a new line below with the same indent;
  Backspace at the start of a line joins it onto the one above (an empty line is just
  removed); Delete at the end joins the next one on; Tab / Shift+Tab indent and outdent;
  ↑/↓ move to the line above/below. **Paste** of several lines inserts them as lines
  (their indentation read like a file's). Selecting across lines: not at first.
- **Undo** (`Session`): Ctrl+Z / Ctrl+Y are always the document's undo, also while typing
  in a line, and **editing one line is one undo step**: a gesture from the first keystroke
  until the line loses focus, Enter, or another change (the slider's gesture, reused).
  egui's own per-box undo is off in the editor, so there's only one undo.
- **`interactive.rs`**: today's Definitions-tab sliders (dragging is one gesture, as now)
  and the Simulations tab's settings, for the Lorenz line (they rewrite its line). Shown
  under the editor; hidden when there's nothing interactive.
- **No add bar** (the user): new lines are typed in the empty last line (or with Enter).
  The plot-kind menu goes with it: the word is typed (`contour z = …`), and E4's "+" covers
  adding a way to draw a row.
- **The View tab** stays as it is.
- **The GPU cache keeps hidden plots' meshes** (today it frees what isn't drawn), so
  showing one again is instant; meshes of removed lines are still freed.
- **The sidebar is growable** (the user): its edge drags to make it wider, 380 points by
  default, since lines are longer than the old rows.
- **The command bar stays under the viewport**, as now, and **the output log is under the
  command bar, minimized by default** (the user): the bottom panel normally shows just the
  bar; pulling its top edge up (dragging the panel taller) reveals the log beneath the bar,
  scrolled to the newest message. Its height is remembered while the app runs.

**Tests:** `editor_keys` unit tests (every key at the start, middle and end of a line, at the
first and last line, indent limits); UI tests (kittest): typing a line plots it, Enter /
Backspace / Tab, paste, the dot hides and recolors, ⚠ and its message show, one undo per
line edited, a command's change shows up in the line, sliders as today, typing in the
empty last line; and GPU screenshots of the editor (errors, warnings, hidden lines, the
Interactive panel) at 1× and 1.5×, looked at.

**Decisions** (the user's, 2026-11-22):

1. **No add bar; the sidebar is growable; the command bar stays under the viewport, with the
   log minimized under it**, opened by pulling the bar up (the user's answers).
2. **An error's message shows in small text under its line**, always (as recommended;
   chosen over a tooltip on the ⚠). A warning's the same, in yellow.
3. **Typing takes effect as you type**, every keystroke (as recommended; chosen over "on
   Enter or leaving the line").
4. **The Interactive panel is under the editor**, in the same tab, hidden when there's
   nothing interactive (as recommended; chosen over a tab of its own).

- [x] **E4. Subplots from the editor** (2026-11-22, on `main`). Sliders and drags already
      rewrote lines (E1), so E4 is the row's "+". The user's choices: **the "+" shows on
      hover or while the cursor is in the row** (chosen over always), and **a tangent
      starts at the origin with its point selected**, so typing replaces it (chosen over an
      empty point showing ⚠). How it landed:
      - **`actions::Subplot`** (plot, contour, gradient, tangent), **`subplot_choices(doc,
        row)`** and **`add_subplot(doc, row, way)`**, pure. Whether a way fits is decided
        by the reader itself: its line is tried at the end of the row's block and fits if
        it reads as a plot with no warning, so the rules stay in `reading.rs` (a surface
        gets all four, a curve plot and tangent, a parametric curve or point plot only; a
        shorthand row's own way warns, so it isn't offered). One rule of its own: `plot`
        isn't offered when a `plot` line is already under the row. A tangent tries
        `at (0, 0)`, `at 0`, then `at (1, 1)`, `at 1` (for `ln(x)`). Only working formula
        rows at indent 0 have choices. Adding is quiet, like the other line actions.
      - **The editor**: a formula row's text box leaves room for the "+" at its right; the
        menu (`egui::Popup::menu`) works out the choices only while it's open. The new
        line gets the cursor, with a tangent's point selected (`point_of`); the editor's
        "where the cursor goes next" now carries a selection (`Focus`). The "+" is painted
        over its spot with `ui.interact`, not laid out as a `Button`: the button came out
        wider than its spot, the sidebar grew to fit the row, and the next frame's row
        filled the new width, so the sidebar crept over the view while the "+" showed (the
        user found it; `hovering_a_row_with_a_plus_doesnt_widen_the_sidebar` pins it, and
        failed before the fix). The first E4 screenshot already showed the wider sidebar:
        compare the sidebar's edge with `tour_editor`'s when looking at these images.
      - Tests: `document/tests/subplots.rs` (11; the "plot already below" rule shown to
        fail with it removed), three UI tests (the "+" on focus and on hover, the menu, the sidebar not drifting, the
        tangent's point typed over), and a tour screenshot with the menu open
        (`tour_editor_plus`), looked at, at 1× and 1.5×.
- [ ] Then M5 (`hessdet`) as the first new subplot style.
