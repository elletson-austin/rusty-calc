// The viewport's pipelines: lines (curves, contours, axes), the 2D grid, surfaces (ported
// from the Python version's GLSL: basic_3d, grid, surface), particles (Step 5e2), and the
// cells of a map's picture (gpu-compute.md, G5).

struct Frame {
    view_proj: mat4x4<f32>,
    eye: vec4<f32>,        // camera position (w unused)
    light: vec4<f32>,      // light position (w unused)
    viewport: vec2<f32>,   // target size, in physical pixels
    line_width: f32,       // in physical pixels
    grid_alpha: f32,
    clip_lo: vec4<f32>,    // the 3D box (w unused): nothing outside it is drawn
    clip_hi: vec4<f32>,
    scale: vec4<f32>,      // the 3D box's scales (w unused): a world point is drawn at p / scale
};

@group(0) @binding(0) var<uniform> frame: Frame;

// Whether a point is outside the 3D box. A sliver of slack, so the box's own edges (which lie
// exactly on its walls) aren't half cut away by rounding.
fn outside_box(world: vec3<f32>) -> bool {
    let slack = (frame.clip_hi.xyz - frame.clip_lo.xyz) * 1e-4;
    return any(world < frame.clip_lo.xyz - slack) || any(world > frame.clip_hi.xyz + slack);
}

// ---- thick lines ------------------------------------------------------------------------
// GPUs only draw 1-pixel lines, so each segment is drawn as a quad: one instance per
// segment, six vertices (two triangles) per quad, pushed out sideways in screen space so
// the width is the same in pixels however far away the line is.

struct Corner {
    position: vec4<f32>,
    end: f32,          // 0 at the segment's start, 1 at its end
};

fn segment_corner(p0: vec3<f32>, p1: vec3<f32>, vertex: u32, width: f32) -> Corner {
    // (which end, which side) for the six corners of the two triangles
    var ends = array<f32, 6>(0.0, 1.0, 1.0, 0.0, 1.0, 0.0);
    var sides = array<f32, 6>(-1.0, -1.0, 1.0, -1.0, 1.0, 1.0);
    let end = ends[vertex];
    let side = sides[vertex];

    let clip0 = frame.view_proj * vec4<f32>(p0, 1.0);
    let clip1 = frame.view_proj * vec4<f32>(p1, 1.0);
    if (clip0.w <= 0.0 || clip1.w <= 0.0) {
        return Corner(vec4<f32>(0.0), end); // behind the camera: draw nothing
    }
    let screen0 = clip0.xy / clip0.w * frame.viewport * 0.5;
    let screen1 = clip1.xy / clip1.w * frame.viewport * 0.5;
    var direction = screen1 - screen0;
    if (length(direction) < 1e-6) {
        direction = vec2<f32>(1.0, 0.0);
    }
    let normal = normalize(vec2<f32>(-direction.y, direction.x));
    let offset = normal * side * frame.line_width * width * 0.5 / (frame.viewport * 0.5);

    let clip = mix(clip0, clip1, end);
    return Corner(vec4<f32>(clip.xy + offset * clip.w, clip.zw), end);
}

struct LineOut {
    @builtin(position) position: vec4<f32>,
    @location(0) color: vec3<f32>,
    @location(1) world: vec3<f32>,
};

@vertex
fn vs_line(
    @builtin(vertex_index) vertex: u32,
    @location(0) p0: vec3<f32>, @location(1) c0: vec3<f32>, @location(2) w0: f32,
    @location(3) p1: vec3<f32>, @location(4) c1: vec3<f32>, @location(5) w1: f32,
) -> LineOut {
    // a segment's width is its start's (both ends have the same one)
    let corner = segment_corner(p0, p1, vertex, w0);
    return LineOut(corner.position, mix(c0, c1, corner.end), mix(p0, p1, corner.end));
}

@fragment
fn fs_line(in: LineOut) -> @location(0) vec4<f32> {
    if (outside_box(in.world)) {
        discard;
    }
    return vec4<f32>(in.color, 1.0);
}

// ---- 2D grid ----------------------------------------------------------------------------

struct GridOut {
    @builtin(position) position: vec4<f32>,
    @location(0) color: vec3<f32>,
    @location(1) alpha: f32,
};

