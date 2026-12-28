//! The viewport: draws the document with wgpu and turns mouse and keys into camera moves.
//!
//! It reads the document every frame and never changes it, with one exception: dragging
//! or zooming a 2D view whose ranges were fixed hands control back to the mouse, through
//! the `auto_range` action (as in the Python version).
//!
//! Controls:
//!   3D: drag orbits, scroll zooms, WASD moves, Tab toggles perspective/orthographic
//!   2D: drag pans, scroll zooms, hovering shows the values under the cursor
//!
//! Each frame, everything after collecting the input is pure (in `render`):
//!
//! ```text
//! egui input → render::Input → navigate → camera → frame → draw items + labels
//! ```
//!
//! ```text
//! cache    GPU meshes, rebuilt only when their draw item's signature changes
//! flows    flows of particles (5e2): which run, when they restart, play and pause
//! gpu      the only GPU code: pipelines, the offscreen texture, drawing, stepping flows
//! pictures maps run over a grid (G5): which run, when they restart and stop
//! overlay  the meshes' labels and axis names                       (egui painter)
//! focus    the hovered curve's marks (zeros, extrema, crossings)
//! legend   the 2D legend panel: header at the cursor, a row per plot
//! ```

mod cache;
mod flows;
mod focus;
mod gpu;
mod legend;
mod overlay;
mod pictures;

pub use flows::Flows;
pub use gpu::{Look, StepParams, method_index, shift_of};
pub use pictures::{ITERATIONS_PER_FRAME, MAX_PICTURE_POINTS, PictureBench, run_picture_on_gpu};

use std::collections::BTreeMap;

use document::{Gesture, ObjectId, Plane, Session, actions};
use eframe::egui::{self, Key, Rect, Sense};
use eframe::egui_wgpu;
use render::legend::{legend as read_legend, surface_legend};
use render::picking::{self, Move};
use render::pictures::{Picture, pictures};
use render::{
    Bounds, Camera, Cameras, Input, Region, SampleWindow, frame, frame_with_window, navigate, plane_point,
};

use cache::MeshCache;
use gpu::{FrameUniforms, Gpu, GpuFlow};
use overlay::PlaneToScreen;
use pictures::Pictures;

/// Scroll distance (in points) that counts as one notch.
const SCROLL_PER_NOTCH: f64 = 50.0;
/// Line width in points (so 3 physical pixels on a 1.5× display).
const LINE_WIDTH: f32 = 2.0;

pub struct Viewport {
    /// One camera per view mode: switching views picks another, never converts one.
    cameras: Cameras,
    /// The camera used last frame.
    camera: Camera,
    /// The 3D box, as drawn (`render::drawn_bounds`), the 3D camera was last framed on: when
    /// it changes (a `range` or `scale` command, undo, opening a file), the camera frames the
    /// new one.
    framed: Bounds,
    /// `None` without a GPU (UI tests that don't render): then only text is shown.
    gpu: Option<Gpu>,
    cache: MeshCache,
    /// The part of the 2D plane contours were last sampled over (`render::sample_window`):
    /// kept while the view stays inside it, so panning doesn't re-sample them.
    window: Option<SampleWindow>,
    /// The handle being dragged (a tangent plane's dot), and the gesture that makes the
    /// drag one undo step.
    held: Option<(ObjectId, Gesture)>,
    /// Where the viewport was last frame, to know whether the pointer is over it.
    rect: Option<Rect>,
    /// The flows of particles, stepped on the GPU in 3D (5e2).
    flows: Flows,
    /// The pictures of maps, run on the GPU in the xy view (G5).
    pictures: Pictures,
    /// Pictures shown besides the document's: the tests' (`hand_pictures`).
    handed: Vec<Picture>,
    /// The hovered curve's marks, kept while nothing they depend on changes.
    focus: focus::FocusMarks,
    contour_hover: focus::ContourHover,
    /// What the view showed last frame: the "+" menu writes a search's guards from it.
    shown: Option<Region>,
}

impl Viewport {
    pub fn new(render_state: Option<&egui_wgpu::RenderState>) -> Viewport {
        Viewport {
            cameras: Cameras::default(),
            camera: Camera::default(),
            framed: render::DEFAULT_BOUNDS, // what the default camera frames
            gpu: render_state.map(Gpu::new),
            cache: MeshCache::default(),
            window: None,
            held: None,
            rect: None,
            flows: Flows::default(),
            pictures: Pictures::default(),
            handed: Vec::new(),
            focus: focus::FocusMarks::default(),
            contour_hover: focus::ContourHover::default(),
            shown: None,
        }
    }

