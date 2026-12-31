struct Bezier {
    image: FxImage,
    roi: vec4f,
    layer: vec4f,
    mesh: u32,
    store: u32,
    points: array<vec4f, 8>,
}
@group(0) @binding(0) var<uniform> u: Bezier;
@group(0) @binding(1) var src: texture_2d<f32>;

struct Vertex {
    @builtin(position) position: vec4f,
    @location(0) @interpolate(perspective, centroid) read_at: vec2f,
}

fn bernstein(t: f32) -> vec4f {
    let s = 1. - t;
    return vec4f(s*s*s, 3.*s*s*t, 3.*s*t*t, t*t*t);
}

@vertex
fn vertex(@builtin(vertex_index) index: u32, @builtin(instance_index) row: u32) -> Vertex {
    let q = vec2f(vec2u(index >> 1u, row + (index & 1u))) / f32(u.mesh);
    let x = bernstein(q.x);
    let y = bernstein(q.y);
    var at = vec2f(0.);
    for (var i = 0u; i < 4u; i++) {
        let a = u.points[2u*i];
        let b = u.points[2u*i+1u];
        at += x[i] * (a.xy*y.x + a.zw*y.y + b.xy*y.z + b.zw*y.w);
    }
    let clip = (at - u.roi.xy) / u.roi.zw * 2. - 1.;
    return Vertex(vec4f(clip.x, -clip.y, 0., 1.), u.layer.xy + q * u.layer.zw);
}

@fragment
fn fragment(v: Vertex) -> @location(0) vec4f {
    // Coverage comes from the rasterizer. Do not mix in transparent
    // texels outside the patch a second time at partially covered edges.
    let at = clamp(v.read_at, u.layer.xy + 0.5, u.layer.xy + u.layer.zw - 0.5);
    return fx_stored(fx_bilinear(src, u.image, at, false), u.store);
}
