//! The only code that talks to the GPU.
//!
//! The scene is drawn into an offscreen texture (4× multisampled, with a depth buffer),
//! which egui then shows as an image. Drawing offscreen keeps the viewport independent
//! of how eframe or the test harness set up their own render pass.
//!
//! ```text
//! Gpu::upload(mesh)        vertices → a GPU buffer           (once per mesh change)
//! Gpu::render(frame, ...)  matrices + buffers → the texture  (every frame)
//! Gpu::flow(rates, constants, starts, trail)
//!                          a flow's particles and compute pipeline (5e2); render steps
//!                          and draws them each frame; set_constants writes new values
//!                          for a slider's drag, with no new pipeline (G4)
//! Gpu::picture(...)        a map's picture (G5): pictures.rs
//! ```

mod pictures;

use bytemuck::{Pod, Zeroable};
use eframe::egui_wgpu::{self, wgpu};
use eframe::{egui, egui_wgpu::wgpu::util::DeviceExt};
use render::{GridVertex, LineVertex, Mesh, Shape, SurfaceVertex};

pub use pictures::{GpuPicture, PictureFrame, PictureParams};

const SAMPLES: u32 = 4;
const COLOR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm; // what egui shows
const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
/// #151617, the view's dark background (docs/design/view-2d.md, decision 1); `Rgba8Unorm`, so the
/// bytes over 255. shaders.wgsl's `BACKGROUND_RGB` and overlay.rs's `BACKGROUND` are the same colour.
const BACKGROUND: wgpu::Color = wgpu::Color { r: 21.0 / 255.0, g: 22.0 / 255.0, b: 23.0 / 255.0, a: 1.0 };

/// Per-frame values the shaders read. Layout matches `struct Frame` in shaders.wgsl.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct FrameUniforms {
    pub view_proj: [[f32; 4]; 4],
    pub eye: [f32; 4],
    pub light: [f32; 4],
    /// Target size, in physical pixels.
    pub viewport: [f32; 2],
    /// Line width, in physical pixels.
    pub line_width: f32,
    pub grid_alpha: f32,
    /// The 3D box's lowest and highest corners (w unused): lines and surfaces are cut off
    /// outside it. In 2D, as far as an f32 goes, so nothing is.
    pub clip_lo: [f32; 4],
    pub clip_hi: [f32; 4],
    /// The 3D box's scales (w unused; 1 in 2D): a world point is drawn at `p / scale`, and
    /// surfaces are lit as drawn.
    pub scale: [f32; 4],
}

/// One frame of stepping a flow (Step 5e2). Layout matches `struct Params` in flow.wgsl.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct StepParams {
    /// The box's lowest and highest corners (w unused): particles are stepped inside it.
    pub lo: [f32; 4],
    pub hi: [f32; 4],
    /// The time at the frame's first step.
    pub t: f32,
    pub dt: f32,
    /// Steps this frame.
    pub steps: u32,
    /// Particles (filled in by the GPU code from the flow).
    pub count: u32,
    /// 0 Euler, 1 RK2, 2 RK4 (see `method_index`).
    pub method: u32,
    /// The trail slot this frame writes (5e3).
    pub head: u32,
    /// Positions per trail; 0: none (filled in by the GPU code from the flow).
    pub trail: u32,
    /// 1: write each particle's speed in its w, for `speed`.
    pub speed: u32,
    /// Which other particle's start one that leaves takes (flow.wgsl's `other_start`): a
    /// different one each frame.
    pub shift: u32,
    pub _pad: [u32; 3],
}

/// `StepParams::shift` for frame `frame`: a large odd stride, so consecutive frames send a
/// particle that leaves to starts far apart.
pub fn shift_of(frame: u64) -> u32 {
    (frame.wrapping_mul(7919) % u64::from(u32::MAX)) as u32
}

/// The number flow.wgsl's `switch` takes for each method.
pub fn method_index(method: mathcore::Method) -> u32 {
    match method {
        mathcore::Method::Euler => 0,
        mathcore::Method::Rk2 => 1,
        mathcore::Method::Rk4 => 2,
    }
}