    /// Dragging a handle (a tangent plane's dot) instead of the camera. A press on one holds
    /// it until the button is let go: the plot follows the cursor, the whole drag is one
    /// undo step, and the camera stays put meanwhile. Hovering over one shows a hand.
    fn drag_handles(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        rect: Rect,
        session: &mut Session,
        input: &mut Input,
    ) {
        let (width, height) = (f64::from(rect.width()), f64::from(rect.height()));
        let to_view = |pos: egui::Pos2| (f64::from(pos.x - rect.left()), f64::from(pos.y - rect.top()));
        let pointer = response.interact_pointer_pos().or(response.hover_pos()).map(to_view);

        // a drag starts once the pointer has moved a little, so look where it was pressed
        let pressed_at = ui.input(|i| i.pointer.press_origin()).map(to_view);
        if response.drag_started_by(egui::PointerButton::Primary)
            && let Some(at) = pressed_at
        {
            let plan = frame(session.doc(), self.camera, width, height);
            if let Some(id) = picking::dot_at(session.doc(), &plan, at) {
                self.held = Some((id, session.begin_gesture()));
            }
        }
        match self.held {
            Some((id, gesture)) => {
                input.drag = (0.0, 0.0); // the camera stays put
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                if let Some(at) = pointer {
                    let plan = frame(session.doc(), self.camera, width, height);
                    let plot = session.doc().plot(id);
                    let tangent_point = plot.and_then(|p| p.tangent_plane()).map(|t| t.point.clone());
                    let position = plot.and_then(|p| p.position());
                    // only when it actually moved, so holding still doesn't fill the log
                    match picking::drag_to(session.doc(), &plan, id, at) {
                        Some(Move::TangentPoint(point)) if tangent_point.as_deref() != Some(&point[..]) => {
                            session.apply_in(gesture, |doc| actions::move_tangent_point(doc, id, &point));
                        }
                        Some(Move::TangentLine(u)) if tangent_point.as_deref() != Some(&[u][..]) => {
                            session.apply_in(gesture, |doc| actions::move_tangent_point(doc, id, &[u]));
                        }
                        Some(Move::Point(moved)) if position != Some(moved) => {
                            session.apply_in(gesture, |doc| actions::move_point(doc, id, moved));
                        }
                        Some(Move::TangentPoint(_) | Move::TangentLine(_) | Move::Point(_)) | None => {} // didn't move
                    }
                }
                // in 3D, the scroll wheel raises or lowers a held point (instead of zooming)
                let held_point = session.doc().plot(id).and_then(|p| p.position());
                if let (Some(p), Region::ThreeD(bounds), true) =
                    (held_point, frame(session.doc(), self.camera, width, height).region, input.scroll != 0.0)
                {
                    let lifted = picking::lifted(p, input.scroll, bounds);
                    if lifted != p {
                        session.apply_in(gesture, |doc| actions::move_point(doc, id, lifted));
                    }
                    input.scroll = 0.0;
                }
                if !response.dragged() {
                    self.held = None; // let go
                }
            }
            None => {
                let hovering = pointer.is_some_and(|at| {
                    let plan = frame(session.doc(), self.camera, width, height);
                    picking::dot_at(session.doc(), &plan, at).is_some()
                });
                if hovering {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                }
            }
        }
    }

    /// What the meshes drawn last frame say about how they were drawn, by plot (a contour's
    /// widened interval), for the editor to show under each plot's line. Empty without a GPU.
    pub fn notes(&self) -> BTreeMap<ObjectId, String> {
        let xy = matches!(self.shown, Some(Region::Plane { plane: Plane::Xy, .. }));
        let mut notes = self.cache.notes();
        let box_shown = matches!(self.shown, Some(Region::ThreeD(_)));
        notes.extend(self.pictures.notes(xy, box_shown));
        notes
    }

    /// The range of each axis the view shows (as of its last frame), for the "+" menu's
    /// search guards: in 3D the box's; in 2D the view's two axes, the third the box's. The
    /// box's alone before a 2D frame of the document's plane was drawn.
    pub fn shown_ranges(&self, doc: &document::Document) -> [(f64, f64); 3] {
        let bounds = doc.view().bounds();
        if let (Some(region @ Region::Plane { plane, .. }), Some(now)) = (self.shown, doc.view().plane())
            && plane == now
        {
            return render::shown_ranges(region, bounds);
        }
        bounds
    }

