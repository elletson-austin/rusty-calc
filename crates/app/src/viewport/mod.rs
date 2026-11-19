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
//! ```text
//! cameras  document view + current camera → the camera to use          (pure)
//! cache    GPU meshes, rebuilt only when their plot or region changes
//! gpu      the only GPU code: pipelines, the offscreen texture, drawing
//! overlay  grid numbers, axis names, plot labels, the hover readout    (egui painter)
//! ```

mod cache;
mod cameras;
mod gpu;
mod overlay;

use document::{Session, actions};
use eframe::egui::{self, Key, Rect, Sense};
use eframe::egui_wgpu;
use render::{Camera3D, Region, axes_mesh, grid_mesh, plane_point, plot_mesh, readout};

use cache::{Built, Key as MeshKey, MeshCache, Signature};
pub use cameras::{Camera, camera_for};
use gpu::{FrameUniforms, Gpu};
use overlay::PlaneToScreen;

/// One scroll "notch" zooms by this factor.
pub const ZOOM_STEP: f64 = 1.1;
/// Scroll distance (in points) that counts as one notch.
const SCROLL_PER_NOTCH: f64 = 50.0;
/// WASD speed in 3D, world units per second.
pub const MOVE_SPEED: f64 = 20.0;
const AXES_LENGTH: f64 = 10.0;
/// Line width in points (so 3 physical pixels on a 1.5× display).
const LINE_WIDTH: f32 = 2.0;
/// Above the scene (z up), a little to the side.
const LIGHT: [f32; 4] = [20.0, 10.0, 40.0, 1.0];

pub struct Viewport {
    pub camera: Camera,
    /// The 3D camera as it was last used, restored when coming back from a 2D view.
    last_3d: Camera3D,
    /// `None` without a GPU (UI tests that don't render): then only text is shown.
    gpu: Option<Gpu>,
    cache: MeshCache,
    /// Where the viewport was last frame, to know whether the pointer is over it.
    rect: Option<Rect>,
}