/// How a flow's particles look. Layout matches `struct Look` in shaders.wgsl.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct Look {
    pub color: [f32; 4],
    /// Each particle's side, in physical pixels.
    pub size: f32,
    /// 1: colored by speed (5e3).
    pub speed: u32,
    /// Positions per trail; 0: none (filled in by the GPU code from the flow).
    pub trail: u32,
    /// The newest trail slot.
    pub head: u32,
    /// A typical speed, which colors as the middle: the box's size per unit of time.
    pub scale: f32,
    pub _pad: [f32; 3],
}

/// Particles in one compute workgroup: `@workgroup_size` in flow.wgsl.
const WORKGROUP: u32 = 256;

/// A flow's particles living on the GPU (Step 5e2): their states (stepped in place each
/// frame and drawn from the same buffer), where each started, and the compute pipeline
/// built from its rates.
pub struct GpuFlow {
    count: u32,
    /// Positions per trail; 0: none.
    trail: u32,
    states: wgpu::Buffer,
    starts: wgpu::Buffer,
    /// `trail` positions per particle, a ring (5e3); one unused position without trails.
    trails: wgpu::Buffer,
    params: wgpu::Buffer,
    look: wgpu::Buffer,
    /// The defined constants the rates read (`rc_constants`, G4), room for
    /// `MAX_DEFINITIONS`: a slider's drag writes here, and the pipeline stays.
    constants: wgpu::Buffer,
    pipeline: wgpu::ComputePipeline,
    step_group: wgpu::BindGroup,
    draw_group: wgpu::BindGroup,
}

/// One frame of a flow: whether it steps (and how), and how it looks.
pub struct FlowFrame<'a> {
    pub flow: &'a GpuFlow,
    pub step: Option<StepParams>,
    pub look: Look,
}

/// A mesh living on the GPU, and which pipeline draws it.
pub struct GpuMesh {
    buffer: wgpu::Buffer,
    kind: GpuMeshKind,
    vertex_count: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GpuMeshKind {
    Lines,
    Grid,
    Triangles,
    Dots,
}

/// The offscreen texture, at one size.
struct Target {
    size: [u32; 2],
    msaa: wgpu::TextureView,
    resolved: wgpu::TextureView,
    depth: wgpu::TextureView,
}

pub struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    egui_renderer: std::sync::Arc<egui::mutex::RwLock<egui_wgpu::Renderer>>,
    line: wgpu::RenderPipeline,
    grid: wgpu::RenderPipeline,
    surface: wgpu::RenderPipeline,
    dots: wgpu::RenderPipeline,
    /// Flows (5e2): drawing particles, and the layouts their buffers are bound with.
    particle: wgpu::RenderPipeline,
    /// Trails behind particles (5e3).
    trail: wgpu::RenderPipeline,
    particle_layout: wgpu::BindGroupLayout,
    flow_layout: wgpu::BindGroupLayout,
    flow_pipeline_layout: wgpu::PipelineLayout,
    pictures: pictures::PictureParts,
    frame_buffer: wgpu::Buffer,
    frame_bind_group: wgpu::BindGroup,
    target: Option<Target>,
    texture_id: Option<egui::TextureId>,
    /// The largest texture side the device allows.
    max_side: u32,
}

