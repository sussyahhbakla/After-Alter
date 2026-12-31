// iris.wgsl where a map gives every pixel an iris of its own size. The rows' sums are made
// once, of the picture at a half, a quarter, and so on; a pixel takes them from the size at
// which its iris is some rows high, in time that does not grow with the radius.
struct Level {
    // Where the picture's corner is in the pixels of `roi`, and its texels in one of them.
    origin: vec2f,
    scale: f32,
    // The first of its sums.
    base: u32,
    size: vec2u,
    padding: vec2u,
}
struct Map {
    image: FxImage,
    distance: FxImage,
    halves: FxImage,
    roi: vec4i,
    layer: vec4i,
    store: u32,
    repeats: u32,
    linear: u32,
    levels: u32,
    // The iris at a distance of 1: its height in pixels of `roi`, and what a pixel of it and
    // of what the ring leaves count together; the height of that and how many rows are enough.
    high: f32,
    weight: f32,
    inner_high: f32,
    inner_weight: f32,
    rows: f32,
    level: u32,
    padding: vec2u,
    level_at: array<Level, 12>,
    // From the top of each down to where a row starts: the areas left of its left and of its
    // right side, the first two of the whole.
    areas: array<vec4f, 130>,
}
@group(0) @binding(0) var<uniform> u: Map;
@group(0) @binding(1) var light: texture_2d<f32>;
@group(0) @binding(2) var distances: texture_2d<f32>;
@group(0) @binding(3) var out: texture_storage_2d<WORKING_FORMAT, write>;
@group(0) @binding(4) var<storage, read_write> sums: array<vec4f>;
@group(0) @binding(5) var halves: texture_2d<f32>;

fn shown(sum: vec4f) -> vec4f {
    var rgb = sum.rgb / max(sum.a, 1e-6);
    if u.linear != 0u { rgb = sign(rgb) * pow(abs(rgb), vec3f(1.0 / 2.2)); }
    return fx_stored(fx_output(rgb, sum.a, u32(u.store == 1u)), max(u.store, 1u));
}

const LANES: u32 = 64u;
var<workgroup> parts: array<vec4f, 64>;

// A row of the picture, each texel's sum with all before it.
@compute @workgroup_size(64)
fn add_up(@builtin(workgroup_id) group: vec3u, @builtin(local_invocation_index) lane: u32) {
    let level = u.level_at[u.level];
    let row = level.base + group.y * (level.size.x + 1u);
    let each = (level.size.x + LANES - 1u) / LANES;
    let low = lane * each;
    let high = min(low + each, level.size.x);
    var sum = vec4f(0.0);
    for (var x = low; x < high; x++) { sum += fx_load(light, u.image, vec2i(vec2u(x, group.y)), false); }
    parts[lane] = sum;
    workgroupBarrier();
    for (var d = 1u; d < LANES; d *= 2u) {
        var before = vec4f(0.0);
        if lane >= d { before = parts[lane - d]; }
        workgroupBarrier();
        parts[lane] += before;
        workgroupBarrier();
    }
    sum = parts[lane] - sum;
    if lane == 0u { sums[row] = vec4f(0.0); }
    for (var x = low; x < high; x++) {
        sum += fx_load(light, u.image, vec2i(vec2u(x, group.y)), false);
        sums[row + x + 1u] = sum;
    }
}

// All of a row up to `x`, in texels from its first one's side.
fn up_to(level: Level, row: u32, x: f32) -> vec4f {
    let wide = f32(level.size.x);
    let inside = clamp(x, 0.0, wide);
    let i = min(u32(inside), level.size.x - 1u);
    var sum = mix(sums[row + i], sums[row + i + 1u], inside - f32(i));
    if u.repeats != 0u && x != inside {
        // The side's own texel goes on.
        sum += (sums[row + i + 1u] - sums[row + i]) * (x - inside);
    }
    return sum;
}
fn area(y: f32) -> vec4f {
    let t = clamp(y, 0.0, 1.0) * 128.0;
    let i = min(u32(t), 127u);
    return mix(u.areas[i], u.areas[i + 1u], t - f32(i));
}
fn summed(p: vec2f, size: f32) -> vec4f {
    var index = 0u;
    while index + 1u < u.levels && u.high * size * u.level_at[index].scale > u.rows { index++; }
    let level = u.level_at[index];
    let at = (p - level.origin) * level.scale;
    // Texels in an iris of one pixel.
    let one = size * level.scale;
    let high = u.high * one;
    let inner = u.inner_high * one;
    let whole = u.weight / (one * one);
    let less = u.inner_weight / (one * one);
    let last = i32(floor(at.y + high));
    var sum = vec4f(0.0);
    for (var y = i32(floor(at.y - high)); y <= last; y++) {
        var line = y;
        if u.repeats != 0u { line = clamp(y, 0, i32(level.size.y) - 1); }
        if line < 0 || line >= i32(level.size.y) { continue; }
        let row = level.base + u32(line) * (level.size.x + 1u);
        // What is above it in the picture comes from below in the iris.
        let from_top = (vec2f(at.y - f32(y + 1), at.y - f32(y)) / high + 1.0) * 0.5;
        let part = clamp(from_top, vec2f(0.0), vec2f(1.0));
        var tall = (part.y - part.x) * 2.0 * high;
        if tall > 1e-5 {
            let ends = (area(part.y) - area(part.x)).xy * one * one / tall;
            sum += (up_to(level, row, at.x - ends.x) - up_to(level, row, at.x - ends.y)) * (tall * whole);
        }
        if less == 0.0 { continue; }
        let inside = clamp((vec2f(at.y - f32(y + 1), at.y - f32(y)) / inner + 1.0) * 0.5, vec2f(0.0), vec2f(1.0));
        tall = (inside.y - inside.x) * 2.0 * inner;
        if tall > 1e-5 {
            let ends = (area(inside.y) - area(inside.x)).zw * one * one / tall;
            sum += (up_to(level, row, at.x - ends.x) - up_to(level, row, at.x - ends.y)) * (tall * less);
        }
    }
    return sum;
}