@vertex
fn vs_grid(
    @builtin(vertex_index) vertex: u32,
    @location(0) p0: vec3<f32>, @location(1) c0: vec3<f32>, @location(2) style0: vec2<f32>,
    @location(3) p1: vec3<f32>, @location(4) c1: vec3<f32>,
) -> GridOut {
    // style0 is (opacity, width) of the segment's first vertex; both ends agree
    let corner = segment_corner(p0, p1, vertex, style0.y);
    return GridOut(corner.position, mix(c0, c1, corner.end), style0.x);
}

@fragment
fn fs_grid(in: GridOut) -> @location(0) vec4<f32> {
    // each line's own opacity (render's GridLevel), scaled by the frame's
    return vec4<f32>(in.color, min(in.alpha * frame.grid_alpha, 1.0));
}

// ---- surfaces ---------------------------------------------------------------------------

struct SurfaceOut {
    @builtin(position) position: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec3<f32>,
};

@vertex
fn vs_surface(
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec3<f32>,
) -> SurfaceOut {
    return SurfaceOut(frame.view_proj * vec4<f32>(position, 1.0), position, normal, color);
}

@fragment
fn fs_surface(in: SurfaceOut) -> @location(0) vec4<f32> {
    if (outside_box(in.world)) {
        discard;
    }
    // a zero normal means flat colour, unlit (a 2D contour's filled bands: render's bands.rs)
    if (dot(in.normal, in.normal) == 0.0) {
        return vec4<f32>(in.color, 1.0);
    }
    // lit as drawn: the point at world / scale, its normal times scale (a normal goes by
    // the inverse transpose of the drawing's diagonal map); eye and light are drawn-space
    let drawn = in.world / frame.scale.xyz;
    let view_dir = normalize(frame.eye.xyz - drawn);
    var normal = normalize(in.normal * frame.scale.xyz);
    // Two-sided lighting: a surface has no "outside", so light whichever side we see.
    if (dot(normal, view_dir) < 0.0) {
        normal = -normal;
    }
    let light_dir = normalize(frame.light.xyz - drawn);

    // a normal of length 2 (render's SOFT_NORMAL) asks for soft light: its colour is data
    // (a modulus surface's hue), so the shaded side stays readable
    let soft = length(in.normal) > 1.5;
    let ambient = select(0.3, 0.65, soft);
    let diffuse = select(1.0, 0.35, soft) * max(dot(normal, light_dir), 0.0);
    let shine = pow(max(dot(view_dir, reflect(-light_dir, normal)), 0.0), 32.0);
    let specular = select(0.4, 0.2, soft) * shine;
    return vec4<f32>((ambient + diffuse + specular) * in.color, 1.0);
}

// ---- particles (Steps 5e2, 5e3) ----------------------------------------------------------
// A flow's particles, read straight from the buffer the compute pass steps (flow.wgsl):
// one instance per particle, six vertices (two triangles) making a square of `look.size`
// pixels, the same size however far away. With `speed`, slow particles are dim and fast
// ones bright; with `trails`, each one's last positions are drawn behind it, fading.

struct Look {
    color: vec4<f32>,  // w unused
    size: f32,         // in physical pixels
    speed: u32,        // 1: colored by speed (the state's w)
    trail: u32,        // positions per trail; 0: none
    head: u32,         // the newest trail slot
    scale: f32,        // a typical speed: the box's size per unit of time
};

@group(1) @binding(0) var<storage, read> particles: array<vec4<f32>>;
@group(1) @binding(1) var<uniform> look: Look;
@group(1) @binding(2) var<storage, read> trail_points: array<vec4<f32>>;

const BACKGROUND_RGB = vec3<f32>(0.08235, 0.08627, 0.09020); // #151617, gpu.rs's BACKGROUND

struct ParticleOut {
    @builtin(position) position: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) speed: f32,
};