    /// The camera used last frame.
    pub fn camera(&self) -> Camera {
        self.camera
    }

    /// The flows of particles, and whether each is paused.
    pub fn flows(&self) -> &Flows {
        &self.flows
    }

    /// Play, pause and restart for each flow (the Interactive panel's buttons).
    pub fn flows_mut(&mut self) -> &mut Flows {
        &mut self.flows
    }

    /// Show these pictures as well as the document's: for the GPU tests
    /// (tests/pictures.rs), which try what no line writes.
    pub fn hand_pictures(&mut self, pictures: Vec<Picture>) {
        self.handed = pictures;
    }

    /// How many shaders the pictures have been built: for the GPU tests.
    pub fn picture_pipelines_built(&self) -> u64 {
        self.pictures.pipelines_built()
    }

    pub fn has_gpu(&self) -> bool {
        self.gpu.is_some()
    }

    /// Where the viewport was drawn last frame, in points.
    pub fn rect(&self) -> Option<Rect> {
        self.rect
    }

    /// Is the pointer over the viewport? (As of its last frame.)
    pub fn pointer_over(&self, ctx: &egui::Context) -> bool {
        match (self.rect, ctx.pointer_hover_pos()) {
            (Some(rect), Some(pos)) => rect.contains(pos),
            _ => false,
        }
    }

