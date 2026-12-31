// Camera-Shake Deblur: a frame that a jolt of the camera smeared gets the
// detail of the sharp frames beside it. `deblur.rs` runs the passes in the
// order they stand here:
//
//   measure, gather      how steep a frame's edges are, in every direction
//   decide               whether this frame is smeared, how, and what mends it
//   average, halve       the frames on a small grid, in light
//   pair, gate           what the motion is looked for in (`flow.wgsl`)
//   agree, sum, solve    the motion as smooth fields, without what is odd
//   trace, stroke        the smear, now that a sharp frame lies on this one
//   calm, nudge, settle  the motion once more, by the frames themselves
//   bring, lows, even, judge, soften     where the other frame fits
//   lights, gains        how much brighter this frame is there
//   mend                 the frame
//
// Where nothing is smeared every pass after `decide` returns at once.

struct Deblur {
    // This frame, then the others: 1, 3, 5, 7 are before it, 2, 4, 6, 8
    // after it, the nearest first.
    frames: array<FxImage, 9>,
    // What is worked on: its corner and size in render pixels. Places in it
    // are counted from that corner.
    area: vec4i,
    roi: vec4i,
    // Cells of the grid the frames are compared on (xy) and of the one the
    // motion is looked for on (zw).
    grid: vec4i,
    // Fields of motion (xy) and of the smear (zw).
    fields: vec4i,
    // Render pixels along a cell of either grid (xy), cells of the second one
    // along a field of motion (z); w: 1 for the closer fit.
    steps: vec4i,
    // x: bit k: there is a frame k; y: which of the two that mend; how a
    // changed pixel is written (z) and one left alone (w).
    flags: vec4u,
    // x: the power that takes colours to light, y: Strength (1 is 100 %),
    // z: Shake Sensitivity (0 to 1), w: render pixels to a layer's.
    look: vec4f,
    // x: how far a fit looks around, in fields; y: what the wide fit counts
    // in the closer one, in cells; z: how many pixels off a vector counts
    // half (0: all count).
    fit: vec4f,
}

@group(0) @binding(0) var<uniform> u: Deblur;
@group(0) @binding(1) var t0: texture_2d<f32>;
@group(0) @binding(2) var t1: texture_2d<f32>;
@group(0) @binding(3) var t2: texture_2d<f32>;
@group(0) @binding(4) var t3: texture_2d<f32>;
@group(0) @binding(5) var t4: texture_2d<f32>;
@group(0) @binding(6) var t5: texture_2d<f32>;
@group(0) @binding(7) var t6: texture_2d<f32>;
@group(0) @binding(8) var t7: texture_2d<f32>;
@group(0) @binding(9) var t8: texture_2d<f32>;
@group(0) @binding(10) var out: texture_storage_2d<WORKING_FORMAT, write>;
@group(0) @binding(11) var<storage, read_write> state: array<vec4f>;
@group(0) @binding(12) var fits: texture_2d<f32>;

// `state`, 0: how much of the mending shows (x), the frames that mend, the
// better one first (yz, 0: none), how far the outline is smeared as well (w).
// 1: how much more light this frame has than those two (xy), what
// its brightness is evened out with: mean (z) and stretch (w).
// Then the smear of each of its fields (the tensor of a line, pixels squared)
// and whether there is anything to mend in it (w), what `trace` sums up for
// them, and what is known of the fields of motion: for one frame that mends
// and then the other.
const SMEARS: i32 = 2;
const TRACES: i32 = 66;
const MOTIONS: i32 = 578;
const PER_FIELD: i32 = 12;
// In a field: sums (3), wide motion (2), motion (2), and (`BOTH` in the place
// of the sums, which are done with by then):
const BOTH: i32 = 0;
const LOW: i32 = 7;
const EVEN: i32 = 8;
const LIGHT: i32 = 9;
const GAIN: i32 = 11;

fn field(source: i32, at: vec2i) -> i32 {
    return MOTIONS + PER_FIELD * ((source * u.fields.y + at.y) * u.fields.x + at.x);
}

const BETWEEN: f32 = 2.2;

// This frame (the only one some passes have).
fn frame0(p: vec2i) -> vec4f {
    return fx_load(t0, u.frames[0], p + u.area.xy - vec2i(u.frames[0].origin), false);
}
fn frame(k: i32, p: vec2i) -> vec4f {
    let image = u.frames[k];
    let q = p + u.area.xy - vec2i(image.origin);
    switch k {
        case 0: { return fx_load(t0, image, q, false); }
        case 1: { return fx_load(t1, image, q, false); }
        case 2: { return fx_load(t2, image, q, false); }
        case 3: { return fx_load(t3, image, q, false); }
        case 4: { return fx_load(t4, image, q, false); }
        case 5: { return fx_load(t5, image, q, false); }
        case 6: { return fx_load(t6, image, q, false); }
        case 7: { return fx_load(t7, image, q, false); }
        default: { return fx_load(t8, image, q, false); }
    }
}

// Brighter than white is pressed together: a lamp must not outweigh the rest.
fn press(v: vec3f) -> vec3f {
    return select(v, 2.0 - 1.0 / max(v, vec3f(1.0)), v > vec3f(1.0));
}
// The straight colour of a premultiplied one, as the eye sees it.
fn tone(c: vec4f) -> vec3f {
    if c.a <= 0.0 { return vec3f(0.0); }
    let v = max(c.rgb / c.a, vec3f(0.0));
    if u.look.x > 1.0 { return press(v); }
    return press(pow(v, vec3f(1.0 / BETWEEN)));
}
// A premultiplied colour in light, premultiplied. (Half floats must hold it.)
fn light(c: vec4f) -> vec4f {
    if c.a <= 0.0 { return vec4f(0.0); }
    let v = clamp(c.rgb / c.a, vec3f(0.0), vec3f(64.0));
    return vec4f(pow(v, vec3f(u.look.x)) * c.a, c.a);
}
// The straight colour of that, `gain` times as bright, as the eye sees it.
fn seen(c: vec4f, gain: f32) -> vec3f {
    if c.a <= 0.0 { return vec3f(0.0); }
    let power = select(1.0 / u.look.x, 1.0 / BETWEEN, u.look.x <= 1.0);
    return press(pow(max(c.rgb * gain / c.a, vec3f(0.0)), vec3f(power)));
}

fn along(t: vec3f, d: vec2f) -> f32 {
    return t.x * d.x * d.x + 2.0 * t.y * d.x * d.y + t.z * d.y * d.y;
}

// ---- How sharp a frame is ----

// The slope between four cells, each its brightness times alpha and its
// alpha: squares and product of both directions, and what they count.
fn slope(a: vec2f, b: vec2f, c: vec2f, d: vec2f) -> vec4f {
    let there = min(min(a.y, b.y), min(c.y, d.y));
    if there <= 0.0 { return vec4f(0.0); }
    let v = vec4f(a.x / a.y, b.x / b.y, c.x / c.y, d.x / d.y);
    let g = 0.5 * vec2f(v.y - v.x + v.w - v.z, v.z - v.x + v.w - v.y);
    return there * vec4f(g.x * g.x, g.x * g.y, g.y * g.y, 1.0);
}
// The same of the outline.
fn outline(a: vec2f, b: vec2f, c: vec2f, d: vec2f) -> vec4f {
    let g = 0.5 * vec2f(b.y - a.y + d.y - c.y, c.y - a.y + d.y - b.y);
    return vec4f(g.x * g.x, g.x * g.y, g.y * g.y, 1.0);
}

const SUMS: u32 = 7u;
var<workgroup> parts: array<array<vec4f, 64>, 7>;

fn summed(which: u32) -> vec4f {
    var sum = vec4f(0.0);
    for (var i = 0; i < 64; i++) { sum += parts[which][i]; }
    return sum;
}

