// Stepping a flow's particles (Steps 5e2 and 5e3; front G's G2, docs/design/gpu-compute.md).
// mathcore writes `fn rates(t, s) -> vec3<f32>` and its rc_ helpers (numeric/wgsl.rs);
// they're pasted in front of this text, which steps every particle `steps` times a frame.
//
// The methods are numeric/ode.rs's, written a second time (odes.md, decision 6): a change
// to one changes the other, and the GPU tests compare them (tests/flows.rs).
//
// A particle is only stepped inside the box (the user's, 2026-11-25): one that leaves it, or
// stops being finite, starts again at another particle's start (`other_start`). Its speed
// goes in its w (for `speed`), and its trail keeps its last `trail` positions (`trails`).

struct Params {
    lo: vec4<f32>,      // the box (w unused)
    hi: vec4<f32>,
    t: f32,             // the time at the frame's first step
    dt: f32,
    steps: u32,         // steps this frame
    count: u32,         // particles
    method: u32,        // 0 Euler, 1 RK2 (Heun's), 2 RK4: mathcore's Method
    head: u32,          // the trail slot this frame writes
    trail: u32,         // positions per trail; 0: no trails
    speed: u32,         // 1: write each particle's speed in its w
    shift: u32,         // which other start a particle that leaves takes: new each frame
};

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var<storage, read_write> states: array<vec4<f32>>;
@group(0) @binding(2) var<storage, read> starts: array<vec4<f32>>;
@group(0) @binding(3) var<storage, read_write> trails: array<vec4<f32>>;
// The defined constants mathcore's rates read as `rc_constants[i]` (G4,
// docs/design/gpu-compute.md): a slider's new value is written here, so it compiles nothing.
@group(0) @binding(4) var<storage, read> rc_constants: array<f32>;

// One step of dt from (t, s): Rates::step in numeric/ode.rs.
fn step(t: f32, s: vec3<f32>, dt: f32) -> vec3<f32> {
    let k1 = rates(t, s);
    var next: vec3<f32>;
    switch params.method {
        case 0u: {
            next = s + dt * k1;
        }
        case 1u: {
            let k2 = rates(t + dt, s + dt * k1);
            next = s + dt / 2.0 * (k1 + k2);
        }
        default: {
            let k2 = rates(t + dt / 2.0, s + dt / 2.0 * k1);
            let k3 = rates(t + dt / 2.0, s + dt / 2.0 * k2);
            let k4 = rates(t + dt, s + dt * k3);
            next = s + dt / 6.0 * (k1 + 2.0 * k2 + 2.0 * k3 + k4);
        }
    }
    return next;
}

fn inside(s: vec3<f32>) -> bool {
    return rc_finite(s.x) && rc_finite(s.y) && rc_finite(s.z)
        && all(s >= params.lo.xyz) && all(s <= params.hi.xyz);
}

// Where a particle that left starts again: another particle's start, a different one each
// frame (`shift`), so a start the flow leaves at once (near the walls, where it's fast) is
// only visited for a frame. Going back to its own start, such a particle left again every
// frame and sat still (2.7% of the Lorenz preset's). With one particle, its own.
fn other_start(i: u32) -> u32 {
    if (params.count < 2u) {
        return i;
    }
    return (i + 1u + params.shift % (params.count - 1u)) % params.count;
}

@compute @workgroup_size(256)
fn step_particles(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if (i >= params.count) {
        return;
    }
    var s = states[i].xyz;
    var restarted = false;
    for (var k = 0u; k < params.steps; k++) {
        s = step(params.t + f32(k) * params.dt, s, params.dt);
        if (!inside(s)) {
            s = starts[other_start(i)].xyz;
            restarted = true;
            break;
        }
    }
    var speed = 1.0;
    if (params.speed != 0u) {
        speed = length(rates(params.t + f32(params.steps) * params.dt, s));
    }
    states[i] = vec4<f32>(s, speed);
    if (params.trail > 0u) {
        let first = i * params.trail;
        if (restarted) {
            // the whole trail collapses to the start, so no segment jumps across the box
            for (var k = 0u; k < params.trail; k++) {
                trails[first + k] = vec4<f32>(s, 1.0);
            }
        } else {
            trails[first + params.head] = vec4<f32>(s, 1.0);
        }
    }
}