    /// Tab in 3D: perspective ↔ orthographic.
    pub fn toggle_projection(&mut self) {
        if let Camera::ThreeD(camera) = self.camera {
            self.camera = Camera::ThreeD(camera.with_projection_toggled());
            self.cameras = self.cameras.with(self.camera);
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, session: &mut Session) {
        let rect = ui.available_rect_before_wrap();
        let response = ui.allocate_rect(rect, Sense::click_and_drag());
        self.rect = Some(rect);
        if rect.width() < 1.0 || rect.height() < 1.0 {
            return;
        }
        let (width, height) = (f64::from(rect.width()), f64::from(rect.height()));

        // Clicking or dragging the view takes keyboard focus away from any text box, so
        // WASD moves the camera again (in the Python version, the view took focus on click).
        if response.clicked() || response.drag_started() {
            ui.ctx().memory_mut(|m| m.stop_text_input());
        }
        // framed on the box as drawn: a scale reframes the camera as a range does
        let bounds = render::drawn_bounds(session.doc().view().bounds(), session.doc().view().scales());
        if bounds != self.framed {
            self.cameras = self.cameras.with(Camera::ThreeD(self.cameras.three_d.framed(bounds)));
            self.framed = bounds;
        }
        let mut input = collect_input(ui, &response, rect);
        self.drag_handles(ui, &response, rect, session, &mut input);
        let navigated =
            navigate(self.cameras.for_view(session.doc().view(), width, height), &input, width, height);
        if navigated.took_control && session.doc().view().has_ranges() {
            session.apply(actions::auto_range); // the user took control of the 2D view
        }
        self.cameras = self.cameras.with(navigated.camera);
        self.camera = self.cameras.for_view(session.doc().view(), width, height);
        if input.forward != 0.0 || input.right != 0.0 {
            ui.ctx().request_repaint(); // keep moving while the key is held
        }

        let doc = session.doc();
        let plan = frame_with_window(doc, self.camera, width, height, self.window);
        self.window = plan.window;
        self.shown = Some(plan.region);
        // hover focus: the curve under the cursor is drawn again, brighter and wider (not
        // while a handle is being dragged); of a contour, the one level line under it
        let focused: Option<(ObjectId, Option<f64>)> = match plan.region {
            Region::Plane { plane, h_range, v_range } if self.held.is_none() => {
                response.hover_pos().and_then(|pos| {
                    let pixel = pos - rect.min;
                    let pixel = (f64::from(pixel.x), f64::from(pixel.y));
                    let cursor = plane_point(pixel, (width, height), h_range, v_range);
                    let points = ((h_range.1 - h_range.0) / width, (v_range.1 - v_range.0) / height);
                    render::focus::curve_under_cursor(doc.visible_plots(), plane, cursor, points)
                        .map(|id| (id, None))
                        .or_else(|| {
                            // a contour's level line, over the window its lines were drawn from
                            plan.window
                                .and_then(|window| {
                                    self.contour_hover.under_cursor(doc, window, cursor, points)
                                })
                                .map(|(id, level)| (id, Some(level)))
                        })
                })
            }
            Region::Plane { .. } | Region::ThreeD(_) => None,
        };
        let plan = match focused {
            Some((id, level)) => plan.with_focus(doc, id, level),
            None => plan,
        };

        let Some(gpu) = &mut self.gpu else {
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "No GPU: plots aren't drawn",
                egui::FontId::proportional(14.0),
                ui.visuals().weak_text_color(),
            );
            return;
        };

        // ---- meshes: build what changed, then draw everything in order ----
        let cache = &mut self.cache;
        cache.begin();
        for item in &plan.items {
            cache.prepare(gpu, item);
        }
        // a hidden plot keeps its mesh, so showing it again is instant
        let plots: std::collections::BTreeSet<render::Key> =
            doc.plots().map(|(id, _)| render::Key::Plot(id)).collect();
        cache.end(&plots);

        let ppp = ui.ctx().pixels_per_point();
        let size = [(rect.width() * ppp).round() as u32, (rect.height() * ppp).round() as u32];
        let (clip_lo, clip_hi) = clip(plan.region);
        let uniforms = FrameUniforms {
            view_proj: plan.view_proj.as_mat4().to_cols_array_2d(),
            eye: plan.eye.as_vec3().extend(1.0).to_array(),
            light: plan.light.as_vec3().extend(1.0).to_array(),
            viewport: [size[0] as f32, size[1] as f32],
            line_width: LINE_WIDTH * ppp,
            grid_alpha: 1.0,
            clip_lo,
            clip_hi,
            scale: plan.scale.as_vec3().extend(1.0).to_array(),
        };
        let entries: Vec<_> = plan.items.iter().filter_map(|item| cache.entry(item.key)).collect();
        let meshes: Vec<_> = entries.iter().filter_map(|e| e.mesh.as_ref()).collect();
        // flows of particles: in the 3D box, or in a 2D view's sampling window
        let space = match (plan.region, plan.window) {
            (Region::ThreeD(bounds), _) => render::flow::Space::ThreeD(bounds),
            (Region::Plane { .. }, Some(window)) => render::flow::Space::Plane(window),
            (Region::Plane { .. }, None) => unreachable!("a 2D frame plan has its sampling window"),
        };
        self.flows.sync(gpu, &render::flow::flows(doc, space));
        if self.flows.moving() {
            ui.ctx().request_repaint(); // time moves by itself
        }
        // pictures of maps: in the xy view only
        let xy = matches!(plan.region, Region::Plane { plane: Plane::Xy, .. });
        let mut wanted = pictures(doc);
        wanted.extend(self.handed.iter().cloned());
        self.pictures.sync(gpu, &wanted);
        if xy && self.pictures.running() {
            ui.ctx().request_repaint(); // the picture sharpens over a few frames
        }
        let picture_frames = if xy { self.pictures.frame() } else { Vec::new() };
        let flow_frames = self.flows.frame(ppp);
        let texture = gpu.render(size, &uniforms, &meshes, &flow_frames, &picture_frames);
        drop(flow_frames);
        drop(picture_frames);
        let uv = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        ui.painter().image(texture, rect, uv, egui::Color32::WHITE);

        // ---- text on top ----
        let painter = ui.painter_at(rect);
        // the hovered curve's marks, whose labels are placed with the meshes'
        let marks: &[render::focus::Mark] = match (plan.region, focused) {
            (Region::Plane { plane, h_range, v_range }, Some((id, _))) => {
                self.focus.marks(doc, id, plane, h_range, v_range)
            }
            (Region::Plane { .. } | Region::ThreeD(_), _) => &[],
        };
        let mark_labels: Vec<render::Label> = match plan.region {
            Region::Plane { plane, .. } => marks.iter().map(|m| m.text_in(plane)).collect(),
            Region::ThreeD(_) => Vec::new(),
        };
        let labels = entries.iter().flat_map(|e| &e.labels).chain(&mark_labels);
        overlay::labels(&painter, rect, &plan, labels);
        match plan.region {
            Region::Plane { plane, h_range, v_range } => {
                overlay::axis_names(&painter, rect, plane);
                // the legend: values at the cursor, or only the formulas when it's off the view
                let cursor = response.hover_pos().map(|pos| {
                    let pixel = pos - rect.min;
                    let point = plane_point(
                        (f64::from(pixel.x), f64::from(pixel.y)),
                        (width, height),
                        h_range,
                        v_range,
                    );
                    let step = ((h_range.1 - h_range.0) / width).min((v_range.1 - v_range.0) / height);
                    (point, step)
                });
                // only what this view draws: not a helix in an xy view (a plot with a mesh
                // or a dot, or a flow, which the GPU draws without one)
                let drawn = doc.visible_plots().filter(|(id, plot)| {
                    matches!(plot.kind(), document::PlotKind::Particles)
                        || plot.orbit_of().is_some_and(|run| run.picture().is_some())
                        || plot.coloring_of().is_some()
                        || cache
                            .entry(render::Key::Plot(*id))
                            .is_some_and(|e| e.mesh.is_some() || !e.labels.is_empty())
                });
                let panel = read_legend(drawn.map(|(_, p)| p), plane, cursor);
                legend::markers(&painter, PlaneToScreen { rect, h_range, v_range }, &panel);
                legend::legend(&painter, rect, &panel, doc);
                if let Some((id, _)) = focused {
                    let color = doc.plot(id).map_or([1.0; 3], document::Plot::color);
                    focus::paint(&painter, PlaneToScreen { rect, h_range, v_range }, marks, color);
                }
            }
            // only surfaces have a legend in 3D: each one's row, and the values at the point
            // of one under the cursor
            Region::ThreeD(_) => {
                let surfaces = || {
                    doc.visible_plots().filter(|(id, plot)| {
                        (matches!(plot.kind(), document::PlotKind::Surface { .. })
                            || plot.coloring_of().is_some())
                            && cache.entry(render::Key::Plot(*id)).is_some_and(|e| e.mesh.is_some())
                    })
                };
                let picked = response.hover_pos().and_then(|pos| {
                    let pixel = pos - rect.min;
                    picking::value_under(surfaces(), &plan, (f64::from(pixel.x), f64::from(pixel.y)))
                });
                if let Some(point) = picked
                    && let Some((x, y)) = plan.world_to_screen(point.on)
                    && let Some(plot) = doc.plot(point.id)
                {
                    legend::dot(&painter, rect.min + egui::vec2(x as f32, y as f32), plot.color());
                }
                legend::legend(&painter, rect, &surface_legend(surfaces(), picked), doc);
            }
        }
        // why a flow can't run (its starting cloud refused), in any view, or a picture
        let mut problems = self.flows.problems();
        if xy {
            problems.extend(self.pictures.problems());
        }
        if !problems.is_empty() {
            painter.text(
                rect.left_bottom() + egui::vec2(10.0, -10.0),
                egui::Align2::LEFT_BOTTOM,
                problems.join("\n"),
                egui::FontId::proportional(13.0),
                ui.visuals().weak_text_color(),
            );
        }
    }
}

