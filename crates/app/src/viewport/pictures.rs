//! The pictures of maps the viewport runs (gpu-compute.md, G5): the CPU side of them. Unlike a
//! flow, a run ends: after its steps it asks for no more frames.
//!
//! ```text
//! a new picture, or anything of it changed  → the run starts over
//!   new map text                            → a new shader
//!   new grid size                           → new buffers
//!   new constants (a slider's drag)         → written to their buffer: no new shader
//! a picture that's gone                     → dropped, with its GPU buffers
//! ```

use std::collections::{BTreeMap, BTreeSet};

use document::ObjectId;
use eframe::egui_wgpu;
use render::pictures::{Paint, Picture, Start};

use crate::viewport::gpu::{Gpu, GpuPicture, PictureFrame, PictureParams};

/// The most rounds of the map a point takes in one frame: a fixed number, never "as many as
/// fit" (no clock). Measured (tests/perf.rs, gpu-compute.md, "G5 as built"): a frame of
/// 1,000,000 points stays short on both of this machine's GPUs, and a run of 200 steps takes
/// 7 frames.
pub const ITERATIONS_PER_FRAME: u32 = 32;

/// The most work one picture asks of one frame, in `let`s of the map's text × points ×
/// rounds: a long map takes fewer rounds a frame, so no dispatch runs long enough for the
/// system to reset the GPU. About 50 ms on the weakest GPU measured.
const MAX_WORK_PER_FRAME: u64 = 2_000_000_000;

/// The rounds `picture` takes in one frame: from its text and size alone.
fn per_frame(picture: &Picture) -> u32 {
    // the helpers come first, the same for every map
    let body = picture.map.find("fn rc_map(").map_or("", |at| &picture.map[at..]);
    let work = body.matches("let ").count().max(1) as u64 * Running::points(picture).max(1);
    (MAX_WORK_PER_FRAME / work).clamp(1, u64::from(ITERATIONS_PER_FRAME)) as u32
}

/// The most points all the pictures at once may have: 16 bytes each on the GPU.
pub const MAX_PICTURE_POINTS: u64 = 4_000_000;

/// The frame's parameters: `done` rounds have been run before it.
fn params(picture: &Picture, done: u32, iterations: u32) -> PictureParams {
    let small = |v: [f64; 2]| v.map(|x| x as f32);
    let (start, fixed_start) = match picture.start {
        Start::Fixed(z) => (small(z), 1),
        Start::Point => ([0.0; 2], 0),
    };
    PictureParams {
        lo: small(picture.lo),
        d: small(picture.spacing()),
        start,
        across: picture.across,
        up: picture.up,
        steps: picture.steps,
        iterations,
        first: u32::from(done == 0),
        fixed_start,
        domain: u32::from(picture.paint == Paint::Values),
        pad: 0,
    }
}

/// The rounds a run takes: a step each, and one more to test the last value.
fn rounds(picture: &Picture) -> u32 {
    picture.steps.saturating_add(1)
}

/// One picture as it runs.
struct Running {
    picture: Picture,
    /// `None`: it can't be run (`problem`).
    gpu: Option<GpuPicture>,
    problem: Option<String>,
    /// Rounds run.
    done: u32,
}

impl Running {
    fn points(picture: &Picture) -> u64 {
        u64::from(picture.across) * u64::from(picture.up)
    }
}

#[derive(Default)]
pub struct Pictures {
    running: BTreeMap<ObjectId, Running>,
    built: u64,
}

impl Pictures {
    /// Follow this frame's pictures: start, restart, rebuild or drop each one.
    pub fn sync(&mut self, gpu: &Gpu, pictures: &[Picture]) {
        let ids: BTreeSet<ObjectId> = pictures.iter().map(|p| p.id).collect();
        self.running.retain(|id, _| ids.contains(id));
        let mut points = 0;
        for picture in pictures {
            let problem = if !picture.resolvable() {
                Some("the points are closer together than the GPU's numbers can tell apart".to_string())
            } else if points + Running::points(picture) > MAX_PICTURE_POINTS {
                Some(format!("too many points in pictures at once (the most is {MAX_PICTURE_POINTS})"))
            } else {
                points += Running::points(picture);
                None
            };
            let old = self.running.remove(&picture.id);
            let running = match old {
                Some(same) if same.picture == *picture && same.problem == problem => same,
                old => self.launch(gpu, picture, problem, old),
            };
            self.running.insert(picture.id, running);
        }
    }