// A block of 32 x 32 pixels: the slopes between cells of 1, 2 and 4 pixels
// along (0-2), those of the outline (3-5), and brightness, its square, alpha
// and light (6).
@compute @workgroup_size(8, 8)
fn measure(
    @builtin(workgroup_id) block: vec3u,
    @builtin(local_invocation_id) l: vec3u,
    @builtin(local_invocation_index) i: u32,
) {
    let at = 4 * vec2i(8u * block.xy + l.xy);
    let room = u.area.zw - at;
    var cells: array<vec2f, 64>;
    var sums: array<vec4f, 7>;
    for (var y = 0; y < min(8, room.y); y++) {
        for (var x = 0; x < min(8, room.x); x++) {
            let c = frame0(at + vec2i(x, y));
            let v = fx_luma(tone(c));
            cells[8 * y + x] = vec2f(v * c.a, c.a);
            if x < 4 && y < 4 {
                let l = pow(v, select(u.look.x, BETWEEN, u.look.x <= 1.0));
                sums[6] += c.a * vec4f(v, v * v, 1.0, l);
            }
        }
    }
    for (var s = 0; s < 3; s++) {
        let n = 4 >> u32(s);
        for (var y = 0; y < n; y++) {
            for (var x = 0; x < n; x++) {
                if any((vec2i(x, y) + 2) * (1 << u32(s)) > room) { continue; }
                let k = 8 * y + x;
                sums[s] += slope(cells[k], cells[k + 1], cells[k + 8], cells[k + 9]);
                sums[s + 3] += outline(cells[k], cells[k + 1], cells[k + 8], cells[k + 9]);
            }
        }
        for (var y = 0; y < n; y++) {
            for (var x = 0; x < n; x++) {
                let k = 16 * y + 2 * x;
                cells[8 * y + x] =
                    0.25 * (cells[k] + cells[k + 1] + cells[k + 8] + cells[k + 9]);
            }
        }
    }
    for (var s = 0u; s < SUMS; s++) { parts[s][i] = sums[s]; }
    workgroupBarrier();
    if i < SUMS {
        textureStore(out, vec2u(SUMS * block.x + i, block.y), summed(i));
    }
}

const WHOLE: i32 = 48;

// The blocks as fields, each with some of those around it: 8 columns, and 8
// rows for each of the first six sums (the mean slope, and how much of the
// field it tells of). The last row is of the whole frame: these six, then
// mean and variance of the brightness, how much there is, and the light.
@compute @workgroup_size(8, 8)
fn gather(@builtin(global_invocation_id) id: vec3u) {
    let p = vec2i(id.xy);
    if p.x > 7 || p.y > WHOLE { return; }
    let whole = p.y == WHOLE;
    let which = select(p.y / 8, p.x, whole);
    let at = vec2i(p.x, p.y % 8);
    if which > 6 || (!whole && any(at >= u.fields.zw)) {
        textureStore(out, p, vec4f(0.0));
        return;
    }
    let blocks = (u.area.zw + 31) / 32;
    let to_fields = vec2f(u.fields.zw) / vec2f(u.area.zw);
    var sum = vec4f(0.0);
    var most = 0.0;
    for (var y = 0; y < blocks.y; y++) {
        for (var x = 0; x < blocks.x; x++) {
            let d = (vec2f(vec2i(x, y)) * 32.0 + 16.0) * to_fields - vec2f(at) - 0.5;
            let w = select(exp(-0.5 * dot(d, d)), 1.0, whole);
            sum += w * textureLoad(t0, vec2i(7 * x + which, y), 0);
            most += w;
        }
    }
    if which == 6 {
        let n = max(sum.z, 1e-6);
        let mean = sum.x / n;
        let much = sum.z / f32(u.area.z * u.area.w);
        textureStore(out, p, vec4f(mean, max(sum.y / n - mean * mean, 0.0), much, sum.w / n));
        return;
    }
    let all = most * f32(1024 >> u32(2 * (which % 3)));
    textureStore(out, p, vec4f(sum.xyz / max(sum.w, 1e-6), sum.w / max(all, 1e-6)));
}

// ---- What to do ----

// What `gather` left of frame `k`.
fn measured(k: i32, p: vec2i) -> vec4f {
    switch k {
        case 0: { return textureLoad(t0, p, 0); }
        case 1: { return textureLoad(t1, p, 0); }
        case 2: { return textureLoad(t2, p, 0); }
        case 3: { return textureLoad(t3, p, 0); }
        case 4: { return textureLoad(t4, p, 0); }
        case 5: { return textureLoad(t5, p, 0); }
        case 6: { return textureLoad(t6, p, 0); }
        case 7: { return textureLoad(t7, p, 0); }
        default: { return textureLoad(t8, p, 0); }
    }
}
// Its mean brightness, the variance of that, how much of the area it covers,
// and its light.
fn moments(k: i32) -> vec4f { return measured(k, vec2i(6, WHOLE)); }
fn variance(k: i32) -> f32 { return max(moments(k).y, 1e-6); }

// Whether frame `k` is another picture than this one. (A clip with fewer
// frames than its composition shows each more than once.)
fn is_other(k: i32) -> bool {
    if (u.flags.x & (1u << u32(k))) == 0u { return false; }
    for (var i = 0; i < 7; i++) {
        let p = vec2i(i, WHOLE);
        if any(measured(k, p) != measured(0, p)) { return true; }
    }
    return false;
}
// Whether it covers about as much. A smear does not change that; what appears
// or goes in this frame does.
fn covers_the_same(k: i32) -> bool {
    let a = moments(0).z;
    let b = moments(k).z;
    return abs(a - b) <= 0.4 * min(max(a, b), max(1.0 - a, 1.0 - b));
}

// A frame's edges along `d` at scale `s` (3-5: those of its outline). A
// frame with less contrast has flatter ones and is no less sharp.
fn steepness(k: i32, s: i32, d: vec2f) -> f32 {
    let e = along(measured(k, vec2i(s, WHOLE)).xyz, d);
    return select(e, e / variance(k), s < 3);
}

// How long a smear leaves `r` of the edges across it, in cells.
fn smear_of(r: f32) -> f32 {
    return pow((1.0 / clamp(r, 0.02, 0.995) - 1.0) / 0.35, 1.0 / 1.3);
}

// The smear that makes slopes `sharp` slopes `own`: the tensor of its line,
// from the scale that tells (the coarsest that lost half of them, else the
// one that lost most), and the least that is left of them (w).
fn smear_between(own: array<vec4f, 3>, sharp: array<vec4f, 3>) -> vec4f {
    var a = own;
    var b = sharp;
    var smear = vec3f(0.0);
    var least = 0.9;
    var left = 1.0;
    for (var s = 0; s < 3; s++) {
        // (A direction without edges tells nothing.)
        let floor = 0.02 * (b[s].x + b[s].z) + 1e-9;
        let q = b[s].xyz + vec3f(floor, 0.0, floor);
        let p = a[s].xyz + vec3f(floor, 0.0, floor);
        let det = q.x * q.z - q.y * q.y;
        let mean = 0.5 * (p.x * q.z + p.z * q.x - 2.0 * p.y * q.y) / det;
        let r = mean - sqrt(max(mean * mean - (p.x * p.z - p.y * p.y) / det, 0.0));
        left = min(left, r);
        if !(r < 0.5 || (r < least && least > 0.5)) { continue; }
        least = r;
        let e = p - r * q;
        var d = vec2f(-e.y, e.x);
        if dot(d, d) < dot(e.yz, e.yz) { d = vec2f(e.z, -e.y); }
        let n = dot(d, d);
        d = select(vec2f(1.0, 0.0), d / sqrt(max(n, 1e-30)), n > 1e-30);
        let l = smear_of(r) * f32(1 << u32(s));
        smear = l * l * vec3f(d.x * d.x, d.x * d.y, d.y * d.y);
    }
    return vec4f(smear, left);
}

