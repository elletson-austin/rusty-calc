# rusty-calc

The Calcutorium, rewritten in Rust (eframe + wgpu). A personal math workbench that grows with
a math degree. The Python version in `../the-calcutorium` is the reference: its DESIGN.md
explains the vision and principles, and they all carry over. **ROADMAP.md is the port plan**:
work through it in order and tick boxes as steps finish.

## Commands

- Run all tests: `cargo test`
- Lint (must be clean): `cargo clippy --all-targets -- -D warnings`
- Format: `cargo fmt`
- One test file: `cargo test -p mathcore --test calculus`
- Stress the property tests: `PROPTEST_CASES=20000 cargo test --release --test properties`

"Done" means all three are clean: `cargo fmt`, clippy with `-D warnings`, `cargo test`.

## Architecture (crates; dependencies only point down)

```
rusty-calc  (binary)  eframe app: panels, command bar, viewport.        [planned]
render                meshes + readout (pure), camera, wgpu renderer.   [planned]
document              Document (one immutable value), pure actions,     [planned]
                      commands (text → action), undo history.
mathcore              Pure math: parse, diff, simplify, compile,        [done]
                      sample, contours. No dependencies.
```

## Rules

- **mathcore is pure.** Same input → same output. No state, no I/O, no UI or GPU types.
  Every input is an explicit parameter (`diff(expr, var)`, never guess the variable).
  Functions take `&Expr` and return new trees.
- **Bad user input is a `MathError`, never a panic.** Panics (`expect`, `assert!`,
  `unreachable!`) are only for bugs in our own code, with a message saying which invariant broke.
- **Make bad states unrepresentable.** Prefer an enum variant over a string or a runtime
  check (`Expr::Integrate { var: String, .. }`, not a call with an arbitrary 2nd argument).
  Match exhaustively on our own enums: no `_ =>` arm that would hide a newly added variant.
- **Keep it easy to picture.** Plain owned data and `Clone`. No `Rc`/`RefCell`, no lifetimes
  on public structs, no trait objects or generics unless a second real use exists. If a
  design needs them, stop and ask.
- **No `unsafe`** (forbidden in the workspace lints).
- **Tests first for math.** Any change to `mathcore` (and later `render`'s meshes) gets a
  test. New invariants get a property test in `crates/mathcore/tests/properties.rs`.
- **Same behavior as the Python version** unless ROADMAP.md lists the difference.
- Edit files with the Edit/Write tools, not PowerShell string replacement (it corrupts UTF-8
  like `×` and `→`).

## Adding things

- New one-argument math function: a `Func` variant in `expr.rs`, plus its entry in
  `Func::ALL` and `name()`. The compiler then points at the two other places to update:
  `derivative_of` in `calculus.rs` and `apply` in `compile.rs`. Add a finite-difference
  case to `derivatives_match_finite_differences`.
