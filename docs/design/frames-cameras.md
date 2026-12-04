# Frame plan and cameras as data

Status: built · Front: — · Touches: render (frame.rs, camera.rs), document (view.rs)
Dates: Step 3, built before 2026-11-21
Checked by: `render/tests/frame.rs`, `camera.rs`, `navigation.rs`, `meshes.rs` (what `frame` and the cameras give for a document); `app/tests/screens.rs` (the pixels, run with `--ignored`).

Moved from ROADMAP.md word for word.

## Step 3: Frame plan and cameras as data ✅

The Python roadmap's Step 3. Half of it was already true here: cameras were values since
P2 (3a), the viewport has redrawn only when something happens since P4 (3f), and 3D was
restored after a 2D view since P6. What was left was making the viewport just execute
a plan:

- [x] **3b. One camera per view mode.** `render::Cameras` holds a 3D camera and one per
      plane; `for_view(view)` picks the one for the document's view (fitted when both
      in-plane ranges are fixed), `with(camera)` stores one back. Switching views never
      converts a camera, so every view comes back the way you left it, and a plane you
      haven't visited starts from its default. The app's `cameras.rs` (`camera_for`,
      `last_3d`) is gone. Tests: the Python plan's regression (`range x -5 5` in xy, then
      3D has the default distance), each view restored, fixed ranges fit, one range
      doesn't (`render/tests/navigation.rs`, and end to end in `app/tests/ui.rs`).
- [x] **3c. `render::navigate(camera, &Input, width, height) → Navigated { camera,
      took_control }`.** The viewport turns egui's input into an `Input` (pointer, drag,
      scroll notches, WASD, seconds) in `collect_input`; everything after that is pure.
      Non-finite input is ignored and WASD's time step is capped at 0.1 s. Tests: orbit,
      3D zoom, WASD speed and directions, WASD does nothing in 2D, pan, `took_control`,
      hostile input.
- [x] **3d. Zoom toward the cursor in 2D** (`Camera2D::zoomed_at`): the world point under
      the mouse stays put, to 1e-9, for every plane, at the corners, and when the zoom
      hits its limit. 3D zoom stays toward the orbit center. Shown to fail on two planted
      bugs (no shift; shift from the unclamped factor).
- [x] **3e. Labels in meshes; `render::frame`.** `Mesh` is now `{ shape: Shape, labels:
      Vec<Label> }`, with `Shape::{Lines, Triangles, Grid}`. `grid_mesh` returns its
      numbers as `Label`s on the bottom and left edges (`GridLabels` is gone); in 2D,
      `plot_mesh` labels line meshes at their last vertex (the cache's `anchor` is gone).
      `frame(doc, camera, w, h) → Frame { view_proj, eye, region, items, size }` lists
      `DrawItem { key, signature }`s; `Signature::build()` makes the mesh, so the cache
      needs no closures. `Frame::world_to_screen` places labels (it works in 3D too, though
      plots are still only labelled in 2D, as in Python). Tests: grid labels are major
      lines only and sit on the edges, curve and contour labels at the last vertex, none in
      3D, `frame` gives axes in 3D and a grid in 2D, a surface in 2D builds nothing, fixed
      ranges map to the view's corners, grid labels land on their lines.

Done-when checks: `grep -rn "GridLabels\|anchor" crates/app` finds nothing; no camera
method mutates; `navigate` and `frame` are tested; the regression test passes; zoom
follows the cursor in 2D; the app doesn't repaint while idle (since P4).
