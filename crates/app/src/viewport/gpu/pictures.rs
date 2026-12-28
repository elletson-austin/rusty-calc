//! The GPU side of a map's picture (gpu-compute.md, G5): a buffer of one state per point, the
//! compute pipeline built from mathcore's WGSL for the map (picture.wgsl pasted after it), and
//! the pipeline drawing the cells (shaders.wgsl).

use bytemuck::{Pod, Zeroable};
use eframe::egui_wgpu::wgpu;
use eframe::egui_wgpu::wgpu::util::DeviceExt;
use render::pictures::ramp;

use super::{COLOR_FORMAT, DEPTH_FORMAT, Gpu, SAMPLES, WORKGROUP};

/// Layout matches `struct Picture` in picture.wgsl and shaders.wgsl.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct PictureParams {
    /// The point (0, 0).
    pub lo: [f32; 2],
    /// Between neighbouring points.
    pub d: [f32; 2],
    pub start: [f32; 2],
    pub across: u32,
    pub up: u32,
    /// The most steps a point is run.
    pub steps: u32,
    /// Rounds of the compute loop this frame.
    pub iterations: u32,
    /// 1: the run starts over.
    pub first: u32,
    /// 1: every run starts at `start`; 0: at its grid point.
    pub fixed_start: u32,
    /// 1: a cell is colored by its value's angle and size (domain coloring); 0: by its count.
    pub domain: u32,
    /// The uniform's size is a multiple of 8.
    pub pad: u32,
}

/// What every picture shares.
pub(super) struct PictureParts {
    cells: wgpu::RenderPipeline,
    step_layout: wgpu::BindGroupLayout,
    step_pipeline_layout: wgpu::PipelineLayout,
    draw_layout: wgpu::BindGroupLayout,
    ramp: wgpu::Buffer,
}

