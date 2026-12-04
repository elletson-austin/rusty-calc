# The file format

Status: built (Step 2's command-script format superseded by E2) · Front: R (editor) · Touches: document (script.rs, format.rs), app (files.rs)
Dates: Step 2 built 2026-11-19; E2 designed and built 2026-11-22
Checked by: `document/tests/script.rs` (the round trip of every command and editor line, E2), `parse.rs` (commands print back as they parse); `app/tests/files.rs` (save, open, the prompt, the title); `mathcore/tests/properties.rs` (`printing_round_trips`).

Step 2 (save and open as command scripts), then E2 (a file is the editor's lines plus a settings section), which replaced it. Moved from ROADMAP.md word for word.

## Step 2: Save and open as command scripts ✅

The Python roadmap's Step 2, written in Rust (started before the coursework week was over:
it doesn't depend on it, and makes that week easier). A `.calc` file is the commands that
rebuild the document; opening one runs them through `commands::run`, the same code as the
command bar. Format and decisions as in the Python roadmap; how it landed here:

- [x] **2a. Command parsing.** `commands::run` was already pure (`(&Document, line) →
      Outcome`), so no `DocCommand` type yet (planned for Step 4, see below). The commands
      that do I/O are recognized
      by `commands::file_command(line) → Option<Result<FileCommand, usage>>` and run by
      the app. `undo`, `redo`, `new`, `open` and `save` inside a file are errors
      ("'save' only works in the command bar.").
- [x] **2b. `color #rrggbb`** (on `plot`, `contour` and bare equations; `every` before
      `color`) and **`set lorenz <param> <value> …`** (`update_simulation`; it now also
      refuses non-finite values). The palette is the Python one rounded to 8-bit channels
      (`rgb(0x5c, 0x9e, 0xfa)`), so every color a file can hold is exact.
- [x] **2c. `document::script`**: `to_script(&Document) → String` and
      `load_script(&Document, text) → Outcome<bool>`, both pure. Loading starts from
      `doc.blank()` (no objects, default view, same id counter, so ids stay unique across
      opens), keeps going after a bad line (`line N: …`, at most 20 listed), keeps only error
      messages, refuses a newer format or more than 10 000 lines without changing anything.
      Numbers are written as the shortest text that reads back exactly (`{x}` or `{x:e}`).
      Ranges kept while in 3D are written as `view xy`, the ranges, then `view 3d`.
      Tests (`document/tests/script.rs`): the example file both ways, round trips for every
      kind, color, interval, simulation parameter and view, line-numbered errors, the format
      check, and a **property test**: random typed command sequences → save → open → same
      document (`Document::same_content`, which ignores ids). Shown to fail on a planted
      precision bug and a planted view-order bug.
- [x] **2d. The app** (`crates/app/src/files.rs` is the only code that touches the disk;
      it opts out of the I/O bans function by function): `save [path]`, `open <path>`,
      `new`; a File menu with New (Ctrl+N), Open… (Ctrl+O), Save (Ctrl+S), Save As…
      (Ctrl+Shift+S) using the native dialog (`rfd`), filter `Calcutorium scenes (*.calc)`.
      A path without an extension gets `.calc`; quotes around a typed path are dropped.
      Saves go to `<file>.saving` first, then replace the file in one step. Files over 1 MB
      are refused. The window title is `name.calc — The Calcutorium`, with `*` while
      `to_script(doc)` differs from what was last saved. New, Open and closing the window
      with unsaved changes ask Save / Don't Save / Cancel (an egui modal, so it's tested).
      Opening is one undo step. `rusty-calc file.calc` opens a file at startup.
      UI tests: `crates/app/tests/files.rs`; the File menu and the prompt are in the `tour`
      screenshots.
- [x] **Review fixes** (found going over the decisions):
  - **Undo restores the file.** `Session` tracks *scenes*: every undo step since a file was
    opened (or `new`) belongs to one scene, and each scene has its file and its script as
    last saved. Open and New start a scene (`start_scene`); Save names the current scene's
    file (`mark_saved`); undo and redo carry the scene with the document. Before, opening
    `hw3`, then Ctrl+Z, then Ctrl+S wrote the previous scene into `hw3.calc`. Unsaved
    changes and the current file now live in `Session` (tested without a UI), not the app.
  - **Opening warns about lines a save drops**: comments (not the header), `show`/`help`,
    and lines with errors, once, with their line numbers. Keeping them through a save
    (a notebook rather than a snapshot) is a possible later design.
  - **Relative paths are relative to the current file's folder**, or Documents
    (`dirs::document_dir`, which follows a OneDrive-redirected folder) when there's no
    file. A path on the command line is relative to where the app started, as shells
    expect. The dialogs open in the same folder.
- [x] **2e. Docs**: README "Saving", HELP lists `color`, `set`, `save`, `open`, `new`.

Not saved (as in the Python plan): the camera, command history, running simulation state.
(Per-plot domains were never settable and were removed in M1; the 3D box, which `range`
sets in 3D, is saved.)

**Rule from here on:** anything new in the document must be reachable by a command and
written by `to_script`, or it isn't saved. The property test's command list
(`document/tests/script.rs`, `command()`) gets every new command.

#### E2 design (written 2026-11-22; decisions made the same day, at the end)

**The idea in one line:** a file *is* the editor's lines, written out as text, then a
marked section of the settings that aren't lines (the view, slider ranges). Saving writes
every line exactly as it stands (comments, blank lines and lines with errors included);
opening reads them back.

```text
# The Calcutorium, format 1
a = 2
z = x^2 + a*y^2
    plot color #5c9efa
    contour 5 color #fa7361 hidden
# problem 3: the tangent at (1, 2)
    tangent at (1, 2) color #66d980
plot y = sin(x) color #fac74d
z = f(x, q)
lorenz rho 20
# ---- settings ----
slider a 0 5 step 0.1
view xy
range x -5 5
```

**Writing** (`to_script`, pure):

1. The header, then every line in order: 4 spaces per indent level, then its text exactly
   as typed, then its style (below). Blank lines and comments as they are. A line with an
   error is written as it is, so nothing typed is ever lost (decision 7 of E1).
2. **A line's style is a suffix after its text**: ` color #rrggbb` on every line that
   draws (as format 1 already writes), and ` hidden` on a hidden one. Not on definitions,
   formula rows, comments or simulations, which have no dot.
3. **Then the settings section**: the marker line `# ---- settings ----`, a `slider` line
   per constant with a range set (by name; names are unique), then the view (`view …`,
   `range …`), written as today. Always written, even when empty of settings but the view.

**Opening** (`load_script`, pure):

1. The **last** line that is exactly the marker starts the settings section (so an
   earlier comment with the same text is just a comment). Every line before it is a line of
   the editor, in order; every line after it is a setting: `view`, `range` or `slider`,
   run as the command, anything else reported as an error with its line number and
   skipped. A file with no marker is all lines. (A settings line typed *in the editor*
   stays an error, as now: the editor holds only the math.)
2. A line's indent is its leading whitespace: none is 0, anything else is
   1 per 4 spaces, rounded up (a tab counts as 4), so a hand-written 2-space indent works.
3. The style suffix is taken off the end of a line (` hidden`, ` color #rrggbb`, in either
   order) into the line's style; the editor shows the rest. `hidden` becomes a reserved
   word so a formula can't end in it by accident. Comments are never touched.
4. Nothing is refused line by line: a bad line opens as a ⚠ line. The log says how many
   lines have errors ("3 lines have errors: 4, 9, 12"), instead of today's "won't be kept"
   warning, which goes away.
5. Whole-file refusals stay: a newer format, more than `MAX_LINES` lines.
6. Loading builds the lines first and reads them once (`Document::push_lines`).

**Files saved before E2** aren't specially supported (the user: the format is two days old
and only they have used it). They still open, with this loader: their plot and definition
lines (with `color #…`) work as they are; their `view`/`range`/`slider` lines (no marker)
and `add lorenz` / `set lorenz …` / `hide …` lines open as ⚠ lines to fix or delete by hand.
The header stays `format 1`.