    /// `picture` at the start of its run, taking over what it can of `old`'s buffers.
    fn launch(
        &mut self,
        gpu: &Gpu,
        picture: &Picture,
        problem: Option<String>,
        old: Option<Running>,
    ) -> Running {
        let mut gpu_picture = None;
        if problem.is_none() {
            let size = |p: &Picture| (p.across, p.up);
            let (same_map, same_size) = old.as_ref().map_or((false, false), |o| {
                (o.gpu.is_some() && o.picture.map == picture.map, size(&o.picture) == size(picture))
            });
            let kept = old.and_then(|o| o.gpu);
            gpu_picture = Some(match kept {
                Some(mut kept) if same_size => {
                    if !same_map {
                        let pipeline = self.pipeline(gpu, &picture.map);
                        gpu.set_picture_pipeline(&mut kept, pipeline);
                    }
                    kept
                }
                kept => {
                    let pipeline = match kept {
                        Some(kept) if same_map => kept.into_pipeline(),
                        Some(_) | None => self.pipeline(gpu, &picture.map),
                    };
                    gpu.picture(pipeline, picture.across * picture.up)
                }
            });
        }
        if let Some(gpu_picture) = &gpu_picture {
            gpu.set_picture_constants(gpu_picture, &picture.constants);
        }
        Running { picture: picture.clone(), gpu: gpu_picture, problem, done: 0 }
    }

    fn pipeline(&mut self, gpu: &Gpu, map: &str) -> eframe::wgpu::ComputePipeline {
        self.built += 1;
        gpu.picture_pipeline(map)
    }

    /// How many shaders have been built.
    pub fn pipelines_built(&self) -> u64 {
        self.built
    }

    /// Whether any run isn't over yet (so the view keeps repainting).
    pub fn running(&self) -> bool {
        self.running.values().any(|r| r.gpu.is_some() && r.done < rounds(&r.picture))
    }

    /// What to say on a picture's line besides what the document says there: that all
    /// the pictures together are too many points, or, outside the xy view, where it is.
    /// A value's coloring says neither in 3D, where it's a surface (`render`'s modulus mesh).
    pub fn notes(&self, xy: bool, box_shown: bool) -> BTreeMap<ObjectId, String> {
        self.running
            .iter()
            .filter(|(_, r)| !(box_shown && r.picture.paint == Paint::Values))
            .filter_map(|(id, r)| {
                let note = match &r.problem {
                    // a grid too fine for the GPU is the line's own warning already
                    Some(problem) => r.picture.resolvable().then(|| problem.clone()),
                    None => (!xy).then(|| "the picture is drawn in the xy view: view xy".to_string()),
                };
                Some((*id, note?))
            })
            .collect()
    }

    /// Why pictures aren't drawn.
    pub fn problems(&self) -> Vec<String> {
        self.running.values().filter_map(|r| r.problem.clone()).collect()
    }

    /// This frame's pictures for the GPU, each run a frame further.
    pub fn frame(&mut self) -> Vec<PictureFrame<'_>> {
        self.running
            .values_mut()
            .filter_map(|running| {
                let gpu = running.gpu.as_ref()?;
                let left = rounds(&running.picture) - running.done;
                let iterations = left.min(per_frame(&running.picture));
                let params = params(&running.picture, running.done, iterations);
                running.done += iterations;
                Some(PictureFrame { picture: gpu, params })
            })
            .collect()
    }
}

/// A picture run to its end on the GPU and read back, (Re z, Im z, count, left) for each point,
/// row by row from the bottom: for the GPU tests (tests/pictures.rs).
pub fn run_picture_on_gpu(render_state: &egui_wgpu::RenderState, picture: &Picture) -> Vec<[f32; 4]> {
    let bench = PictureBench::new(render_state, picture);
    let mut done = 0;
    while done < rounds(picture) {
        let iterations = (rounds(picture) - done).min(per_frame(picture));
        bench.step(done, iterations);
        done += iterations;
    }
    bench.gpu.read_picture(&bench.picture)
}

/// A picture on the GPU for measuring it (tests/perf.rs keeps the clock).
pub struct PictureBench {
    gpu: Gpu,
    picture: GpuPicture,
    of: Picture,
}

impl PictureBench {
    pub fn new(render_state: &egui_wgpu::RenderState, of: &Picture) -> PictureBench {
        let gpu = Gpu::new(render_state);
        let picture = gpu.picture(gpu.picture_pipeline(&of.map), of.across * of.up);
        gpu.set_picture_constants(&picture, &of.constants);
        PictureBench { gpu, picture, of: of.clone() }
    }

    /// Submit `iterations` rounds, `done` having been run (0: the run starts over).
    pub fn step(&self, done: u32, iterations: u32) {
        let params = params(&self.of, done, iterations);
        self.gpu.step_picture_now(&PictureFrame { picture: &self.picture, params });
    }

    /// Wait until the GPU has done everything submitted.
    pub fn wait(&self) {
        self.gpu.wait_idle();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_map_takes_fewer_rounds_a_frame() {
        let doc = document::actions::add_preset(&document::Document::default(), document::Preset::Lorenz).doc;
        let picture = |lets: usize, across: u32| Picture {
            id: doc.entries()[0].id,
            map: format!("fn rc_map(\n{}", "    let v = z;\n".repeat(lets)),
            constants: vec![],
            lo: [0.0; 2],
            hi: [1.0; 2],
            across,
            up: across,
            start: Start::Point,
            steps: 200,
            paint: Paint::Counts,
        };
        assert_eq!(per_frame(&picture(3, 1000)), ITERATIONS_PER_FRAME);
        assert_eq!(per_frame(&picture(500, 1000)), 4);
        assert_eq!(per_frame(&picture(10_000, 1000)), 1);
    }
}