@compute @workgroup_size(1)
fn decide() {
    state[0] = vec4f(0.0);
    let blind = 1.0 - u.look.z;
    let limit = 0.95 * (1.0 - blind * blind);
    if limit <= 0.0 { return; }
    // Which there are, for the picture and for its outline.
    var there = vec2u(0u);
    for (var k = 1; k < 9; k++) {
        if !is_other(k) { continue; }
        there.x |= 1u << u32(k);
        if covers_the_same(k) { there.y |= 1u << u32(k); }
    }
    // The least that is left of the edges of either.
    var left = vec2f(1.0);
    var alone = vec2<bool>(false);
    var scale = vec2i(0, 3);
    var way = array<vec2f, 2>(vec2f(1.0, 0.0), vec2f(1.0, 0.0));
    for (var s = 0; s < 6; s++) {
        let kind = s / 3;
        for (var n = 0; n < 8; n++) {
            let angle = f32(n) * 0.39269908;
            let d = vec2f(cos(angle), sin(angle));
            // Before and after: the sharpest and the nearest.
            var best = vec2f(-1.0);
            var nearest = vec2f(-1.0);
            for (var k = 1; k < 9; k++) {
                if (there[kind] & (1u << u32(k))) == 0u { continue; }
                let side = (k + 1) % 2;
                let e = steepness(k, s, d);
                best[side] = max(best[side], e);
                if nearest[side] < 0.0 { nearest[side] = e; }
            }
            if all(best < vec2f(0.0)) { continue; }
            // At an end of the layer there is one side only: a pan that slows
            // down gets sharper step by step, a jolt is over at once.
            let one = any(best < vec2f(0.0));
            var sharp = min(best.x, best.y);
            if one { sharp = sqrt(max(best.x, best.y) * max(nearest.x, nearest.y)); }
            let least = select(1e-6, 1e-5, kind == 0);
            let r = (steepness(0, s, d) + least) / (sharp + least);
            if r < left[kind] {
                left[kind] = r;
                alone[kind] = one;
                scale[kind] = s;
                way[kind] = d;
            }
        }
    }
    let limits = select(vec2f(limit), vec2f(0.8 * limit), alone);
    let much = 1.0 - smoothstep(0.85 * limits, limits, left);
    let kind = select(0, 1, much.y > much.x);
    if much[kind] <= 0.0 { return; }

    // The sharpest frame of either side in that direction, rather a near one.
    let own = steepness(0, scale[kind], way[kind]);
    var found = vec2f(0.0);
    var which = vec2i(0);
    for (var k = 1; k < 9; k++) {
        if (there[kind] & (1u << u32(k))) == 0u { continue; }
        let side = (k + 1) % 2;
        let e = steepness(k, scale[kind], way[kind]);
        let worth = e * pow(0.85, f32((k - 1) / 2));
        if own < limits[kind] * e && worth > found[side] {
            found[side] = worth;
            which[side] = k;
        }
    }
    if found.y > found.x { which = which.yx; }
    if which.x == 0 { return; }

    // A flash of black or of light is no smear.
    var amount = much[kind];
    if kind == 0 {
        let first = variance(which.x);
        let second = select(first, variance(max(which.y, 1)), which.y > 0);
        amount *= smoothstep(0.1, 0.25, variance(0) / min(first, second));
    }
    var hollow = 1.0 - smoothstep(0.6, 0.8, left.y);
    for (var i = 0; i < 2; i++) {
        if which[i] > 0 && (there.y & (1u << u32(which[i]))) == 0u { hollow = 0.0; }
    }
    state[0] = vec4f(amount, vec2f(which), hollow);

    // How much brighter. Not for a little: other things at the edges do that.
    let mine = moments(0);
    var gains = vec2f(1.0);
    for (var i = 0; i < 2; i++) {
        if which[i] == 0 { continue; }
        let by = log((mine.w + 1e-4) / (moments(which[i]).w + 1e-4));
        gains[i] = clamp(exp(sign(by) * max(abs(by) - 0.1, 0.0)), 0.125, 8.0);
    }
    state[1] = vec4f(gains, mine.x, 0.2 / max(sqrt(mine.y), 0.02));

    // The smear of each field, against the less sharp of the two.
    for (var i = 0; i < 64; i++) {
        let at = vec2i(i % 8, i / 8);
        var own_slopes: array<vec4f, 3>;
        var sharp_slopes: array<vec4f, 3>;
        for (var s = 0; s < 3; s++) {
            own_slopes[s] = slopes_at(0, s, at, hollow);
            var sharp = slopes_at(which.x, s, at, hollow);
            if which.y > 0 {
                let other = slopes_at(which.y, s, at, hollow);
                if other.x + other.z < sharp.x + sharp.z { sharp = other; }
            }
            sharp_slopes[s] = sharp;
        }
        let smear = smear_between(own_slopes, sharp_slopes);
        // What is sharp in this frame too stays.
        state[SMEARS + i] =
            vec4f(smear.xyz, 1.0 - smoothstep(limit, limit + 0.15, smear.w));
    }
}

// The slopes of frame `k` in a smear's field, of the whole frame where the
// field is nearly empty; with those of its outline where that is smeared too.
fn slopes_at(k: i32, s: i32, at: vec2i, hollow: f32) -> vec4f {
    var c = measured(k, vec2i(at.x, 8 * s + at.y));
    var o = measured(k, vec2i(at.x, 8 * (s + 3) + at.y));
    if c.w < 0.02 || any(at >= u.fields.zw) {
        c = measured(k, vec2i(s, WHOLE));
        o = measured(k, vec2i(s + 3, WHOLE));
    }
    let both = c.xyz * mix(1.0, c.w, hollow) + 0.25 * hollow * o.xyz;
    return vec4f(both / variance(k), c.w);
}

// The smear at a place of the area: its tensor, and how much there is to mend.
fn smear_in(p: vec2f) -> vec4f {
    let q = p * vec2f(u.fields.zw) / vec2f(u.area.zw) - 0.5;
    let i = vec2i(floor(q));
    let f = fract(q);
    let last = u.fields.zw - 1;
    var t = vec4f(0.0);
    for (var y = 0; y < 2; y++) {
        for (var x = 0; x < 2; x++) {
            let at = clamp(i + vec2i(x, y), vec2i(0), last);
            let w = select(1.0 - f, f, vec2(x, y) == vec2(1));
            t += w.x * w.y * state[SMEARS + 8 * at.y + at.x];
        }
    }
    return t;
}
// The smear there as a line (pixels).
fn smear_at(p: vec2f) -> vec2f { return line_of(smear_in(p).xyz); }
fn line_of(t: vec3f) -> vec2f {
    let half = 0.5 * (t.x - t.z);
    let e = sqrt(half * half + t.y * t.y);
    let l = sqrt(max(0.5 * (t.x + t.z) + e, 0.0));
    let d = select(vec2f(t.y, e - half), vec2f(e + half, t.y), half >= 0.0);
    let n = dot(d, d);
    return l * select(vec2f(1.0, 0.0), d / sqrt(max(n, 1e-30)), n > 1e-30);
}

// ---- The frames made small ----

// Their light in cells of the motion's grid: this frame, and to the right of
// it those that mend.
@compute @workgroup_size(8, 8)
fn average(@builtin(global_invocation_id) id: vec3u) {
    let part = i32(id.x) / u.grid.z;
    if part > 2 || i32(id.y) >= u.grid.w || state[0].x <= 0.0 { return; }
    let k = i32(state[0][part]) * min(part, 1);
    var sum = vec4f(0.0);
    var count = 0.0;
    if part == 0 || k > 0 {
        let corner = u.steps.y * vec2i(i32(id.x) % u.grid.z, i32(id.y));
        for (var y = 0; y < u.steps.y; y++) {
            for (var x = 0; x < u.steps.y; x++) {
                let p = corner + vec2i(x, y);
                if any(p >= u.area.zw) { continue; }
                sum += light(frame(k, p));
                count += 1.0;
            }
        }
    }
    textureStore(out, id.xy, sum / max(count, 1.0));
}

