// Every pixel's light from all of the iris (iris.rs), row by row of it. From one pixel to
// the next a row takes one in at its one end and leaves one out at the other, so only the
// first of a group of 256 adds up whole rows.
struct Iris {
    image: FxImage,
    roi: vec4i,
    layer: vec4i,
    count: u32,
    store: u32,
    repeats: u32,
    linear: u32,
    spans: array<vec4f, 384>,
}
@group(0) @binding(0) var<uniform> u: Iris;
@group(0) @binding(1) var light: texture_2d<f32>;
@group(0) @binding(2) var out: texture_storage_2d<WORKING_FORMAT, write>;

const LANES: u32 = 256u;
// Off the middle between two of the 256 places the GPU has from texel to texel, whichever
// way it rounds.
const BIAS: vec2f = vec2f(1.0 / 1024.0);
var<workgroup> sums: array<vec4f, 256>;

fn at(p: vec2f) -> vec4f {
    var q = p;
    if u.repeats != 0u { q = clamp(p, vec2f(u.layer.xy) + 0.5, vec2f(u.layer.zw) - 0.5); }
    return fx_filtered(light, u.image, q + BIAS);
}

fn shown(sum: vec4f) -> vec4f {
    var rgb = sum.rgb / max(sum.a, 1e-6);
    if u.linear != 0u { rgb = sign(rgb) * pow(abs(rgb), vec3f(1.0 / 2.2)); }
    return fx_stored(fx_output(rgb, sum.a, u32(u.store == 1u)), max(u.store, 1u));
}

@compute @workgroup_size(256)
fn main(@builtin(workgroup_id) group: vec3u, @builtin(local_invocation_index) lane: u32) {
    let first = vec2i(u.roi.x + i32(group.x * LANES), u.roi.y + i32(group.y));
    let start = vec2f(first) + 0.5;
    var sum = vec4f(0.0);
    for (var e = lane; e < u.count; e += LANES) {
        let row = u.spans[e];
        let left = -row.x - 0.5;
        let right = -row.y - 0.5;
        let last = i32(floor(right + 0.5));
        for (var i = i32(floor(left + 0.5)); i <= last; i += 2) {
            // Two texels at once, as much of each as the row covers.
            let x = vec2f(f32(i), f32(i + 1));
            let covered = saturate(min(x + 0.5, vec2f(right)) - max(x - 0.5, vec2f(left)));
            let both = covered.x + covered.y;
            if both > 0.0 {
                sum += at(start + vec2f(-x.x - covered.y / both, row.z)) * (both * row.w);
            }
        }
    }
    sums[lane] = sum;
    workgroupBarrier();
    var step = vec4f(0.0);
    if lane > 0u {
        let p = start + vec2f(f32(lane), 0.0);
        for (var e = 0u; e < u.count; e++) {
            let row = u.spans[e];
            step += (at(p + row.xz) - at(p + row.yz)) * row.w;
        }
    }
    for (var d = LANES / 2u; d > 0u; d /= 2u) {
        if lane < d { sums[lane] += sums[lane + d]; }
        workgroupBarrier();
    }
    if lane > 0u { sums[lane] = step; }
    workgroupBarrier();
    for (var d = 1u; d < LANES; d *= 2u) {
        var before = vec4f(0.0);
        if lane >= d { before = sums[lane - d]; }
        workgroupBarrier();
        sums[lane] += before;
        workgroupBarrier();
    }
    let p = first + vec2i(i32(lane), 0);
    if p.x < u.roi.z && p.y < u.roi.w { textureStore(out, p - u.roi.xy, shown(sums[lane])); }
}