impl Viewport {
    pub fn new(render_state: Option<&egui_wgpu::RenderState>) -> Viewport {
        Viewport {
            camera: Camera::default(),
            last_3d: Camera3D::default(),
            gpu: render_state.map(Gpu::new),
            cache: MeshCache::default(),
            rect: None,
        }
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
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, session: &mut Session) {
        let rect = ui.available_rect_before_wrap();
        let response = ui.allocate_rect(rect, Sense::click_and_drag());
        self.rect = Some(rect);
        if rect.width() < 1.0 || rect.height() < 1.0 {
            return;
        }

        self.camera = camera_for(session.doc().view(), self.camera, self.last_3d);
        self.handle_input(ui, &response, session, rect);
        // input may have changed the view
        self.camera = camera_for(session.doc().view(), self.camera, self.last_3d);
        if let Camera::ThreeD(camera) = self.camera {
            self.last_3d = camera;
        }

        let doc = session.doc();
        let (width, height) = (f64::from(rect.width()), f64::from(rect.height()));
        let (view, projection, eye, region) = match self.camera {
            Camera::ThreeD(c) => {
                (c.view_matrix(), c.projection_matrix(width, height), c.position(), Region::ThreeD)
            }
            Camera::Flat(c) => {
                let (h_range, v_range) =
                    doc.view().fixed_ranges().unwrap_or_else(|| c.visible_ranges(width, height));
                let projection = c.projection_matrix(width, height, Some((h_range, v_range)));
                (
                    c.view_matrix(),
                    projection,
                    c.position(),
                    Region::Plane { plane: c.plane, h_range, v_range },
                )
            }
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
        let mut keys = Vec::new();
        let mut grid_labels = None;
        match region {
            Region::ThreeD => {
                cache.prepare(gpu, MeshKey::Axes, Signature::Axes, || Built::Mesh(axes_mesh(AXES_LENGTH)));
                keys.push(MeshKey::Axes);
            }
            Region::Plane { plane, h_range, v_range } => {
                let (vertices, labels) = grid_mesh(plane, h_range, v_range, 5);
                grid_labels = Some(labels);
                let signature = Signature::Grid { plane, h_range, v_range };
                cache.prepare(gpu, MeshKey::Grid, signature, || Built::Grid(vertices));
                keys.push(MeshKey::Grid);
            }
        }
        for (id, plot) in doc.plots() {
            let signature = Signature::Plot { plot: Box::new(plot.clone()), region };
            cache.prepare(gpu, MeshKey::Plot(id), signature, || {
                plot_mesh(plot, region).map_or(Built::Nothing, Built::Mesh)
            });
            keys.push(MeshKey::Plot(id));
        }
        cache.end();

        let ppp = ui.ctx().pixels_per_point();
        let size = [(rect.width() * ppp).round() as u32, (rect.height() * ppp).round() as u32];
        let frame = FrameUniforms {
            view_proj: (projection * view).as_mat4().to_cols_array_2d(),
            eye: eye.as_vec3().extend(1.0).to_array(),
            light: LIGHT,
            viewport: [size[0] as f32, size[1] as f32],
            line_width: LINE_WIDTH * ppp,
            grid_alpha: 1.0,
        };
        let meshes: Vec<_> = keys.iter().filter_map(|k| cache.entry(*k)?.mesh.as_ref()).collect();
        let texture = gpu.render(size, &frame, &meshes);
        let uv = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        ui.painter().image(texture, rect, uv, egui::Color32::WHITE);

        // ---- text on top ----
        let painter = ui.painter_at(rect);
        match (region, grid_labels) {
            (Region::Plane { plane, h_range, v_range }, Some(labels)) => {
                let map = PlaneToScreen { rect, h_range, v_range };
                overlay::grid_labels(&painter, map, plane, &labels);
                let anchored: Vec<_> = doc
                    .plots()
                    .filter_map(|(id, plot)| {
                        let anchor = cache.entry(MeshKey::Plot(id))?.anchor?;
                        Some((plot.text().to_string(), plot.color(), anchor))
                    })
                    .collect();
                overlay::plot_labels(&painter, map, plane, &anchored);
                if let Some(pos) = response.hover_pos() {
                    let pixel = pos - rect.min;
                    let point = plane_point(
                        (f64::from(pixel.x), f64::from(pixel.y)),
                        (width, height),
                        h_range,
                        v_range,
                    );
                    let step = ((h_range.1 - h_range.0) / width).min((v_range.1 - v_range.0) / height);
                    let lines = readout(doc.plots().map(|(_, p)| p), plane, point, step);
                    overlay::readout(&painter, map, &lines);
                }
            }
            _ => {
                if doc.lorenz().is_some() {
                    painter.text(
                        rect.left_bottom() + egui::vec2(10.0, -10.0),
                        egui::Align2::LEFT_BOTTOM,
                        "The Lorenz attractor isn't drawn yet: it returns with ODE systems (Python roadmap Step 5).",
                        egui::FontId::proportional(13.0),
                        ui.visuals().weak_text_color(),
                    );
                }
            }
        }
    }

    fn handle_input(&mut self, ui: &egui::Ui, response: &egui::Response, session: &mut Session, rect: Rect) {
        // Clicking or dragging the view takes keyboard focus away from any text box, so
        // WASD moves the camera again (in the Python version, the view took focus on click).
        if response.clicked() || response.drag_started() {
            ui.ctx().memory_mut(|m| m.stop_text_input());
        }
        let delta = response.drag_delta();
        let dragged = response.dragged_by(egui::PointerButton::Primary) && delta != egui::Vec2::ZERO;
        let (dx, dy) = (f64::from(delta.x), f64::from(delta.y));
        let scroll = if response.hovered() { f64::from(ui.input(|i| i.smooth_scroll_delta.y)) } else { 0.0 };
        let zoom = (scroll != 0.0).then(|| ZOOM_STEP.powf(-scroll / SCROLL_PER_NOTCH));

        match &mut self.camera {
            Camera::ThreeD(camera) => {
                if dragged {
                    *camera = camera.orbited(dx, dy);
                }
                if let Some(factor) = zoom {
                    *camera = camera.zoomed(factor);
                }
                if response.hovered() && !ui.ctx().egui_wants_keyboard_input() {
                    let held = |key| ui.input(|i| i.key_down(key));
                    let forward = f64::from(i8::from(held(Key::W)) - i8::from(held(Key::S)));
                    let right = f64::from(i8::from(held(Key::D)) - i8::from(held(Key::A)));
                    if forward != 0.0 || right != 0.0 {
                        let step = f64::from(ui.input(|i| i.stable_dt).min(0.1)) * MOVE_SPEED;
                        *camera = camera.moved(forward * step, right * step);
                        ui.ctx().request_repaint(); // keep moving while the key is held
                    }
                }
            }
            Camera::Flat(camera) => {
                if (dragged || zoom.is_some()) && session.doc().view().has_ranges() {
                    session.apply(actions::auto_range); // the user took control of the view
                }
                if dragged {
                    *camera = camera.panned(dx, dy, f64::from(rect.width()), f64::from(rect.height()));
                }
                if let Some(factor) = zoom {
                    *camera = camera.zoomed(factor);
                }
            }
        }
    }
}