// The same on the coarser grid.
@compute @workgroup_size(8, 8)
fn halve(@builtin(global_invocation_id) id: vec3u) {
    let part = i32(id.x) / u.grid.x;
    if part > 2 || i32(id.y) >= u.grid.y || state[0].x <= 0.0 { return; }
    let p = 2 * vec2i(i32(id.x) % u.grid.x, i32(id.y));
    var sum = vec4f(0.0);
    for (var i = 0; i < 4; i++) {
        let q = min(p + vec2i(i % 2, i / 2), u.grid.zw - 1);
        sum += textureLoad(t0, q + vec2i(part * u.grid.z, 0), 0);
    }
    textureStore(out, id.xy, 0.25 * sum);
}

// Light of the `part`th of them at `q` (cells of a grid of `size`).
fn small(part: i32, q: vec2f, size: vec2i) -> vec4f {
    let s = clamp(q - 0.5, vec2f(0.0), vec2f(size - 1));
    let i = vec2i(floor(s));
    let j = min(i + 1, size - 1);
    let f = fract(s);
    let o = vec2i(part * size.x, 0);
    return mix(
        mix(textureLoad(t0, o + i, 0), textureLoad(t0, o + vec2i(j.x, i.y), 0), f.x),
        mix(textureLoad(t0, o + vec2i(i.x, j.y), 0), textureLoad(t0, o + j, 0), f.x),
        f.y);
}
fn cubic(x: f32) -> vec4f {
    let x2 = x * x;
    let x3 = x2 * x;
    return 0.5 * vec4f(-x + 2.0 * x2 - x3, 2.0 - 5.0 * x2 + 3.0 * x3, x + 4.0 * x2 - 3.0 * x3, x3 - x2);
}
// The same, as sharp as it is.
fn small_sharp(part: i32, q: vec2f, size: vec2i) -> vec4f {
    let s = q - 0.5;
    let i = vec2i(floor(s)) - 1;
    let wx = cubic(fract(s.x));
    let wy = cubic(fract(s.y));
    var sum = vec4f(0.0);
    for (var y = 0; y < 4; y++) {
        for (var x = 0; x < 4; x++) {
            let p = clamp(i + vec2i(x, y), vec2i(0), size - 1);
            sum += wx[x] * wy[y] * textureLoad(t0, p + vec2i(part * size.x, 0), 0);
        }
    }
    return sum;
}
// The same smeared along `m` (cells). A long smear hides how it was sampled.
fn smeared(part: i32, q: vec2f, m: vec2f, size: vec2i) -> vec4f {
    let long = dot(m, m) > 64.0;
    let taps = select(8, 16, long);
    var sum = vec4f(0.0);
    for (var i = 0; i < taps; i++) {
        let at = q + m * ((f32(i) + 0.5) / f32(taps) - 0.5);
        if long { sum += small(part, at, size); } else { sum += small_sharp(part, at, size); }
    }
    return max(sum / f32(taps), vec4f(0.0));
}

// What is behind an outline: something it stands out against.
fn behind() -> f32 { return select(1.0, 0.0, state[1].z > 0.5); }

// The brightness of this frame (x) and of the other one, smeared like it (y),
// both evened out; how much there is of both (z).
fn even_lights(source: i32, mine: vec4f, other: vec4f) -> vec3f {
    let hollow = state[0].w;
    let ground = mix(state[1].z, behind(), hollow);
    let v = vec2f(fx_luma(seen(mine, 1.0)), fx_luma(seen(other, state[1][source])));
    let over = mix(vec2f(ground), v, vec2f(mine.a, mix(mine.a, other.a, hollow)));
    let there = mix(min(mine.a, other.a), 1.0, hollow);
    return vec3f((over - state[1].z) * state[1].w, there);
}
@compute @workgroup_size(8, 8)
fn pair(@builtin(global_invocation_id) id: vec3u) {
    let size = u.grid.zw;
    if any(vec2i(id.xy) >= size) { return; }
    let source = i32(u.flags.y);
    if state[0].x <= 0.0 || state[0][source + 1] <= 0.0 {
        textureStore(out, id.xy, vec4f(0.5, 0.5, 0.0, 1.0));
        return;
    }
    let q = vec2f(id.xy) + 0.5;
    let m = smear_at(q * f32(u.steps.y)) / f32(u.steps.y);
    let v = even_lights(source, textureLoad(t0, id.xy, 0), smeared(1 + source, q, m, size));
    textureStore(out, id.xy, vec4f(v.xy + 0.5, v.z, 1.0));
}

// How finely the motion is looked for, in squares of 8 cells: what is smeared
// far has no detail that could tell (see `wanted` in `flow.wgsl`).
@compute @workgroup_size(8, 8)
fn gate(@builtin(global_invocation_id) id: vec3u) {
    if any(vec2i(id.xy) >= (u.grid.zw + 7) / 8) { return; }
    var fine = 0.0;
    if state[0].x > 0.0 {
        let l = length(smear_at((vec2f(id.xy) * 8.0 + 4.0) * f32(u.steps.y))) / f32(u.steps.y);
        let far = select(vec2f(4.0, 10.0), vec2f(5.0, 14.0), u.steps.x == u.steps.y);
        fine = select(select(0.0, 0.4, l < far.y), 1.0, l < far.x);
    }
    textureStore(out, id.xy, vec4f(fine));
}

// ---- The motion ----

// How far the vector of a cell can be trusted: the way back leads to where it
// came from, and there is something to go by.
@compute @workgroup_size(8, 8)
fn agree(@builtin(global_invocation_id) id: vec3u) {
    let size = u.grid.zw;
    let cell = vec2i(id.xy);
    if any(cell >= size) || state[0].x <= 0.0 { return; }
    let there = load_flow_in(t1, cell, vec2i(0), size);
    let q = vec2f(cell) + 0.5 + there / f32(u.steps.y);
    let off = (there + flow_at_in(t1, q, vec2i(size.x, 0), size)) / f32(u.steps.y);
    var steep = 0.0;
    var total = 0.0;
    for (var y = -2; y <= 2; y++) {
        for (var x = -2; x <= 2; x++) {
            let p = cell + vec2i(x, y);
            let g = 0.5 * vec2f(
                level(p + vec2i(1, 0)) - level(p - vec2i(1, 0)),
                level(p + vec2i(0, 1)) - level(p - vec2i(0, 1)));
            let w = exp(-f32(x * x + y * y) / 4.5);
            steep += w * dot(g, g);
            total += w;
        }
    }
    // (As steep as between cells of the other grid.)
    let finer = f32(u.steps.x / u.steps.y);
    steep *= finer * finer * finer * finer / total;
    var sure = exp(-4.0 * dot(off, off)) * steep * steep / (steep * steep + 1.6e-7);
    if any(q < vec2f(0.5)) || any(q > vec2f(size) - 0.5) { sure = 0.0; }
    textureStore(out, cell, vec4f(sure * textureLoad(t0, cell, 0).z));
}
fn level(p: vec2i) -> f32 { return textureLoad(t0, clamp(p, vec2i(0), u.grid.zw - 1), 0).x; }

// Pixels along a field of motion.
fn field_size() -> f32 { return f32(u.steps.y * u.steps.z); }

// The motion at `p` (fields): that of the four fields around, each of which
// moves, turns and stretches as a whole.
fn motion(source: i32, closer: i32, p: vec2f) -> vec2f {
    let q = p - 0.5;
    let i = clamp(vec2i(floor(q)), vec2i(0), max(u.fields.xy - 2, vec2i(0)));
    let f = saturate(q - vec2f(i));
    var sum = vec2f(0.0);
    for (var y = 0; y < 2; y++) {
        for (var x = 0; x < 2; x++) {
            let at = min(i + vec2i(x, y), u.fields.xy - 1);
            let w = select(1.0 - f, f, vec2(x, y) == vec2(1));
            let o = field(source, at) + 3 + 2 * closer;
            let d = p - vec2f(at) - 0.5;
            let a = state[o];
            sum += w.x * w.y * (a.xy + vec2f(dot(a.zw, d), dot(state[o + 1].xy, d)));
        }
    }
    return sum;
}