**What becomes simpler:** "unsaved changes" already means "the file text would differ"
(`Session::has_unsaved_changes`), so it's now exact, comments and blank lines included. The
`Lost` warning and its kinds go away. `script_commands` goes away (the file is no longer a
list of commands); `Command` stays for the command bar.

**Tests first:** the example above both ways; every kind of line round-trips exactly
(text, indent, color, hidden, slider, view); bad lines survive a save; indentation rules
(tabs, 2 spaces, 8 spaces = indent 2 = ⚠); suffix rules (either order, comments untouched,
`hidden` reserved); the settings marker (last one wins, junk after it reported, no
marker = all lines); a newer format refused. **The round-trip property gets stronger:** random line edits → save → open →
the same lines (ids aside) and `to_script` unchanged, the first time it's exact rather than
"the same content". Stress: a 10 000-line file, hostile suffixes.

**Decisions** (the user's, 2026-11-22):

1. **Settings go in a marked section** at the end (chosen over "settings lines anywhere"):
   the marker is `# ---- settings ----`, the last one counts.
2. **The style suffix is trailing words**, ` color #rrggbb` and ` hidden` (as recommended;
   chosen over a bracket).
3. **The header stays `format 1`** (the user: nobody else uses the files, so don't fret).
4. **No special loading for older files** (the user: "it'll be fine dead"): see above.

- [x] **E3. The editor UI** (2026-11-22, on the `Editor` branch; the design is below). How
      it landed:
      - **Document actions for the keys** (pure, in `actions.rs`, tested in
        `document/tests/lines.rs`): `split_line` (Enter: the rest of the line becomes a new
        line with the same indent), `join_with_previous` (Backspace at the start: only that
        line goes, so its block then belongs to the line above, as in a text editor),
        `paste` (several lines become lines, indented like a file's: one shared
        `indent_of`, which the file loader now uses too), on `Document::splice` and
        `delete_line`.
      - **`app/src/editor_keys.rs`**: `edit_for(key, lines, caret) → Option<Edit>`, pure, 5
        unit tests. One refinement of the design: Backspace at the start of an *indented*
        line outdents it first (as code editors do); at the start of an unindented one it
        joins.
      - **`app/src/editor.rs`**: rows read from a snapshot of the document each frame; the
        gutter (number, dot: click hides, right click picks a color, as one undo step per
        pick; a painted ⚠, since egui's fonts have no ⚠ glyph and the tests caught the
        crash); the text box filled from the document every frame (typing applies live, as
        a gesture per line: one undo step); messages under the line: the error (red), the
        warning (yellow), a tangent's plane (grey). The editor's keys are taken before the
        text box sees them; a paste of several lines too. The empty slot after the last
        line becomes a line at its first character. Ctrl+Z / Ctrl+Y are the document's
        while the editor has focus.
      - **`app/src/interactive.rs`**: the sliders (from the old Definitions tab) and the
        Lorenz settings (from the old Simulations tab), each drag one undo step; the
        panel shows only when there's something to slide.
      - **The layout**: tabs Editor and View; the sidebar resizable (380 points to begin
        with, 240–900); the bottom panel is the command bar with the log under it, as tall
        as the bar until its top edge is dragged up. Gone: `plot_list.rs`,
        `definitions_panel.rs`, the Plots and Simulations panels, `layout.rs`, the add bar.
      - **The GPU cache** keeps the meshes of hidden plots (`MeshCache::end(keep)`).
      - Tests: the UI tests for the old panels became editor tests (typing in the empty
        line, Enter + Tab writing a formula and its drawing lines, Backspace removing an
        empty line, a live edit as one undo step (shown to fail with a new undo step per
        keystroke), errors under lines, a command showing up in its line, pasting, the
        dot, sliders, the Lorenz settings rewriting their line, the log hidden until the
        bar is pulled up); the tour has an editor screenshot (`tour_editor`) with every
        kind of mark. All tests, clippy and the 15 GPU screenshot tests pass; the images
        were looked at.
      - Known: a line longer than the sidebar is cut off at its edge (the sidebar widens,
        and the text box scrolls while you're in it).