impl Gpu {
    pub fn new(render_state: &egui_wgpu::RenderState) -> Gpu {
        let device = render_state.device.clone();
        let shader = device.create_shader_module(wgpu::include_wgsl!("shaders.wgsl"));

        let frame_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("frame uniforms"),
            size: std::mem::size_of::<FrameUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let frame_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("frame"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let frame_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("frame"),
            layout: &frame_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: frame_buffer.as_entire_binding() }],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("viewport"),
            bind_group_layouts: &[Some(&frame_layout)],
            immediate_size: 0,
        });

        let pipeline = |label, vs, fs, buffer: wgpu::VertexBufferLayout, blend, depth_write| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some(vs),
                    compilation_options: Default::default(),
                    buffers: &[Some(buffer)],
                },
                primitive: wgpu::PrimitiveState::default(), // triangle list, no culling
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(depth_write),
                    // LessEqual: in 2D everything is at the same depth, and later draws go on top
                    depth_compare: Some(wgpu::CompareFunction::LessEqual),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: wgpu::MultisampleState { count: SAMPLES, ..Default::default() },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(fs),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: COLOR_FORMAT,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };

        // Lines and the grid are drawn per segment: one instance reads two vertices.
        let line_attributes = wgpu::vertex_attr_array![
            0 => Float32x3, 1 => Float32x3, 2 => Float32, 3 => Float32x3, 4 => Float32x3, 5 => Float32
        ];
        let line_layout = wgpu::VertexBufferLayout {
            array_stride: 2 * std::mem::size_of::<LineVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &line_attributes,
        };
        let grid_attributes = wgpu::vertex_attr_array![
            0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Float32x3, 4 => Float32x3
        ];
        let grid_layout = wgpu::VertexBufferLayout {
            array_stride: 2 * std::mem::size_of::<GridVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &grid_attributes,
        };
        let surface_attributes = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x3];
        let surface_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<SurfaceVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &surface_attributes,
        };

        let line = pipeline("lines", "vs_line", "fs_line", line_layout, None, true);
        let grid = pipeline(
            "grid",
            "vs_grid",
            "fs_grid",
            grid_layout,
            Some(wgpu::BlendState::ALPHA_BLENDING),
            false,
        );
        let surface = pipeline("surfaces", "vs_surface", "fs_surface", surface_layout, None, true);
        // a map's diagram: one instance a dot, see-through so that density shows
        let dot_attributes = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32];
        let dot_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<LineVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &dot_attributes,
        };
        let dots =
            pipeline("dots", "vs_dot", "fs_dot", dot_layout, Some(wgpu::BlendState::ALPHA_BLENDING), false);

        // ---- flows (5e2): particles drawn from a storage buffer, stepped by compute ----
        let entry =
            |binding, visibility, ty| wgpu::BindGroupLayoutEntry { binding, visibility, ty, count: None };
        let storage = |read_only| wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only },
            has_dynamic_offset: false,
            min_binding_size: None,
        };
        let uniform = wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        };
        let particle_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("particles"),
            entries: &[
                entry(0, wgpu::ShaderStages::VERTEX, storage(true)),
                entry(1, wgpu::ShaderStages::VERTEX_FRAGMENT, uniform),
                entry(2, wgpu::ShaderStages::VERTEX, storage(true)),
            ],
        });
        let particle_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("particles"),
            bind_group_layouts: &[Some(&frame_layout), Some(&particle_layout)],
            immediate_size: 0,
        });
        // particles and their trails: no vertex buffers, everything read from storage
        let from_storage = |label, vs, fs| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&particle_pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some(vs),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::LessEqual),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: wgpu::MultisampleState { count: SAMPLES, ..Default::default() },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(fs),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: COLOR_FORMAT,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let particle = from_storage("particles", "vs_particle", "fs_particle");
        let trail = from_storage("trails", "vs_trail", "fs_trail");
        let flow_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("flow"),
            entries: &[
                entry(0, wgpu::ShaderStages::COMPUTE, uniform),
                entry(1, wgpu::ShaderStages::COMPUTE, storage(false)),
                entry(2, wgpu::ShaderStages::COMPUTE, storage(true)),
                entry(3, wgpu::ShaderStages::COMPUTE, storage(false)),
                entry(4, wgpu::ShaderStages::COMPUTE, storage(true)),
            ],
        });
        let flow_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("flow"),
            bind_group_layouts: &[Some(&flow_layout)],
            immediate_size: 0,
        });

        let pictures = pictures::PictureParts::new(&device, &shader, &frame_layout);

        Gpu {
            pictures,
            queue: render_state.queue.clone(),
            egui_renderer: render_state.renderer.clone(),
            line,
            grid,
            surface,
            dots,
            particle,
            trail,
            particle_layout,
            flow_layout,
            flow_pipeline_layout,
            frame_buffer,
            frame_bind_group,
            target: None,
            texture_id: None,
            max_side: device.limits().max_texture_dimension_2d,
            device,
        }
    }

    pub fn upload(&self, mesh: &Mesh) -> GpuMesh {
        match &mesh.shape {
            Shape::Lines(vertices) => self.upload_vertices(vertices, GpuMeshKind::Lines),
            Shape::Triangles(vertices) => self.upload_vertices(vertices, GpuMeshKind::Triangles),
            Shape::Grid(vertices) => self.upload_vertices(vertices, GpuMeshKind::Grid),
            Shape::Dots(vertices) => self.upload_vertices(vertices, GpuMeshKind::Dots),
        }
    }

    fn upload_vertices<V: Pod>(&self, vertices: &[V], kind: GpuMeshKind) -> GpuMesh {
        let buffer = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("mesh"),
            contents: bytemuck::cast_slice(vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        GpuMesh { buffer, kind, vertex_count: vertices.len() as u32 }
    }

    /// A flow's particles at `starts` (each (x, y, z, 1)), stepped by `rates`: mathcore's
    /// WGSL (`ParticleFlow::wgsl_rates`), which flow.wgsl is pasted after. The text is valid
    /// WGSL (naga checks every kind of text mathcore writes: tests/wgsl.rs). `trail`
    /// positions per particle are kept for its trail (0: none). `constants` are the values
    /// the rates read as `rc_constants` (`ParticleFlow::constants`).
    pub fn flow(&self, rates: &str, constants: &[f64], starts: &[[f32; 4]], trail: u32) -> GpuFlow {
        let pipeline = self.flow_pipeline(rates);
        let flow = self.flow_with(pipeline, starts, trail);
        self.set_constants(&flow, constants);
        flow
    }

    /// New values for the constants the rates read (G4): a slider's drag, with no new
    /// shader. The rates' text is the same for any values, so the pipeline stays.
    pub fn set_constants(&self, flow: &GpuFlow, constants: &[f64]) {
        assert!(
            constants.len() <= mathcore::MAX_DEFINITIONS,
            "rates use at most MAX_DEFINITIONS constants, not {}",
            constants.len()
        );
        if constants.is_empty() {
            return;
        }
        let values: Vec<f32> = constants.iter().map(|&c| c as f32).collect();
        self.queue.write_buffer(&flow.constants, 0, bytemuck::cast_slice(&values));
    }

    /// New rates for a flow, its particles left where they are (a change that keeps the
    /// system's shape: dragging ρ morphs the attractor).
    pub fn set_rates(&self, flow: &mut GpuFlow, rates: &str) {
        flow.pipeline = self.flow_pipeline(rates);
    }

    /// The flow's particles back at new starting points, each trail collapsed to its start.
    /// Its constants are kept only when its buffers are (the same count and trail): set
    /// them after (`set_constants`).
    pub fn restart(&self, flow: GpuFlow, starts: &[[f32; 4]], trail: u32) -> GpuFlow {
        if starts.len() as u32 == flow.count && trail == flow.trail && !starts.is_empty() {
            let bytes = bytemuck::cast_slice(starts);
            self.queue.write_buffer(&flow.states, 0, bytes);
            self.queue.write_buffer(&flow.starts, 0, bytes);
            if trail > 0 {
                self.queue.write_buffer(&flow.trails, 0, bytemuck::cast_slice(&trail_ring(starts, trail)));
            }
            return flow;
        }
        self.flow_with(flow.pipeline, starts, trail)
    }

    fn flow_pipeline(&self, rates: &str) -> wgpu::ComputePipeline {
        let source = format!("{rates}\n{}", include_str!("flow.wgsl"));
        let module = self.device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("flow"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        self.device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("flow"),
            layout: Some(&self.flow_pipeline_layout),
            module: &module,
            entry_point: Some("step_particles"),
            compilation_options: Default::default(),
            cache: None,
        })
    }

    fn flow_with(&self, pipeline: wgpu::ComputePipeline, starts: &[[f32; 4]], trail: u32) -> GpuFlow {
        // a buffer can't be empty: no particles (or no trails) still has room for one, unused
        let unused: &[[f32; 4]] = &[[0.0; 4]];
        let buffer = |label, contents: &[[f32; 4]], usage| {
            self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents: bytemuck::cast_slice(if contents.is_empty() { unused } else { contents }),
                usage,
            })
        };
        let storage = wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST;
        let states = buffer("flow states", starts, storage | wgpu::BufferUsages::COPY_SRC);
        let starts_buffer = buffer("flow starts", starts, storage);
        let ring = if trail > 0 { trail_ring(starts, trail) } else { Vec::new() };
        let trails = buffer("flow trails", &ring, storage | wgpu::BufferUsages::COPY_SRC);
        let uniform = |label, size: usize| {
            self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: size as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let params = uniform("flow params", std::mem::size_of::<StepParams>());
        let look = uniform("flow look", std::mem::size_of::<Look>());
        let constants = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("flow constants"),
            size: (mathcore::MAX_DEFINITIONS * std::mem::size_of::<f32>()) as u64,
            usage: storage,
            mapped_at_creation: false,
        });
        let step_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("flow"),
            layout: &self.flow_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: params.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: states.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 2, resource: starts_buffer.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 3, resource: trails.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 4, resource: constants.as_entire_binding() },
            ],
        });
        let draw_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("particles"),
            layout: &self.particle_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: states.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: look.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 2, resource: trails.as_entire_binding() },
            ],
        });
        GpuFlow {
            count: starts.len() as u32,
            trail,
            states,
            starts: starts_buffer,
            trails,
            params,
            look,
            constants,
            pipeline,
            step_group,
            draw_group,
        }
    }

    /// Record one frame of stepping `flow` (its params written first: queue writes land
    /// before the commands submitted after them).
    fn encode_step(&self, encoder: &mut wgpu::CommandEncoder, flow: &GpuFlow, step: StepParams) {
        if flow.count == 0 {
            return;
        }
        let step = StepParams { count: flow.count, trail: flow.trail, ..step };
        self.queue.write_buffer(&flow.params, 0, bytemuck::bytes_of(&step));
        let mut pass = encoder.begin_compute_pass(&Default::default());
        pass.set_pipeline(&flow.pipeline);
        pass.set_bind_group(0, &flow.step_group, &[]);
        pass.dispatch_workgroups(flow.count.div_ceil(WORKGROUP), 1, 1);
    }

    /// Step `flow` once now, outside a frame: for the GPU tests (tests/flows.rs), which
    /// compare it with mathcore's stepping.
    pub fn step_now(&self, flow: &GpuFlow, step: StepParams) {
        let mut encoder = self.device.create_command_encoder(&Default::default());
        self.encode_step(&mut encoder, flow, step);
        self.queue.submit([encoder.finish()]);
    }

    /// Wait until the GPU has done everything submitted: for measuring (tests/perf.rs).
    pub fn wait_idle(&self) {
        self.device.poll(wgpu::PollType::wait_indefinitely()).expect("the GPU finishes");
    }

    /// The particles' states, read back from the GPU (waits for it): for the tests.
    pub fn read_states(&self, flow: &GpuFlow) -> Vec<[f32; 4]> {
        self.read_back(&flow.states, flow.count as usize)
    }

    /// Every particle's trail, one after another (`trail` positions each), read back: for
    /// the tests.
    pub fn read_trails(&self, flow: &GpuFlow) -> Vec<[f32; 4]> {
        self.read_back(&flow.trails, (flow.count * flow.trail) as usize)
    }

    /// The first `count` positions of `buffer` (waits for the GPU).
    fn read_back(&self, buffer: &wgpu::Buffer, count: usize) -> Vec<[f32; 4]> {
        let size = buffer.size();
        let staging = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("flow read back"),
            size,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        encoder.copy_buffer_to_buffer(buffer, 0, &staging, 0, size);
        self.queue.submit([encoder.finish()]);
        staging.map_async(wgpu::MapMode::Read, .., |result| result.expect("the read-back buffer maps"));
        self.device.poll(wgpu::PollType::wait_indefinitely()).expect("the GPU finishes");
        let view = staging.get_mapped_range(..).expect("mapped above");
        let positions: Vec<[f32; 4]> = bytemuck::cast_slice(&view).to_vec();
        positions.into_iter().take(count).collect()
    }

    /// Draw `pictures`, `meshes` (in order) over them, then each flow's particles (those
    /// flows and pictures that ask are stepped first), into the texture, sized `size` physical pixels, and return the texture's egui id.
    pub fn render(
        &mut self,
        size: [u32; 2],
        frame: &FrameUniforms,
        meshes: &[&GpuMesh],
        flows: &[FlowFrame],
        pictures: &[PictureFrame],
    ) -> egui::TextureId {
        // Clamped to what the device allows: a bigger window then shows a slightly scaled image
        // instead of failing.
        let size = [size[0].clamp(1, self.max_side), size[1].clamp(1, self.max_side)];
        if self.target.as_ref().is_none_or(|t| t.size != size) {
            self.resize(size);
        }
        let target = self.target.as_ref().expect("resize() created it");
        self.queue.write_buffer(&self.frame_buffer, 0, bytemuck::bytes_of(frame));

        let mut encoder = self.device.create_command_encoder(&Default::default());
        for picture in pictures {
            self.encode_picture(&mut encoder, picture);
        }
        for flow in flows {
            let look = Look { trail: flow.flow.trail, ..flow.look };
            self.queue.write_buffer(&flow.flow.look, 0, bytemuck::bytes_of(&look));
            if let Some(step) = flow.step {
                self.encode_step(&mut encoder, flow.flow, step);
            }
        }
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("viewport"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &target.msaa,
                    depth_slice: None,
                    resolve_target: Some(&target.resolved),
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(BACKGROUND),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &target.depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_bind_group(0, &self.frame_bind_group, &[]);
            self.draw_pictures(&mut pass, pictures); // under the grid's lines and the curves
            for mesh in meshes {
                pass.set_vertex_buffer(0, mesh.buffer.slice(..));
                match mesh.kind {
                    GpuMeshKind::Lines | GpuMeshKind::Grid => {
                        let pipeline = if mesh.kind == GpuMeshKind::Grid { &self.grid } else { &self.line };
                        pass.set_pipeline(pipeline);
                        pass.draw(0..6, 0..mesh.vertex_count / 2); // six corners per segment
                    }
                    GpuMeshKind::Dots => {
                        pass.set_pipeline(&self.dots);
                        pass.draw(0..6, 0..mesh.vertex_count); // six corners per dot
                    }
                    GpuMeshKind::Triangles => {
                        pass.set_pipeline(&self.surface);
                        pass.draw(0..mesh.vertex_count, 0..1);
                    }
                }
            }
            // trails first, so their particles are drawn on top
            pass.set_pipeline(&self.trail);
            for flow in flows.iter().filter(|f| f.flow.count > 0 && f.flow.trail > 1) {
                pass.set_bind_group(1, &flow.flow.draw_group, &[]);
                pass.draw(0..6, 0..flow.flow.count * (flow.flow.trail - 1)); // a quad per segment
            }
            pass.set_pipeline(&self.particle);
            for flow in flows.iter().filter(|f| f.flow.count > 0) {
                pass.set_bind_group(1, &flow.flow.draw_group, &[]);
                pass.draw(0..6, 0..flow.flow.count); // six corners per particle
            }
        }
        self.queue.submit([encoder.finish()]);
        self.texture_id.expect("resize() registered the texture")
    }

    /// New textures for a new size; egui's id for the texture stays the same.
    fn resize(&mut self, [width, height]: [u32; 2]) {
        let texture = |label, samples, format, usage| {
            self.device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: samples,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage,
                    view_formats: &[],
                })
                .create_view(&Default::default())
        };
        let attachment = wgpu::TextureUsages::RENDER_ATTACHMENT;
        let target = Target {
            size: [width, height],
            msaa: texture("viewport msaa", SAMPLES, COLOR_FORMAT, attachment),
            resolved: texture("viewport", 1, COLOR_FORMAT, attachment | wgpu::TextureUsages::TEXTURE_BINDING),
            depth: texture("viewport depth", SAMPLES, DEPTH_FORMAT, attachment),
        };

        let mut egui_renderer = self.egui_renderer.write();
        let filter = wgpu::FilterMode::Linear;
        self.texture_id = Some(match self.texture_id {
            Some(id) => {
                egui_renderer.update_egui_texture_from_wgpu_texture(
                    &self.device,
                    &target.resolved,
                    filter,
                    id,
                );
                id
            }
            None => egui_renderer.register_native_texture(&self.device, &target.resolved, filter),
        });
        self.target = Some(target);
    }
}

/// Each particle's trail at its start: `trail` copies of each starting point, one particle
/// after another (no segment has any length until it moves).
fn trail_ring(starts: &[[f32; 4]], trail: u32) -> Vec<[f32; 4]> {
    starts.iter().flat_map(|s| std::iter::repeat_n(*s, trail as usize)).collect()
}