// What a field says of its motion. (One workgroup a field.)
@compute @workgroup_size(8, 8)
fn sum(
    @builtin(workgroup_id) group: vec3u,
    @builtin(local_invocation_id) l: vec3u,
    @builtin(local_invocation_index) i: u32,
) {
    let at = vec2i(group.xy);
    let source = i32(u.flags.y);
    let n = u.steps.z / 8;
    let go = state[0].x > 0.0 && all(at < u.fields.xy);
    var a = vec4f(0.0);
    var b = vec4f(0.0);
    var c = vec4f(0.0);
    for (var k = 0; go && k < n * n; k++) {
        let cell = u.steps.z * at + n * vec2i(l.xy) + vec2i(k % n, k / n);
        if any(cell >= u.grid.zw) { continue; }
        var w = textureLoad(t2, cell, 0).x;
        if w <= 0.0 { continue; }
        let v = load_flow_in(t1, cell, vec2i(0), u.grid.zw);
        let p = (vec2f(cell) + 0.5) / f32(u.steps.z);
        if u.fit.z > 0.0 {
            let off = v - motion(source, u.steps.w, p);
            let odd = 1.0 + dot(off, off) / (u.fit.z * u.fit.z);
            w /= odd * odd;
        }
        let d = p - vec2f(at) - 0.5;
        a += w * vec4f(1.0, d, d.x * d.x);
        b += w * vec4f(d.x * d.y, d.y * d.y, v);
        c += w * vec4f(v.x * d, v.y * d);
    }
    parts[0][i] = a;
    parts[1][i] = b;
    parts[2][i] = c;
    workgroupBarrier();
    if go && i < 3u { state[field(source, at) + i32(i)] = summed(i); }
}

// The motion that fits a field and those around it best.
@compute @workgroup_size(8, 8)
fn solve(@builtin(global_invocation_id) id: vec3u) {
    let at = vec2i(id.xy);
    if any(at >= u.fields.xy) || state[0].x <= 0.0 { return; }
    let source = i32(u.flags.y);
    let o = field(source, at);
    let reach = i32(ceil(2.5 * u.fit.x));
    var n = 1e-6;
    var m = vec2f(0.0);
    var s = vec3f(0.0);
    var v = vec2f(0.0);
    var vx = vec2f(0.0);
    var vy = vec2f(0.0);
    for (var y = max(-reach, -at.y); y <= min(reach, u.fields.y - 1 - at.y); y++) {
        for (var x = max(-reach, -at.x); x <= min(reach, u.fields.x - 1 - at.x); x++) {
            let k = field(source, at + vec2i(x, y));
            let d = vec2f(vec2i(x, y));
            let w = exp(-0.5 * dot(d, d) / (u.fit.x * u.fit.x));
            let a = w * state[k];
            let b = w * state[k + 1];
            let c = w * state[k + 2];
            n += a.x;
            m += a.yz + d * a.x;
            s += vec3f(a.w, b.x, b.y)
                + vec3f(2.0 * d.x * a.y, d.x * a.z + d.y * a.y, 2.0 * d.y * a.z)
                + a.x * vec3f(d.x * d.x, d.x * d.y, d.y * d.y);
            v += b.zw;
            vx += c.xy + d * b.z;
            vy += c.zw + d * b.w;
        }
    }
    var known = vec2f(0.0);
    var slope_x = vec2f(0.0);
    var slope_y = vec2f(0.0);
    if u.steps.w == 1 {
        let a = state[o + 3];
        known = a.xy;
        slope_x = a.zw;
        slope_y = state[o + 4].xy;
        // As if so many cells around it said what the wide fit does.
        let count = u.fit.y;
        let around = count * u.fit.x * u.fit.x;
        n += count;
        s += vec3f(around, 0.0, around);
        v += count * known;
        vx += around * slope_x;
        vy += around * slope_y;
    }
    // Little tells of the slopes: they lean to those of the wide fit, or none.
    const LEAN: f32 = 0.5;
    m /= n;
    v /= n;
    let xx = s.x / n - m.x * m.x + LEAN;
    let xy = s.y / n - m.x * m.y;
    let yy = s.z / n - m.y * m.y + LEAN;
    let det = xx * yy - xy * xy;
    let gx = vx / n - v.x * m + LEAN * slope_x;
    let gy = vy / n - v.y * m + LEAN * slope_y;
    let x = vec2f(yy * gx.x - xy * gx.y, xx * gx.y - xy * gx.x) / det;
    let y = vec2f(yy * gy.x - xy * gy.y, xx * gy.y - xy * gy.x) / det;
    let to = o + 3 + 2 * u.steps.w;
    state[to] = vec4f(v - vec2f(dot(x, m), dot(y, m)), x);
    state[to + 1] = vec4f(y, 0.0, 0.0);
}

// ---- Smear and motion once more ----

// The smear so far is a guess from how flat the edges are, and the vectors of
// the flow are good to a part of a cell. With the sharp frame in its place the
// pictures tell both better.

// How the difference of the frames changes with the smear, over a field of
// the smear and half of those around it (one workgroup a field), and how much
// the two are alike.
@compute @workgroup_size(8, 8)
fn trace(
    @builtin(workgroup_id) group: vec3u,
    @builtin(local_invocation_id) l: vec3u,
    @builtin(local_invocation_index) i: u32,
) {
    let at = vec2i(group.xy);
    let source = i32(u.flags.y);
    let size = u.grid.xy;
    let go = state[0][source + 1] > 0.0 && all(at < u.fields.zw);
    let wide = vec2f(size) / vec2f(u.fields.zw);
    let middle = (vec2f(at) + 0.5) * wide;
    let line = line_of(state[SMEARS + 8 * at.y + at.x].xyz);
    // A few hundred cells tell enough.
    let every = max(1, i32(min(wide.x, wide.y)) / 9);
    let corner = vec2i(floor(middle - wide));
    let turns = vec2i(ceil(2.0 * wide)) / (8 * every) + 1;
    var sums: array<vec4f, 4>;
    for (var k = 0; go && k < turns.x * turns.y; k++) {
        let cell = corner + every * (vec2i(l.xy) + 8 * vec2i(k % turns.x, k / turns.x));
        let near = 1.0 - abs(vec2f(cell) + 0.5 - middle) / wide;
        if any(near <= vec2f(0.0)) || any(cell < vec2i(0)) || any(cell >= size) { continue; }
        let p = (vec2f(cell) + 0.5) * f32(u.steps.x);
        let q = (p + motion(source, 1, p / field_size())) / f32(u.steps.x);
        var m = smear_at(p) / f32(u.steps.x);
        if dot(m, line) < 0.0 { m = -m; }
        let reach = 0.5 * abs(m) + 1.0;
        if any(q < reach) || any(q > vec2f(size) - reach) { continue; }
        let mine = textureLoad(t0, cell, 0);
        let v = even_lights(source, mine, smeared(1 + source, q, m, size));
        let h = max(0.1 * length(m), 0.7);
        var d = vec2f(0.0);
        for (var s = 0; s < 4; s++) {
            let way = select(vec2f(0.0, 1.0), vec2f(1.0, 0.0), s < 2) * f32(1 - 2 * (s % 2));
            let to = even_lights(source, mine, smeared(1 + source, q, m + h * way, size));
            d += to.y * way / (2.0 * h);
        }
        // What differs much is something else.
        let e = v.x - v.y;
        let odd = 1.0 + e * e / (0.15 * 0.15);
        let all = near.x * near.y * v.z;
        let w = all / (odd * odd);
        sums[0] += w * vec4f(d.x * d.x, d.x * d.y, d.y * d.y, 1.0);
        sums[1] += w * vec4f(d, d * e);
        sums[2] += all * vec4f(v.xy, v.xy * v.xy);
        sums[3] += vec4f(all * v.x * v.y, all, w * e, 0.0);
    }
    for (var s = 0; s < 4; s++) { parts[s][i] = sums[s]; }
    workgroupBarrier();
    if i < 4u && all(at < u.fields.zw) { state[tracing(source, at) + i32(i)] = summed(i); }
}
fn tracing(source: i32, at: vec2i) -> i32 {
    return TRACES + 4 * (64 * source + 8 * at.y + at.x);
}

