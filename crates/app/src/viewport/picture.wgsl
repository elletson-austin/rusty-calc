// Running a map at every point of a grid (docs/design/maps.md; gpu-compute.md, G5). mathcore
// writes `fn rc_map(z, p)`, `fn rc_goes_on(z, p)` and their helpers (`wgsl_map`); they're
// pasted in front of this text. A point's state is (Re z, Im z, count, left), stepped in
// place a fixed number of times a frame until the run is over.

struct Picture {
    lo: vec2<f32>,       // the point (0, 0)
    d: vec2<f32>,        // between neighbouring points
    start: vec2<f32>,    // where every run starts, with `fixed_start`
    across: u32,
    up: u32,
    steps: u32,          // the most steps a point is run
    iterations: u32,     // rounds of the loop this frame
    first: u32,          // 1: the run starts over
    fixed_start: u32,    // 0: a run starts at its grid point
    domain: u32,         // 1: drawn by the value's angle and size (shaders.wgsl reads it)
};

@group(0) @binding(0) var<uniform> picture: Picture;
@group(0) @binding(1) var<storage, read_write> cells: array<vec4<f32>>;
// The constants the map reads (rc_constants[i]): a slider's new value is written here.
@group(0) @binding(2) var<storage, read> rc_constants: array<vec2<f32>>;

// The count is the number of steps taken while the condition held; a value that isn't
// finite ends the run too. After `steps` steps the last value is still tested, so a run
// is over after `steps + 1` rounds.
@compute @workgroup_size(256)
fn step_cells(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if (i >= picture.across * picture.up) {
        return;
    }
    let p = picture.lo + vec2<f32>(f32(i % picture.across), f32(i / picture.across)) * picture.d;
    var s = cells[i];
    if (picture.first != 0u) {
        var z = p;
        if (picture.fixed_start != 0u) {
            z = picture.start;
        }
        s = vec4<f32>(z, 0.0f, 0.0f);
    }
    for (var k = 0u; k < picture.iterations; k++) {
        if (s.w != 0.0f) {
            break;
        }
        if (!(rc_cfinite(s.xy) && rc_goes_on(s.xy, p))) {
            s.w = 1.0f;
            break;
        }
        if (u32(s.z) >= picture.steps) {
            break;
        }
        s = vec4<f32>(rc_map(s.xy, p), s.z + 1.0f, 0.0f);
    }
    cells[i] = s;
}