// Below so many pixels from its middle up and down an iris is summed pixel by pixel; below
// so many its rows are, for every pixel.
const SMALL: f32 = 4.5;
const MEDIUM: f32 = 12.0;

// At half the size: a bit less than that as well, for the pixels between.
@compute @workgroup_size(8, 8)
fn spread(@builtin(global_invocation_id) id: vec3u) {
    let xy = u.roi.xy + vec2i(id.xy);
    if any(xy >= u.roi.zw) { return; }
    let p = vec2f(xy) + 0.5;
    let size = fx_bilinear(distances, u.distance, p, false).r;
    var c = vec4f(0.0, 0.0, 0.0, -1.0);
    if u.high * size > MEDIUM * 0.375 { c = shown(summed(p, size)); }
    textureStore(out, vec2i(id.xy), c);
}

fn direct(xy: vec2i, size: f32) -> vec4f {
    let high = u.high * size;
    let inner = u.inner_high * size;
    let reach = i32(ceil(high));
    var sum = vec4f(0.0);
    for (var y = -reach; y <= reach; y++) {
        let row = vec2f(f32(y) - 0.5, f32(y) + 0.5);
        let part = clamp((row / high + 1.0) * 0.5, vec2f(0.0), vec2f(1.0));
        let inside = clamp((row / inner + 1.0) * 0.5, vec2f(0.0), vec2f(1.0));
        let tall = vec2f(part.y - part.x, inside.y - inside.x) * 2.0 * vec2f(high, inner);
        if tall.x <= 1e-5 { continue; }
        let outer_ends = (area(part.y) - area(part.x)).xy * size * size / tall.x;
        let inner_ends = (area(inside.y) - area(inside.x)).zw * size * size / max(tall.y, 1e-5);
        let last = i32(floor(outer_ends.y + 0.5));
        for (var x = i32(floor(outer_ends.x + 0.5)); x <= last; x++) {
            let texel = vec2f(f32(x) - 0.5, f32(x) + 0.5);
            let whole = saturate(min(texel.y, outer_ends.y) - max(texel.x, outer_ends.x)) * tall.x;
            let less = saturate(min(texel.y, inner_ends.y) - max(texel.x, inner_ends.x)) * tall.y;
            var q = xy - vec2i(x, y);
            if u.repeats != 0u { q = clamp(q, u.layer.xy, u.layer.zw - 1); }
            sum += fx_bilinear(light, u.image, vec2f(q) + 0.5, false) * (whole * u.weight + less * u.inner_weight);
        }
    }
    return sum / (size * size);
}

@compute @workgroup_size(8, 8)
fn resolve(@builtin(global_invocation_id) id: vec3u) {
    let xy = u.roi.xy + vec2i(id.xy);
    if any(xy >= u.roi.zw) { return; }
    let p = vec2f(xy) + 0.5;
    let size = fx_bilinear(distances, u.distance, p, false).r;
    let high = u.high * size;
    var c = vec4f(0.0);
    var all = 0.0;
    if high >= MEDIUM {
        let at = (p - u.halves.origin) * u.halves.scale - 0.5;
        let base = floor(at);
        let f = at - base;
        for (var i = 0; i < 4; i++) {
            let o = vec2i(i & 1, i >> 1u);
            let tap = fx_load(halves, u.halves, vec2i(base) + o, false);
            let part = mix(1.0 - f, f, vec2f(o));
            if tap.a != -1.0 {
                c += tap * part.x * part.y;
                all += part.x * part.y;
            }
        }
    }
    if all > 0.0 {
        c = fx_stored(c / all, max(u.store, 1u));
    } else if high >= SMALL {
        c = shown(summed(p, size));
    } else if high < 0.5 {
        c = shown(fx_bilinear(light, u.image, p, false));
    } else {
        c = shown(direct(xy, size));
    }
    textureStore(out, vec2i(id.xy), c);
}