// Whether two pictures show the same (0 to 1), from the sums of their
// brightness and its square, of the product, and what these count.
fn alike(each: vec4f, product: f32, count: f32) -> f32 {
    let n = max(count, 1e-3);
    let own = max(each.zw - each.xy * each.xy / n, vec2f(1e-5 * n));
    return smoothstep(0.6, 0.85, (product - each.x * each.y / n) / sqrt(own.x * own.y));
}

// The smear of a field moves a step to where the frames differ least.
@compute @workgroup_size(8, 8)
fn stroke(@builtin(global_invocation_id) id: vec3u) {
    let at = vec2i(id.xy);
    if any(at >= u.fields.zw) || state[0].x <= 0.0 { return; }
    var g = vec3f(0.0);
    var e = vec2f(0.0);
    var n = 0.0;
    for (var source = 0; source < 2; source++) {
        let o = tracing(source, at);
        let a = state[o];
        let b = state[o + 1];
        let c = state[o + 2];
        let d = state[o + 3];
        if a.w <= 0.0 { continue; }
        // (A frame of another shot tells nothing.)
        let w = alike(c, d.x, d.y);
        // (Without what is brighter all over.)
        g += w * (a.xyz - vec3f(b.x * b.x, b.x * b.y, b.y * b.y) / a.w);
        e += w * (b.zw - b.xy * d.z / a.w);
        n += w * a.w;
    }
    if n < 0.1 { return; }
    let calm = 0.02 * (g.x + g.z) + 1e-5 * n;
    let xx = g.x + calm;
    let yy = g.z + calm;
    var d = vec2f(yy * e.x - g.y * e.y, xx * e.y - g.y * e.x) / (xx * yy - g.y * g.y);
    let k = SMEARS + 8 * at.y + at.x;
    var m = line_of(state[k].xyz) / f32(u.steps.x);
    d *= min(1.0, max(0.3 * length(m), 0.5) / max(length(d), 1e-6));
    m = (m + d) * f32(u.steps.x);
    state[k] = vec4f(m.x * m.x, m.x * m.y, m.y * m.y, state[k].w);
}

// What `pair` drew, a little softer: slopes that lead somewhere.
@compute @workgroup_size(8, 8)
fn calm(@builtin(global_invocation_id) id: vec3u) {
    let size = u.grid.zw;
    let cell = vec2i(id.xy);
    if any(cell >= size) || state[0].x <= 0.0 { return; }
    var sum = vec4f(0.0);
    for (var y = -2; y <= 2; y++) {
        for (var x = -2; x <= 2; x++) {
            let c = textureLoad(t0, clamp(cell + vec2i(x, y), vec2i(0), size - 1), 0);
            sum += exp(-0.5 * f32(x * x + y * y)) * vec4f(c.xyz, 1.0);
        }
    }
    textureStore(out, cell, vec4f(sum.xyz / sum.w, 1.0));
}

// The other frame of that at `q` (cells): its brightness, the slope there, and
// how much there is.
fn calm_at(q: vec2f, size: vec2i) -> vec4f {
    let s = q - 0.5;
    let i = vec2i(floor(s)) - 1;
    let f = fract(s);
    let wx = cubic(f.x);
    let wy = cubic(f.y);
    let dx = cubic_slope(f.x);
    let dy = cubic_slope(f.y);
    var sum = vec3f(0.0);
    var there = 1.0;
    for (var y = 0; y < 4; y++) {
        for (var x = 0; x < 4; x++) {
            let c = textureLoad(t0, clamp(i + vec2i(x, y), vec2i(0), size - 1), 0);
            sum += c.y * vec3f(wx[x] * wy[y], dx[x] * wy[y], wx[x] * dy[y]);
            there = min(there, c.z);
        }
    }
    return vec4f(sum, there);
}
fn cubic_slope(x: f32) -> vec4f {
    let x2 = x * x;
    return 0.5 * vec4f(-1.0 + 4.0 * x - 3.0 * x2, -10.0 * x + 9.0 * x2, 1.0 + 8.0 * x - 9.0 * x2, 3.0 * x2 - 2.0 * x);
}

// What the frames themselves say of a field's motion. (One workgroup a field.)
@compute @workgroup_size(8, 8)
fn nudge(
    @builtin(workgroup_id) group: vec3u,
    @builtin(local_invocation_id) l: vec3u,
    @builtin(local_invocation_index) i: u32,
) {
    let at = vec2i(group.xy);
    let source = i32(u.flags.y);
    let size = u.grid.zw;
    let step = f32(u.steps.y);
    let n = u.steps.z / 8;
    let go = state[0].x > 0.0 && all(at < u.fields.xy);
    var a = vec4f(0.0);
    var b = vec4f(0.0);
    var c = vec4f(0.0);
    for (var k = 0; go && k < n * n; k++) {
        let cell = u.steps.z * at + n * vec2i(l.xy) + vec2i(k % n, k / n);
        if any(cell < vec2i(1)) || any(cell >= size - 1) { continue; }
        let by = motion(source, 1, (vec2f(cell) + 0.5) / f32(u.steps.z));
        let q = vec2f(cell) + 0.5 + by / step;
        if any(q < vec2f(1.5)) || any(q > vec2f(size) - 1.5) { continue; }
        let mine = textureLoad(t0, cell, 0);
        let other = calm_at(q, size);
        // What moves on its own does not count, nor what was smeared into the
        // picture from beyond its edges (more than a tenth of the smear).
        let off = (load_flow_in(t1, cell, vec2i(0), size) - by) / step;
        let odd = 1.0 + dot(off, off);
        let m = abs(smear_at((vec2f(cell) + 0.5) * step)) / step;
        let beyond = (0.5 * m - min(q, vec2f(size) - q)) / max(m, vec2f(1e-3));
        let whole = saturate(1.0 - 10.0 * max(max(beyond.x, beyond.y), 0.0));
        let w = whole * min(mine.z, other.w) / (odd * odd);
        let g = 0.5 * other.yz + 0.25 * vec2f(
            level(cell + vec2i(1, 0)) - level(cell - vec2i(1, 0)),
            level(cell + vec2i(0, 1)) - level(cell - vec2i(0, 1)));
        let e = mine.x - other.x;
        a += w * vec4f(g.x * g.x, g.x * g.y, g.y * g.y, 1.0);
        b += w * vec4f(g, g * e);
        c.x += w * e;
    }
    parts[0][i] = a;
    parts[1][i] = b;
    parts[2][i] = c;
    workgroupBarrier();
    if go && i < 3u { state[field(source, at) + i32(i)] = summed(i); }
}

// How far a field moves for that, going by those up to `sigma` around it. The
// less they say, the more it moves as `others`.
fn step_of(source: i32, at: vec2i, sigma: f32, lean: f32, others: vec2f) -> vec2f {
    let a = around(source, at, 0, sigma);
    let b = around(source, at, 1, sigma);
    let c = around(source, at, 2, sigma);
    let n = max(a.w, 1e-3);
    let g = a.xyz - vec3f(b.x * b.x, b.x * b.y, b.y * b.y) / n;
    let calm = 0.02 * (g.x + g.z) + lean * f32(u.steps.z * u.steps.z);
    let e = b.zw - b.xy * c.x / n + calm * others;
    let xx = g.x + calm;
    let yy = g.z + calm;
    let d = vec2f(yy * e.x - g.y * e.y, xx * e.y - g.y * e.x) / (xx * yy - g.y * g.y);
    return clamp(d, vec2f(-1.0), vec2f(1.0));
}
@compute @workgroup_size(8, 8)
fn settle(@builtin(global_invocation_id) id: vec3u) {
    let at = vec2i(id.xy);
    if any(at >= u.fields.xy) || state[0].x <= 0.0 { return; }
    let source = i32(u.flags.y);
    let wide = step_of(source, at, 3.0, 1e-5, vec2f(0.0));
    let d = step_of(source, at, 1.0, 1e-4, wide);
    state[field(source, at) + 5] += vec4f(d * f32(u.steps.y), 0.0, 0.0);
}