@vertex
fn vs_particle(@builtin(vertex_index) vertex: u32, @builtin(instance_index) index: u32) -> ParticleOut {
    // the square's corners, (−1, −1) (1, −1) (1, 1) (−1, −1) (1, 1) (−1, 1), worked out
    // rather than read from a local array: an indexed local array is slow on some GPUs
    // (measured in 5e4: tests/perf.rs)
    let corner = vec2<f32>(
        select(-1.0, 1.0, vertex == 1u || vertex == 2u || vertex == 4u),
        select(-1.0, 1.0, vertex == 2u || vertex == 4u || vertex == 5u),
    );
    let state = particles[index];
    let clip = frame.view_proj * vec4<f32>(state.xyz, 1.0);
    let offset = corner * look.size * 0.5 / (frame.viewport * 0.5);
    return ParticleOut(vec4<f32>(clip.xy + offset * clip.w, clip.zw), state.xyz, state.w);
}

// The line's color, or with `speed` from dim (slow) to bright (fast), on a log scale
// around the typical speed.
fn particle_color(speed: f32) -> vec3<f32> {
    if (look.speed == 0u) {
        return look.color.xyz;
    }
    let f = clamp(log2(max(speed, 1e-20) / look.scale) / 8.0 + 0.5, 0.0, 1.0);
    return mix(look.color.xyz * 0.35, mix(look.color.xyz, vec3<f32>(1.0), 0.75), f);
}

@fragment
fn fs_particle(in: ParticleOut) -> @location(0) vec4<f32> {
    if (outside_box(in.world)) {
        discard;
    }
    return vec4<f32>(particle_color(in.speed), 1.0);
}

struct TrailOut {
    @builtin(position) position: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) age: f32,      // 0 at the particle, 1 at the trail's end
    @location(2) drawn: f32,    // 0 for a segment of no length (a trail just started)
};

// One instance per segment: particle index / (trail − 1), segment index % (trail − 1),
// from the position `j` frames old to the one before it.
@vertex
fn vs_trail(@builtin(vertex_index) vertex: u32, @builtin(instance_index) instance: u32) -> TrailOut {
    let segments = look.trail - 1u;
    let particle = instance / segments;
    let j = instance % segments;
    let first = particle * look.trail;
    let a = trail_points[first + (look.head + look.trail - j) % look.trail].xyz;
    let b = trail_points[first + (look.head + look.trail - j - 1u) % look.trail].xyz;
    let corner = segment_corner(a, b, vertex, 0.5);
    let age = (f32(j) + corner.end) / f32(segments);
    let drawn = select(0.0, 1.0, distance(a, b) > 0.0);
    return TrailOut(corner.position, mix(a, b, corner.end), age, drawn);
}

@fragment
fn fs_trail(in: TrailOut) -> @location(0) vec4<f32> {
    if (in.drawn < 0.5 || outside_box(in.world)) {
        discard;
    }
    return vec4<f32>(mix(look.color.xyz, BACKGROUND_RGB, 0.25 + 0.75 * in.age), 1.0);
}

// ---- dots of a map's diagram -------------------------------------------------------------
// One instance a dot, a quad round its point, `size` line widths across whatever the zoom.

struct DotOut {
    @builtin(position) position: vec4<f32>,
    @location(0) color: vec3<f32>,
    @location(1) world: vec3<f32>,
    @location(2) corner: vec2<f32>,  // -1 to 1 across the dot
};

// Low enough that the chaotic parts show where the values are dense.
const DOT_ALPHA: f32 = 0.35;

@vertex
fn vs_dot(
    @builtin(vertex_index) vertex: u32,
    @location(0) point: vec3<f32>, @location(1) color: vec3<f32>, @location(2) size: f32,
) -> DotOut {
    let corner = vec2<f32>(
        select(-1.0, 1.0, vertex == 1u || vertex == 2u || vertex == 4u),
        select(-1.0, 1.0, vertex == 2u || vertex == 4u || vertex == 5u),
    );
    let clip = frame.view_proj * vec4<f32>(point, 1.0);
    let offset = corner * frame.line_width * size * 0.5 / (frame.viewport * 0.5);
    return DotOut(vec4<f32>(clip.xy + offset * clip.w, clip.zw), color, point, corner);
}

@fragment
fn fs_dot(in: DotOut) -> @location(0) vec4<f32> {
    if (outside_box(in.world) || dot(in.corner, in.corner) > 1.6) {
        discard;
    }
    return vec4<f32>(in.color, DOT_ALPHA);
}

