# GPU compute

Status: front opened 2026-11-25; G1–G3 built (with Steps 5e1, 5e2, 5e4); G4 built 2026-11-28 · Front: G · Touches: mathcore (numeric/wgsl.rs: text only), app (viewport/gpu.rs, the only GPU code; flows), tests (naga in the app's)
Dates: front opened 2026-11-25 (the user's call)
Checked by: `app/tests/flows.rs` (the GPU against `step_all`, run with `--ignored`), `wgsl.rs` (naga accepts every text), `perf.rs` (measured, not checked); `mathcore/tests/flow.rs`, `ode.rs`; `render/tests/flow.rs`; `app/tests/ui.rs` and `screens.rs` (the viewport running flows).

The GPU as a calculator, not only a screen: work the GPU computes and hands back to be
drawn (particles stepped per frame, first), as opposed to the drawing the viewport has
always done. Step 5e (`odes.md`, decision 6) brought it: the CPU couldn't step 100,000
particles a frame (930 ms in a debug build), so mathcore writes the rates as WGSL and a
compute shader steps them. This front holds what every GPU computation shares; the
features built on it stay on their own fronts (5e's particles are front S, in `odes.md`).

## Rules (from 5e's decisions; they hold for every GPU computation)

1. **mathcore writes text, never GPU types.** What a shader computes comes from mathcore
   as WGSL (pure: an `Expr` or a compiled tree in, a `String` out). mathcore keeps no
   dependencies and no wgpu; the app is still the only GPU code.
2. **Every GPU computation has a CPU reference, and a test comparing them.** The GPU is a
   second home for math that already has one in mathcore (the RK formulas: `numeric/ode.rs`
   and the WGSL template), so a GPU test (ignored, like the screenshots) runs both and
   compares them within f32's precision. A change to one home changes the other.
3. **Every text mathcore writes is valid WGSL**, checked by naga (the validator wgpu runs)
   in the app's tests, over every function and kind of node.
4. **The GPU computes in f32, and agrees with the evaluator where it can.** Where WGSL
   leaves a value undefined (log(−1), pow of a negative base), helpers make it NaN, as
   the evaluator has it; NaN and ∞ are tested on the bits. What the GPU can't compute
   (gamma, erf, besselJ, integrals) is refused with a message naming it, and the CPU
   pictures of the same thing still draw.
5. **Bounded like everything else**: the text's length (`MAX_WGSL_NODES`), the particle
   count (`MAX_PARTICLES`), and the work per frame (a GPU budget, measured: 5e4).

## Steps

- [x] **G1. Rates as WGSL** (built as Step 5e1, 2026-11-25; `odes.md`, "5e1 as built"):
      `OdeSystem::wgsl_rates()`, the `rc_` helpers, naga's check in the app's tests.
- [x] **G2. The compute pipeline** (built with Step 5e2, 2026-11-25; `odes.md`, "5e2 as built"): a flow's buffers (states, starting
      points), the stepping template (Euler, RK2, RK4) with the rates pasted in, a pass
      per step, rebuilt when the rates' text changes; the GPU-against-`step_all` tests.
- [x] **G3. A GPU budget** (with Step 5e4, 2026-11-26; "G3 as built" below): frame times at 100,000 and 1,000,000 particles
      in a debug build; the per-frame work limit set from them.

## Candidates, not decided

Other work that could move to the GPU once G2 exists, each to be weighed by measuring
first, as 5e was:

- Sampling surfaces and contours (`sampling.rs`) when a slider drags.
- A restricted surface's ∫∫, ~75 ms in a debug build, which makes slider drags stutter
  (`multivariable.md`, M6d; front U).
- Shared subexpressions in the WGSL text, if a long rate is slow (5e1 writes one `let` per
  node).

## G2 as built (2026-11-25, with Step 5e2)

The details are in `odes.md`, "5e2 as built". For this front:

- `GpuFlow` (viewport/gpu.rs): three buffers per flow: the states (stepped in place, and
  drawn straight from it, so nothing is copied back to the CPU), the starting points, the
  frame's parameters; and a compute pipeline compiled from mathcore's rates followed by
  `flow.wgsl`. New rates rebuild only the pipeline; a restart with the same count rewrites
  the buffers, any other rebuilds them.
- One compute pass a frame per flow, before the render pass, in the same submission; 256
  particles a workgroup (1,000,000 particles is 3,907 workgroups, under the 65,535 limit).
- Rule 2 holds: `tests/flows.rs` steps on the GPU and compares with `step_all`, through
  `viewport::step_on_gpu` (a hook that creates a flow, steps it and reads it back), with
  the app's own device from the test harness.
- Shader compile errors would panic in wgpu; none can come from mathcore's text (naga
  checks every kind it writes, now with the template after it), so no error scope yet.

## G3 as built (2026-11-26, with Step 5e4)

The budget, measured (`odes.md`, "5e4 as built"; `crates/app/tests/perf.rs`): stepping is
cheap at every bound (1,000,000 particles: under 3 ms a step even with the longest rates);
drawing is what costs (1,000,000: 2 ms on the RTX 5070, 21 ms on the Intel GPU), and
compiling a shader grows much faster than its text (5–8 s at 9,556 lets). No per-frame
work limit was added; the counts bound it. The user kept `MAX_WGSL_NODES` at 10,000.

- [x] **G4. Constants as uniforms** (2026-11-28; "G4 as built" below): a slider's constant
      read from a buffer the shader binds, not inlined into the WGSL, so dragging a slider
      never recompiles (it was 8 ms a tick for Lorenz, seconds for long rates). mathcore's
      writer takes the names to leave as inputs; the viewport writes their values when
      they change.
- Found: egui_kittest renders on a software rasterizer by default; measurements use
  eframe's own setup to get the GPU the app gets.

## G4 as built (2026-11-28)

**The user's choice:** every defined constant the rates use is an input, directly
(`x' = sigma*(y - x)`) or inside a defined function (`f(u) = a*u`, then `y' = f(y)`), not
only the ones typed in the system, so no slider drag recompiles. Constants worked out from
others (`k = 2*a`) are inputs with their own values.

```text
text + Definitions ──parse_with──────────────▶ rates, values in   → curves, arrows, step_all
                   ──parse_naming_constants──▶ rates, names left  → particles' WGSL
                                               + [(name, value)]    + the values
WGSL:  constant i is rc_constants[i]   (flow.wgsl: @binding(4), array<f32>, read only)
drag:  the same text (no new pipeline) → Flows::sync → Gpu::set_constants (a buffer write)
```

- mathcore: working out has a `Constants` mode, `Values` (as always) or `Names`
  (`work_out.rs`); `Definitions` keeps each function's body twice, with its constants'
  values and with their names (`Resolved::Function::naming_constants`). `OdeSystem` reads
  its rates both ways (`NamedRates`: the rates, and the constants they use with their
  values, in name order); `particle_flow` compiles the named ones with inputs (t, state,
  constants) and `ParticleFlow::constants()` gives the values. `OdeSystem::wgsl_rates`
  still writes values in (the tests and perf use it as before).
- The writer (`numeric/wgsl.rs`) takes the compiled rates and how many constants follow the
  inputs: slot i past the state is `rc_constants[i]`. The template declares the array, so
  mathcore's text names it but binds nothing (rule 1).
- The app: one more storage buffer per flow, room for `MAX_DEFINITIONS` f32s, so a new set
  of constants never rebuilds the bind group. `render::flow::Flow` carries the values;
  `Flows::sync` writes them when they change, and after a restart.
- Fallback: when reading with names fails where values don't (`expand((y + a + b + c +
  d)^12)` grows past expand's 5000 terms with symbols, not with numbers), the system keeps
  the values in its text, as before: the line still works, and only that line recompiles
  on a drag.
- Tests: mathcore's `tests/flow.rs` (the text is the same for new values; through
  functions and constants; in the plane; the fallback); a property
  (`constants_as_names_mean_their_values`: given the values as inputs, the named reading
  evaluates as the inlined one; a planted bug fails it); naga on rates with constants plus
  the template (`tests/wgsl.rs`); rule 2 on the GPU (`tests/flows.rs`,
  `constants_read_from_their_buffer_step_as_their_values_do`, Lorenz with ρ = 28 and 15.5
  against `step_all`; constants written reversed fail it); render's `tests/flow.rs` now
  asserts a ρ drag keeps the text and changes the constants.
- Measured (`perf.rs`, `a_slider_tick_in_the_app`, RTX 5070, debug): the Lorenz preset
  playing, 3.9 ms a frame still and 6.0 ms a frame with ρ moved every frame; the extra
  2 ms is the document read again, not the GPU. Before G4 each tick also compiled a
  pipeline: 8.4 ms for Lorenz, 6.4 s for the longest rates.
- Not changed: a plot's `Plot` still holds values (curves, arrows and slopes are sampled on
  the CPU, where values are what they need).