// ---- Where it fits ----

// The other frame brought here: its colours and how much of it there is
// (left), and to the right how far this frame's are from them when they are
// smeared like it, and this frame's brightness. Where a part of that smear
// comes from beyond its edges the two cannot be compared: there it is as much
// less than nothing.
@compute @workgroup_size(8, 8)
fn bring(@builtin(global_invocation_id) id: vec3u) {
    let size = u.grid.xy;
    let cell = vec2i(id.xy);
    if any(cell >= size) || state[0].x <= 0.0 { return; }
    let source = i32(u.flags.y);
    let right = cell + vec2i(size.x, 0);
    if state[0][source + 1] <= 0.0 {
        textureStore(out, cell, vec4f(0.0));
        textureStore(out, right, vec4f(0.0));
        return;
    }
    let step = f32(u.steps.x);
    let p = (vec2f(cell) + 0.5) * step;
    let q = (p + motion(source, 1, p / field_size())) / step;
    let gain = state[1][source];
    let hollow = state[0].w;
    let a = textureLoad(t0, cell, 0);
    let sharp = small(1 + source, q, size);
    let m = smear_at(p) / step;
    let b = smeared(1 + source, q, m, size);
    // Past its edges there is nothing, nor is there where a mask hides it.
    let inside = min(q, vec2f(size) - q);
    let whole = all(inside > 0.5 * abs(m));
    var there = smoothstep(0.0, 0.5, min(inside.x, inside.y));
    there *= mix(smoothstep(0.3, 0.7, sharp.a / max(a.a, 1e-3)), 1.0, hollow);
    there *= smear_in(p).w;
    let ground = vec3f(behind() * hollow);
    let here = mix(ground, seen(a, 1.0), a.a);
    let other = mix(ground, seen(b, gain), mix(a.a, b.a, hollow));
    textureStore(out, cell, vec4f(seen(sharp, gain), select(-there, there, whole)));
    textureStore(out, right, vec4f(here - other, fx_luma(here)));
}

// That difference over a field of motion, and around it: what is smooth in it
// is a change of the light, no wrong place. And whether both show the same
// there: where a frame of another shot is smeared as far, hardly a cell tells.
@compute @workgroup_size(8, 8)
fn lows(
    @builtin(workgroup_id) group: vec3u,
    @builtin(local_invocation_id) l: vec3u,
    @builtin(local_invocation_index) i: u32,
) {
    let at = vec2i(group.xy);
    let go = state[0].x > 0.0 && all(at < u.fields.xy);
    let cell = 8 * at + vec2i(l.xy);
    var c = vec4f(0.0);
    var each = vec4f(0.0);
    var product = 0.0;
    if go && all(cell < u.grid.xy) {
        let there = max(textureLoad(t0, cell, 0).a, 0.0);
        let d = textureLoad(t0, cell + vec2i(u.grid.x, 0), 0);
        let v = (vec2f(d.a, d.a - fx_luma(d.rgb)) - state[1].z) * state[1].w;
        c = there * vec4f(d.rgb, 1.0);
        each = there * vec4f(v, v * v);
        product = there * v.x * v.y;
    }
    parts[0][i] = each;
    parts[1][i] = vec4f(product, 0.0, 0.0, 0.0);
    parts[2][i] = c;
    workgroupBarrier();
    if go && i < 3u {
        state[field(i32(u.flags.y), at) + select(BOTH + i32(i), LOW, i == 2u)] = summed(i);
    }
}

// What `which` holds in the fields around, the nearer the more.
fn around(source: i32, at: vec2i, which: i32, sigma: f32) -> vec4f {
    let reach = i32(ceil(2.5 * sigma));
    var sum = vec4f(0.0);
    for (var y = max(-reach, -at.y); y <= min(reach, u.fields.y - 1 - at.y); y++) {
        for (var x = max(-reach, -at.x); x <= min(reach, u.fields.x - 1 - at.x); x++) {
            let w = exp(-0.5 * f32(x * x + y * y) / (sigma * sigma));
            sum += w * state[field(source, at + vec2i(x, y)) + which];
        }
    }
    return sum;
}

@compute @workgroup_size(8, 8)
fn even(@builtin(global_invocation_id) id: vec3u) {
    let at = vec2i(id.xy);
    if any(at >= u.fields.xy) || state[0].x <= 0.0 { return; }
    let source = i32(u.flags.y);
    let c = around(source, at, LOW, 1.0);
    let same = alike(
        around(source, at, BOTH, 1.5),
        around(source, at, BOTH + 1, 1.5).x,
        around(source, at, LOW, 1.5).a);
    state[field(source, at) + EVEN] = vec4f(c.rgb / max(c.a, 1e-3), same);
}

// `which` of the fields at `p` (fields).
fn between_fields(source: i32, which: i32, p: vec2f) -> vec4f {
    let q = clamp(p - 0.5, vec2f(0.0), vec2f(u.fields.xy - 1));
    let i = vec2i(floor(q));
    let j = min(i + 1, u.fields.xy - 1);
    let f = fract(q);
    return mix(
        mix(state[field(source, i) + which], state[field(source, vec2i(j.x, i.y)) + which], f.x),
        mix(state[field(source, vec2i(i.x, j.y)) + which], state[field(source, j) + which], f.x),
        f.y);
}

// How far the other frame can be trusted in a cell: it differs by less than a
// part of the contrast there, and shows the same around it. At its edges the
// cells beside it tell, and where a smear is so long that they do not either,
// what is around it does alone.
@compute @workgroup_size(8, 8)
fn judge(@builtin(global_invocation_id) id: vec3u) {
    let size = u.grid.xy;
    let cell = vec2i(id.xy);
    if any(cell >= size) || state[0].x <= 0.0 { return; }
    let there = abs(textureLoad(t0, cell, 0).a);
    if there <= 0.0 {
        textureStore(out, cell, vec4f(0.0));
        return;
    }
    let region = between_fields(i32(u.flags.y), EVEN, (vec2f(cell) + 0.5) / 8.0);
    var off = vec2f(0.0);
    var mean = vec4f(0.0);
    var square = 0.0;
    for (var y = -6; y <= 6; y++) {
        for (var x = -6; x <= 6; x++) {
            let p = cell + vec2i(x, y);
            if any(p < vec2i(0)) || any(p >= size) { continue; }
            let r = f32(x * x + y * y);
            let c = textureLoad(t0, p, 0);
            let w = abs(c.a) * exp(-r / 18.0);
            mean += w * vec4f(c.rgb, 1.0);
            square += w * dot(c.rgb, c.rgb);
            if c.a > 0.0 && max(abs(x), abs(y)) <= 4 {
                let d = textureLoad(t0, p + vec2i(size.x, 0), 0);
                let e = d.rgb - region.rgb;
                off += c.a * exp(-r / 4.5) * vec2f(dot(e, e), 1.0);
            }
        }
    }
    mean = vec4f(mean.rgb / mean.a, mean.a);
    let contrast = sqrt(max(square / mean.a - dot(mean.rgb, mean.rgb), 0.0) / 1.5) * state[1].w;
    let wrong = sqrt(off.x / max(off.y, 1e-30) / 1.5) * state[1].w;
    // (What is smeared far was not smeared along quite a straight line.)
    let far = length(smear_at((vec2f(cell) + 0.5) * f32(u.steps.x))) / f32(u.steps.x);
    let limit = 0.02 + 0.25 * contrast * (1.0 + 0.6 * saturate((far - 4.0) / 8.0));
    let trust = region.a * (1.0 - smoothstep(limit, 2.0 * limit, wrong));
    textureStore(out, cell, vec4f(trust, there, 0.0, 0.0));
}

