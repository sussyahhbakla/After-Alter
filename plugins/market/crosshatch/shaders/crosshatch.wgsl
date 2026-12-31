fn hatch_noise(p: vec2<f32>, seed: u32) -> f32 {
    let i = floor(p);
    let f = p - i;
    let u = f * f * (3.0 - 2.0 * f);
    let q = vec2<i32>(i);
    return mix(
        mix(bae_hash(seed, q), bae_hash(seed, q + vec2<i32>(1, 0)), u.x),
        mix(bae_hash(seed, q + vec2<i32>(0, 1)), bae_hash(seed, q + vec2<i32>(1, 1)), u.x), u.y);
}

// How much ink a layer of lines leaves here.
fn lines(p: vec2<f32>, degrees: f32, dark: f32, seed: u32) -> f32 {
    let a = radians(degrees);
    let spacing = max(params.spacing, 1.0);
    var q = vec2<f32>(p.x * cos(a) + p.y * sin(a), p.y * cos(a) - p.x * sin(a)) / spacing;
    let hand = params.hand / 100.0;
    q.y = q.y + (hatch_noise(q * vec2<f32>(0.09, 0.35), seed) - 0.5) * hand * 1.1;
    let press = mix(1.0, 0.45 + hatch_noise(q * vec2<f32>(0.22, 1.0) + 19.0, seed + 1u) * 1.1, hand);
    let width = params.weight / 100.0 * dark * press;
    let off = abs(fract(q.y) - 0.5);
    let soft = 0.75 / (spacing * frame.downsample.y);
    return smoothstep(width * 0.5 + soft, width * 0.5 - soft, 0.5 - off) * step(0.02, width);
}

fn crosshatch(c: vec4<f32>, px: BaePixel) -> vec4<f32> {
    let s = bae_unpremultiply(c);
    let dark = 1.0 - clamp(bae_luma(vec4<f32>(s.rgb, 1.0)) + params.brightness / 100.0, 0.0, 1.0);
    let seed = 40u + u32(floor(frame.time * params.redraw)) * 16u;
    let turn = array<f32, 4>(0.0, 90.0, 45.0, -45.0);
    var ink = 0.0;
    for (var i = 0; i < 4; i = i + 1) {
        // Each layer begins where the one before is dense.
        let more = clamp((dark - 0.06 - f32(i) * 0.225) / 0.42, 0.0, 1.0);
        ink = max(ink, lines(px.layer_pos, params.angle + turn[i], more, seed + u32(i) * 3u));
    }
    let pen = mix(params.ink.rgb, s.rgb * 0.8, params.color / 100.0);
    return bae_premultiply(vec4<f32>(mix(params.paper.rgb, pen, ink), s.a));
}
