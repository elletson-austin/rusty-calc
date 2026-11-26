# GPU compute

Status: front opened 2026-11-25; G1–G3 built (with Steps 5e1, 5e2, 5e4); G4 planned · Front: G · Touches: mathcore (numeric/wgsl.rs: text only), app (viewport/gpu.rs, the only GPU code; flows), tests (naga in the app's)
Dates: front opened 2026-11-25 (the user's call)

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

- [ ] **G4. Constants as uniforms**: a slider's constant read from a buffer the shader
      binds, not inlined into the WGSL, so dragging a slider never recompiles (today
      8 ms a tick for Lorenz, seconds for long rates). mathcore's writer would take the
      names to leave as inputs; the viewport writes their values each frame.
- Found: egui_kittest renders on a software rasterizer by default; measurements use
  eframe's own setup to get the GPU the app gets.