/// Particles at `starts` stepped `frames` times by `rates` (mathcore's WGSL) on the GPU, and
/// read back: for the GPU tests (tests/flows.rs), which compare the GPU's stepping with
/// mathcore's (gpu-compute.md, rule 2). `step.t` is the first frame's time; each frame
/// moves it on by `steps × dt`, writes the next trail slot and shifts which start a
/// particle that leaves takes (as `Flows` does). Returns
/// the states, then the trails (`trail` positions per particle; none for 0).
pub fn step_on_gpu(
    render_state: &egui_wgpu::RenderState,
    rates: &str,
    constants: &[f64],
    starts: &[[f32; 4]],
    step: StepParams,
    frames: usize,
    trail: u32,
) -> (Vec<[f32; 4]>, Vec<[f32; 4]>) {
    let gpu = Gpu::new(render_state);
    let flow = gpu.flow(rates, constants, starts, trail);
    for frame in 0..frames {
        let t = step.t + frame as f32 * step.dt * step.steps as f32;
        let head = ((frame + 1) % trail.max(1) as usize) as u32;
        gpu.step_now(&flow, StepParams { t, head, shift: shift_of(frame as u64 + 1), ..step });
    }
    (gpu.read_states(&flow), gpu.read_trails(&flow))
}

/// A flow on the GPU for measuring it (5e4, front G's G3: tests/perf.rs keeps the clock;
/// nothing here reads one).
pub struct FlowBench {
    gpu: Gpu,
    flow: GpuFlow,
}

