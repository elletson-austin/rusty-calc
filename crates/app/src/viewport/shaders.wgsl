// The viewport's pipelines: lines (curves, contours, axes), the 2D grid, surfaces (ported
// from the Python version's GLSL: basic_3d, grid, surface), and particles (Step 5e2).

struct Frame {
    view_proj: mat4x4<f32>,
    eye: vec4<f32>,        // camera position (w unused)
    light: vec4<f32>,      // light position (w unused)
    viewport: vec2<f32>,   // target size, in physical pixels
    line_width: f32,       // in physical pixels
    grid_alpha: f32,
    clip_lo: vec4<f32>,    // the 3D box (w unused): nothing outside it is drawn
    clip_hi: vec4<f32>,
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
    @location(1) is_major: f32,
};

@vertex
fn vs_grid(
    @builtin(vertex_index) vertex: u32,
    @location(0) p0: vec3<f32>, @location(1) c0: vec3<f32>, @location(2) major0: f32,
    @location(3) p1: vec3<f32>, @location(4) c1: vec3<f32>,
) -> GridOut {
    let corner = segment_corner(p0, p1, vertex, 1.0);
    return GridOut(corner.position, mix(c0, c1, corner.end), major0);
}

@fragment
fn fs_grid(in: GridOut) -> @location(0) vec4<f32> {
    // major lines brighter and more opaque, minor lines dimmer
    var alpha = frame.grid_alpha;
    var color = in.color;
    if (in.is_major > 0.5) {
        color = mix(in.color, vec3<f32>(1.0), 0.6);
        alpha = alpha * 1.2;
    } else {
        alpha = alpha * 0.6;
    }
    return vec4<f32>(color, min(alpha, 1.0));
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
    let view_dir = normalize(frame.eye.xyz - in.world);
    var normal = normalize(in.normal);
    // Two-sided lighting: a surface has no "outside", so light whichever side we see.
    if (dot(normal, view_dir) < 0.0) {
        normal = -normal;
    }
    let light_dir = normalize(frame.light.xyz - in.world);

    let ambient = 0.3;
    let diffuse = max(dot(normal, light_dir), 0.0);
    let specular = 0.4 * pow(max(dot(view_dir, reflect(-light_dir, normal)), 0.0), 32.0);
    return vec4<f32>((ambient + diffuse + specular) * in.color, 1.0);
}

// ---- particles (Step 5e2) ---------------------------------------------------------------
// A flow's particles, read straight from the buffer the compute pass steps (flow.wgsl):
// one instance per particle, six vertices (two triangles) making a square of `look.size`
// pixels, the same size however far away.

struct Look {
    color: vec4<f32>,  // w unused
    size: f32,         // in physical pixels
};

@group(1) @binding(0) var<storage, read> particles: array<vec4<f32>>;
@group(1) @binding(1) var<uniform> look: Look;

struct ParticleOut {
    @builtin(position) position: vec4<f32>,
    @location(0) world: vec3<f32>,
};

@vertex
fn vs_particle(@builtin(vertex_index) vertex: u32, @builtin(instance_index) index: u32) -> ParticleOut {
    var xs = array<f32, 6>(-1.0, 1.0, 1.0, -1.0, 1.0, -1.0);
    var ys = array<f32, 6>(-1.0, -1.0, 1.0, -1.0, 1.0, 1.0);
    let world = particles[index].xyz;
    let clip = frame.view_proj * vec4<f32>(world, 1.0);
    let offset = vec2<f32>(xs[vertex], ys[vertex]) * look.size * 0.5 / (frame.viewport * 0.5);
    return ParticleOut(vec4<f32>(clip.xy + offset * clip.w, clip.zw), world);
}

@fragment
fn fs_particle(in: ParticleOut) -> @location(0) vec4<f32> {
    if (outside_box(in.world)) {
        discard;
    }
    return vec4<f32>(look.color.xyz, 1.0);
}