// The same without hard edges: the better frame in x, the other in y.
@compute @workgroup_size(8, 8)
fn soften(@builtin(global_invocation_id) id: vec3u) {
    let size = u.grid.xy;
    let cell = vec2i(id.xy);
    if any(cell >= size) || state[0].x <= 0.0 { return; }
    var sum = vec2f(0.0);
    var total = 0.0;
    for (var y = -3; y <= 3; y++) {
        for (var x = -3; x <= 3; x++) {
            let p = cell + vec2i(x, y);
            if any(p < vec2i(0)) || any(p >= size) { continue; }
            let w = exp(-0.5 * f32(x * x + y * y));
            sum += w * vec2f(textureLoad(t0, p, 0).x, textureLoad(t1, p, 0).x);
            total += w;
        }
    }
    let there = vec2f(textureLoad(t0, cell, 0).y, textureLoad(t1, cell, 0).y);
    textureStore(out, cell, vec4f(there * sum / total, 0.0, 0.0));
}

// ---- How bright ----

// The light of a field in both frames where the other one is trusted.
@compute @workgroup_size(8, 8)
fn lights(
    @builtin(workgroup_id) group: vec3u,
    @builtin(local_invocation_id) l: vec3u,
    @builtin(local_invocation_index) i: u32,
) {
    let at = vec2i(group.xy);
    let source = i32(u.flags.y);
    let size = u.grid.xy;
    let go = state[0].x > 0.0 && all(at < u.fields.xy);
    let cell = 8 * at + vec2i(l.xy);
    var mine = vec4f(0.0);
    var theirs = vec4f(0.0);
    if go && all(cell < size) {
        let trust = textureLoad(fits, cell, 0)[source];
        if trust > 0.0 {
            let p = (vec2f(cell) + 0.5) * f32(u.steps.x);
            let q = (p + motion(source, 1, p / field_size())) / f32(u.steps.x);
            let a = textureLoad(t0, cell, 0);
            let b = small(1 + source, q, size);
            mine = trust * a;
            theirs = trust * vec4f(b.rgb * a.a / max(b.a, 1e-3), 0.0);
        }
    }
    parts[0][i] = mine;
    parts[1][i] = theirs;
    workgroupBarrier();
    if go && i < 2u { state[field(source, at) + LIGHT + i32(i)] = summed(i); }
}

@compute @workgroup_size(8, 8)
fn gains(@builtin(global_invocation_id) id: vec3u) {
    let at = vec2i(id.xy);
    if any(at >= u.fields.xy) || state[0].x <= 0.0 { return; }
    let source = i32(u.flags.y);
    let mine = around(source, at, LIGHT, 1.5);
    let theirs = around(source, at, LIGHT + 1, 1.5);
    let n = max(mine.a, 1e-3);
    // (A hair of light in both: black over black is as bright as all of it.)
    let all = state[1][source];
    let gain = (mine.rgb / n + 0.004 * all) / (theirs.rgb / n + 0.004);
    let held = clamp(gain, vec3f(0.25 * all), vec3f(4.0 * all));
    state[field(source, at) + GAIN] = vec4f(pow(held, vec3f(1.0 / u.look.x)), 0.0);
}

// ---- The frame ----

// (Infinity less infinity is no number.)
fn finite(c: vec4f) -> vec4f { return clamp(c, vec4f(-1e30), vec4f(1e30)); }
fn within(k: i32, p: vec2i) -> vec4f {
    return finite(frame(k, clamp(p, vec2i(0), u.area.zw - 1)));
}

// Frame `k` at `p` (pixels), as sharp as it is, without overshoot.
fn sharp_at(k: i32, p: vec2f) -> vec4f {
    let q = p - 0.5;
    let i = vec2i(floor(q)) - 1;
    let wx = cubic(fract(q.x));
    let wy = cubic(fract(q.y));
    var sum = vec4f(0.0);
    var lo = vec4f(1e30);
    var hi = vec4f(-1e30);
    for (var y = 0; y < 4; y++) {
        for (var x = 0; x < 4; x++) {
            let c = within(k, i + vec2i(x, y));
            sum += wx[x] * wy[y] * c;
            lo = min(lo, c);
            hi = max(hi, c);
        }
    }
    return clamp(sum, lo, hi);
}
fn soft_at(k: i32, p: vec2f) -> vec4f {
    let q = p - 0.5;
    let i = vec2i(floor(q));
    let f = fract(q);
    return mix(
        mix(within(k, i), within(k, i + vec2i(1, 0)), f.x),
        mix(within(k, i + vec2i(0, 1)), within(k, i + vec2i(1, 1)), f.x),
        f.y);
}

@compute @workgroup_size(8, 8)
fn mend(@builtin(global_invocation_id) id: vec3u) {
    let at = u.roi.xy + vec2i(id.xy);
    if any(at >= u.roi.zw) { return; }
    let pixel = at - u.area.xy;
    let own = frame0(pixel);
    let p = vec2f(pixel) + 0.5;
    var trust = vec2f(0.0);
    if state[0].x > 0.0 && all(pixel >= vec2i(0)) && all(pixel < u.area.zw) {
        let q = clamp(p / f32(u.steps.x) - 0.5, vec2f(0.0), vec2f(u.grid.xy - 1));
        let i = vec2i(floor(q));
        let j = min(i + 1, u.grid.xy - 1);
        let f = fract(q);
        trust = mix(
            mix(textureLoad(fits, i, 0).xy, textureLoad(fits, vec2i(j.x, i.y), 0).xy, f.x),
            mix(textureLoad(fits, vec2i(i.x, j.y), 0).xy, textureLoad(fits, j, 0).xy, f.x),
            f.y);
    }
    var left = state[0].x * min(u.look.y, 1.0);
    var change = vec4f(0.0);
    for (var source = 0; source < 2; source++) {
        if trust[source] < 1e-3 { continue; }
        let k = i32(state[0][source + 1]);
        let source_at = p + motion(source, 1, p / field_size());
        let c = sharp_at(k, source_at);
        let there = mix(smoothstep(0.25, 0.75, c.a / max(own.a, 1e-3)), 1.0, state[0].w);
        // Where it ends and this frame goes on, no hard line.
        let size = vec2f(u.area.zw);
        let inside = vec4f(source_at, size - source_at);
        let on = clamp(vec4f(p, size - p) - inside, vec4f(0.0), vec4f(4.0 * f32(u.steps.x)));
        let near = saturate((inside + 0.5) / (on + 1.0));
        let weight = left * trust[source] * there * min(min(near.x, near.y), min(near.z, near.w));
        if weight <= 0.0 { continue; }
        left -= weight;
        var rgb = c.rgb;
        // Above 100 %: the finest detail a little stronger.
        if u.look.y > 1.0 {
            let r = max(1.1 * u.look.w, 0.6);
            let around = 0.25 * (soft_at(k, source_at + vec2f(r, r)) + soft_at(k, source_at + vec2f(-r, r))
                + soft_at(k, source_at + vec2f(r, -r)) + soft_at(k, source_at + vec2f(-r, -r)));
            rgb = max(rgb + 0.75 * (u.look.y - 1.0) * (c.rgb - around.rgb), min(rgb, vec3f(0.0)));
        }
        let alpha = mix(own.a, c.a, state[0].w);
        let gain = between_fields(source, GAIN, p / field_size()).rgb;
        let brought = rgb / max(c.a, 1e-6) * gain * alpha;
        change += weight * (vec4f(brought, alpha) - finite(own));
    }
    let how = select(u.flags.z, u.flags.w, all(change == vec4f(0.0)));
    textureStore(out, id.xy, fx_stored(own + change, how));
}
