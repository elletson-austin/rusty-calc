//! The only code that talks to the GPU.
//!
//! The scene is drawn into an offscreen texture (4× multisampled, with a depth buffer),
//! which egui then shows as an image. Drawing offscreen keeps the viewport independent
//! of how eframe or the test harness set up their own render pass.
//!
//! ```text
//! Gpu::upload(mesh)        vertices → a GPU buffer           (once per mesh change)
//! Gpu::render(frame, ...)  matrices + buffers → the texture  (every frame)
//! ```

use bytemuck::{Pod, Zeroable};
use eframe::egui_wgpu::{self, wgpu};
use eframe::{egui, egui_wgpu::wgpu::util::DeviceExt};
use render::{GridVertex, LineVertex, Mesh, Shape, SurfaceVertex};

const SAMPLES: u32 = 4;
const COLOR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm; // what egui shows
const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const BACKGROUND: wgpu::Color = wgpu::Color { r: 0.1, g: 0.1, b: 0.1, a: 1.0 };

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
            0 => Float32x3, 1 => Float32x3, 2 => Float32, 3 => Float32x3, 4 => Float32x3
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

        Gpu {
            queue: render_state.queue.clone(),
            egui_renderer: render_state.renderer.clone(),
            line,
            grid,
            surface,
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

    /// Draw `meshes` (in order) into the texture, sized `size` physical pixels, and return
    /// the texture's egui id.
    pub fn render(&mut self, size: [u32; 2], frame: &FrameUniforms, meshes: &[&GpuMesh]) -> egui::TextureId {
        // Clamped to what the device allows: a bigger window then shows a slightly scaled image
        // instead of failing.
        let size = [size[0].clamp(1, self.max_side), size[1].clamp(1, self.max_side)];
        if self.target.as_ref().is_none_or(|t| t.size != size) {
            self.resize(size);
        }
        let target = self.target.as_ref().expect("resize() created it");
        self.queue.write_buffer(&self.frame_buffer, 0, bytemuck::bytes_of(frame));

        let mut encoder = self.device.create_command_encoder(&Default::default());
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
            for mesh in meshes {
                pass.set_vertex_buffer(0, mesh.buffer.slice(..));
                match mesh.kind {
                    GpuMeshKind::Lines | GpuMeshKind::Grid => {
                        let pipeline = if mesh.kind == GpuMeshKind::Grid { &self.grid } else { &self.line };
                        pass.set_pipeline(pipeline);
                        pass.draw(0..6, 0..mesh.vertex_count / 2); // six corners per segment
                    }
                    GpuMeshKind::Triangles => {
                        pass.set_pipeline(&self.surface);
                        pass.draw(0..mesh.vertex_count, 0..1);
                    }
                }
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