impl FlowBench {
    pub fn new(
        render_state: &egui_wgpu::RenderState,
        rates: &str,
        starts: &[[f32; 4]],
        trail: u32,
    ) -> FlowBench {
        let gpu = Gpu::new(render_state);
        let flow = gpu.flow(rates, &[], starts, trail);
        FlowBench { gpu, flow }
    }

    /// Submit one frame of stepping.
    pub fn step(&self, step: StepParams) {
        self.gpu.step_now(&self.flow, step);
    }

    /// Wait until the GPU has done everything submitted.
    pub fn wait(&self) {
        self.gpu.wait_idle();
    }

    /// Draw one frame of the particles (stepped first when `step` is given) into a texture of
    /// `size` physical pixels, the box filling the view, 4× multisampled like the app's, and
    /// wait for it.
    pub fn draw(&mut self, size: [u32; 2], step: Option<StepParams>, look: Look) {
        // the box (x −30..30, y −30..30, z 0..60) scaled onto clip space, looking down z
        let view_proj = [
            [1.0 / 30.0, 0.0, 0.0, 0.0],
            [0.0, 1.0 / 30.0, 0.0, 0.0],
            [0.0, 0.0, 1.0 / 60.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ];
        let uniforms = FrameUniforms {
            view_proj,
            eye: [0.0, 0.0, -100.0, 1.0],
            light: [0.0, 0.0, -100.0, 1.0],
            viewport: [size[0] as f32, size[1] as f32],
            line_width: LINE_WIDTH,
            grid_alpha: 1.0,
            clip_lo: [-f32::MAX, -f32::MAX, -f32::MAX, 0.0],
            clip_hi: [f32::MAX, f32::MAX, f32::MAX, 0.0],
            scale: [1.0; 4],
        };
        let frames = [gpu::FlowFrame { flow: &self.flow, step, look }];
        let _ = self.gpu.render(size, &uniforms, &[], &frames, &[]);
        self.gpu.wait_idle();
    }

    /// New rates, compiled into a new pipeline: what a slider tick costs (`Flows::sync`).
    pub fn set_rates(&mut self, rates: &str) {
        self.gpu.set_rates(&mut self.flow, rates);
    }
}

/// What the mouse and keys did over the view since the last frame. The only egui-specific
/// part of navigation: `render::navigate` takes it from here.
fn collect_input(ui: &egui::Ui, response: &egui::Response, rect: Rect) -> Input {
    let delta = response.drag_delta();
    let drag = if response.dragged_by(egui::PointerButton::Primary) {
        (f64::from(delta.x), f64::from(delta.y))
    } else {
        (0.0, 0.0)
    };
    let scroll = if response.hovered() {
        f64::from(ui.input(|i| i.smooth_scroll_delta.y)) / SCROLL_PER_NOTCH
    } else {
        0.0
    };
    let pointer =
        response.hover_pos().map(|pos| (f64::from(pos.x - rect.left()), f64::from(pos.y - rect.top())));
    let keys = response.hovered() && !ui.ctx().egui_wants_keyboard_input();
    let held = |key| keys && ui.input(|i| i.key_down(key));
    let axis = |plus, minus| f64::from(i8::from(held(plus)) - i8::from(held(minus)));
    Input {
        pointer,
        drag,
        scroll,
        forward: axis(Key::W, Key::S),
        right: axis(Key::D, Key::A),
        seconds: f64::from(ui.input(|i| i.stable_dt)),
    }
}

/// The box the shaders cut off at: the 3D box, or nothing in 2D.
fn clip(region: Region) -> ([f32; 4], [f32; 4]) {
    match region {
        Region::ThreeD(bounds) => {
            let corner = |pick: fn((f64, f64)) -> f64| {
                [pick(bounds[0]) as f32, pick(bounds[1]) as f32, pick(bounds[2]) as f32, 0.0]
            };
            (corner(|(lo, _)| lo), corner(|(_, hi)| hi))
        }
        Region::Plane { .. } => ([-f32::MAX, -f32::MAX, -f32::MAX, 0.0], [f32::MAX, f32::MAX, f32::MAX, 0.0]),
    }
}