impl PictureParts {
    pub(super) fn new(
        device: &wgpu::Device,
        shader: &wgpu::ShaderModule,
        frame_layout: &wgpu::BindGroupLayout,
    ) -> PictureParts {
        let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility,
            ty: wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None },
            count: None,
        };
        let storage = |read_only| wgpu::BufferBindingType::Storage { read_only };
        let uniform = wgpu::BufferBindingType::Uniform;
        let compute = wgpu::ShaderStages::COMPUTE;
        let step_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("picture"),
            entries: &[
                entry(0, compute, uniform),
                entry(1, compute, storage(false)),
                entry(2, compute, storage(true)),
            ],
        });
        let step_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("picture"),
            bind_group_layouts: &[Some(&step_layout)],
            immediate_size: 0,
        });
        let draw_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("cells"),
            entries: &[
                entry(3, wgpu::ShaderStages::VERTEX_FRAGMENT, uniform),
                entry(4, wgpu::ShaderStages::FRAGMENT, storage(true)),
                entry(5, wgpu::ShaderStages::FRAGMENT, uniform),
            ],
        });
        let draw_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("cells"),
            bind_group_layouts: &[Some(frame_layout), Some(&draw_layout)],
            immediate_size: 0,
        });
        let cells = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("cells"),
            layout: Some(&draw_pipeline_layout),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: Some("vs_cells"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            // drawn first and leaving no depth: the axes and curves go over it
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState { count: SAMPLES, ..Default::default() },
            fragment: Some(wgpu::FragmentState {
                module: shader,
                entry_point: Some("fs_cells"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: COLOR_FORMAT,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let colors: Vec<[f32; 4]> = ramp().iter().map(|&[r, g, b]| [r, g, b, 1.0]).collect();
        let ramp = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("ramp"),
            contents: bytemuck::cast_slice(&colors),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        PictureParts { cells, step_layout, step_pipeline_layout, draw_layout, ramp }
    }
}

/// A picture living on the GPU: a state per point, (Re z, Im z, count, left), stepped in
/// place and drawn from the same buffer.
pub struct GpuPicture {
    points: u32,
    states: wgpu::Buffer,
    params: wgpu::Buffer,
    /// The constants the map reads, room for `MAX_DEFINITIONS`: a slider's drag writes here.
    constants: wgpu::Buffer,
    pipeline: wgpu::ComputePipeline,
    step_group: wgpu::BindGroup,
    draw_group: wgpu::BindGroup,
}

impl GpuPicture {
    /// The pipeline, for new buffers of the same map.
    pub fn into_pipeline(self) -> wgpu::ComputePipeline {
        self.pipeline
    }
}

/// One frame of a picture: its parameters, and whether it steps.
pub struct PictureFrame<'a> {
    pub picture: &'a GpuPicture,
    pub params: PictureParams,
}

impl Gpu {
    /// The compute pipeline of a map: `map` is mathcore's WGSL (`wgsl_map`), valid as naga
    /// checks (tests/wgsl.rs), with picture.wgsl pasted after it.
    pub fn picture_pipeline(&self, map: &str) -> wgpu::ComputePipeline {
        let source = format!("{map}\n{}", include_str!("../picture.wgsl"));
        let module = self.device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("picture"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        self.device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("picture"),
            layout: Some(&self.pictures.step_pipeline_layout),
            module: &module,
            entry_point: Some("step_cells"),
            compilation_options: Default::default(),
            cache: None,
        })
    }

    /// Room for `points` states. Nothing is in them until a step with `first` set.
    pub fn picture(&self, pipeline: wgpu::ComputePipeline, points: u32) -> GpuPicture {
        let buffer = |label, size: u64, usage| {
            self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        let storage = wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST;
        // a buffer can't be empty: no points still has room for one, unused
        let states = buffer(
            "picture states",
            u64::from(points.max(1)) * std::mem::size_of::<[f32; 4]>() as u64,
            storage | wgpu::BufferUsages::COPY_SRC,
        );
        let params = buffer(
            "picture params",
            std::mem::size_of::<PictureParams>() as u64,
            wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        );
        let constants = buffer(
            "picture constants",
            (mathcore::MAX_DEFINITIONS * std::mem::size_of::<[f32; 2]>()) as u64,
            storage,
        );
        let bind = |label, layout, resources: [(u32, &wgpu::Buffer); 3]| {
            let entries = resources
                .map(|(binding, b)| wgpu::BindGroupEntry { binding, resource: b.as_entire_binding() });
            self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(label),
                layout,
                entries: &entries,
            })
        };
        let step_group =
            bind("picture", &self.pictures.step_layout, [(0, &params), (1, &states), (2, &constants)]);
        let draw_group =
            bind("cells", &self.pictures.draw_layout, [(3, &params), (4, &states), (5, &self.pictures.ramp)]);
        GpuPicture { points, states, params, constants, pipeline, step_group, draw_group }
    }

    /// A new map for a picture's buffers.
    pub fn set_picture_pipeline(&self, picture: &mut GpuPicture, pipeline: wgpu::ComputePipeline) {
        picture.pipeline = pipeline;
    }

    /// New values for the constants the map reads: no new shader.
    pub fn set_picture_constants(&self, picture: &GpuPicture, constants: &[[f64; 2]]) {
        assert!(
            constants.len() <= mathcore::MAX_DEFINITIONS,
            "a map uses at most MAX_DEFINITIONS constants, not {}",
            constants.len()
        );
        if constants.is_empty() {
            return;
        }
        let values: Vec<[f32; 2]> = constants.iter().map(|c| c.map(|v| v as f32)).collect();
        self.queue.write_buffer(&picture.constants, 0, bytemuck::cast_slice(&values));
    }

    /// Write this frame's parameters, and record its rounds of stepping (if any).
    pub(super) fn encode_picture(&self, encoder: &mut wgpu::CommandEncoder, frame: &PictureFrame) {
        let PictureFrame { picture, params } = frame;
        self.queue.write_buffer(&picture.params, 0, bytemuck::bytes_of(params));
        if picture.points == 0 || params.iterations == 0 {
            return;
        }
        let mut pass = encoder.begin_compute_pass(&Default::default());
        pass.set_pipeline(&picture.pipeline);
        pass.set_bind_group(0, &picture.step_group, &[]);
        pass.dispatch_workgroups(picture.points.div_ceil(WORKGROUP), 1, 1);
    }

    /// Draw the cells of `frames`, the frame's bind group already set.
    pub(super) fn draw_pictures(&self, pass: &mut wgpu::RenderPass, frames: &[PictureFrame]) {
        for frame in frames.iter().filter(|f| f.picture.points > 0) {
            pass.set_pipeline(&self.pictures.cells);
            pass.set_bind_group(1, &frame.picture.draw_group, &[]);
            pass.draw(0..6, 0..1);
        }
    }

    /// Step a picture once now, outside a frame: for the GPU tests and measurements.
    pub fn step_picture_now(&self, frame: &PictureFrame) {
        let mut encoder = self.device.create_command_encoder(&Default::default());
        self.encode_picture(&mut encoder, frame);
        self.queue.submit([encoder.finish()]);
    }

    /// The points' states, read back (waits for the GPU): for the tests.
    pub fn read_picture(&self, picture: &GpuPicture) -> Vec<[f32; 4]> {
        self.read_back(&picture.states, picture.points as usize)
    }
}