// ---- pictures of maps (G5) ---------------------------------------------------------------
// One rectangle in the xy plane, a cell to each point of the grid; a fragment reads its
// cell's state from the buffer the compute pass steps (picture.wgsl).

struct Picture {
    lo: vec2<f32>,
    d: vec2<f32>,
    start: vec2<f32>,
    across: u32,
    up: u32,
    steps: u32,
    iterations: u32,
    first: u32,
    fixed_start: u32,
    domain: u32,
};

@group(1) @binding(3) var<uniform> picture: Picture;
@group(1) @binding(4) var<storage, read> cell_states: array<vec4<f32>>;
// the colormap (render::pictures::ramp), evenly sampled
@group(1) @binding(5) var<uniform> ramp: array<vec4<f32>, 65>;

struct CellsOut {
    @builtin(position) position: vec4<f32>,
    @location(0) cell: vec2<f32>,  // in cells from the rectangle's corner
};

@vertex
fn vs_cells(@builtin(vertex_index) vertex: u32) -> CellsOut {
    let corner = vec2<f32>(
        select(0.0, 1.0, vertex == 1u || vertex == 2u || vertex == 4u),
        select(0.0, 1.0, vertex == 2u || vertex == 4u || vertex == 5u),
    );
    let cell = corner * vec2<f32>(f32(picture.across), f32(picture.up));
    // each point is its cell's centre
    let world = picture.lo + (cell - vec2<f32>(0.5)) * picture.d;
    return CellsOut(frame.view_proj * vec4<f32>(world, 0.0, 1.0), cell);
}

// Domain coloring, the rule of render::pictures::domain_color: the hue is the value's angle,
// the lightness its size (black at 0, white toward infinity), grey where there's no value.
// NaN and infinity are read off the bits, which no compiler folds away.
fn domain_color(w: vec2<f32>) -> vec3<f32> {
    let bits = bitcast<vec2<u32>>(w) & vec2<u32>(0x7fffffffu);
    if (any(bits > vec2<u32>(0x7f800000u))) {
        return vec3<f32>(0.5);
    }
    if (any(bits == vec2<u32>(0x7f800000u))) {
        return vec3<f32>(1.0);
    }
    let big = max(abs(w.x), abs(w.y));
    if (big == 0.0) {
        return vec3<f32>(0.0);
    }
    // Scaled by 2^-100 where the squares would overflow. (Not divided by `big`: near f32's
    // top 1/big is subnormal, which a GPU flushes to 0, and a huge value would draw black.)
    let huge = big > 1.0e18;
    let v = w * select(1.0, 7.888609e-31, huge);
    let root = sqrt(length(v)) * select(1.0, 1.1258999e15, huge);
    let light = root / (1.0 + root);
    let turn = fract(atan2(v.y, v.x) / 6.2831853) * 6.0;
    let k = (vec3<f32>(turn) + vec3<f32>(0.0, 4.0, 2.0)) % vec3<f32>(6.0);
    let pure = clamp(abs(k - vec3<f32>(3.0)) - vec3<f32>(1.0), vec3<f32>(0.0), vec3<f32>(1.0));
    return vec3<f32>(light) + (1.0 - abs(2.0 * light - 1.0)) * (pure - vec3<f32>(0.5));
}

@fragment
fn fs_cells(in: CellsOut) -> @location(0) vec4<f32> {
    let i = min(u32(max(in.cell.x, 0.0)), picture.across - 1u);
    let j = min(u32(max(in.cell.y, 0.0)), picture.up - 1u);
    let state = cell_states[j * picture.across + i];
    if (picture.domain != 0u) {
        // one step: the state holds the value
        return vec4<f32>(domain_color(state.xy), 1.0);
    }
    if (state.w == 0.0) {
        return vec4<f32>(0.0, 0.0, 0.0, 1.0); // the run still goes on
    }
    var t = 0.0;
    if (picture.steps > 0u) {
        t = clamp(log(1.0 + state.z) / log(1.0 + f32(picture.steps)), 0.0, 1.0);
    }
    let at = t * 64.0;
    let k = min(u32(at), 63u);
    return mix(ramp[k], ramp[k + 1u], at - f32(k));
}
