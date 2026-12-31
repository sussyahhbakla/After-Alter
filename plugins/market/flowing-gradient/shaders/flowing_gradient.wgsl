// Smooth noise in four dimensions of which two are a circle in time: what goes round comes back.

fn wave(p: vec2<f32>, t: vec2<f32>, seed: f32) -> f32 {
    let a = sin(p.x * 1.7 + t.x * 1.3 + seed) + sin(p.y * 1.9 - t.y * 1.1 + seed * 1.7);
    let b = sin((p.x + p.y) * 1.3 + t.y * 0.9 + seed * 2.3) + sin((p.x - p.y) * 1.1 - t.x * 0.8 + seed * 3.1);
    return (a + b) * 0.25;
}

fn flowing_gradient(c: vec4<f32>, px: BaePixel) -> vec4<f32> {
    let size = vec2<f32>(frame.layer_bounds.max - frame.layer_bounds.min);
    let aspect = size.x / max(size.y, 1.0);
    var p = (px.uv - 0.5) * vec2<f32>(aspect, 1.0) * 2.4 / max(params.scale / 100.0, 0.01);
    let speed = params.speed / 100.0;
    var t = vec2<f32>(frame.time, frame.time) * 0.55 * speed;
    if (params.cycle > 0.0) {
        let turn = frame.time / params.cycle * 6.2831853;
        // (As fast as it is without a loop.)
        t = vec2<f32>(cos(turn), sin(turn)) * params.cycle * 0.55 * speed / 6.2831853;
    }
    let seed = f32(params.variation) * 1.618;
    let twist = params.twist / 100.0 * 1.6;
    for (var i = 0; i < 3; i = i + 1) {
        let k = f32(i) * 1.37;
        p = p + twist * vec2<f32>(wave(p.yx * 1.1, t, seed + k), wave(p * 1.2, t.yx, seed + 4.1 + k));
    }
    let a = smoothstep(-0.75, 0.75, wave(p, t, seed + 8.0));
    let b = smoothstep(-0.7, 0.8, wave(p * 0.8 + 3.0, t.yx, seed + 11.0));
    let one = bae_to_linear(params.one).rgb;
    let two = bae_to_linear(params.two).rgb;
    let three = bae_to_linear(params.three).rgb;
    let four = bae_to_linear(params.four).rgb;
    var rgb = bae_from_linear(vec4<f32>(mix(mix(one, two, a), mix(three, four, a), b * b * (3.0 - 2.0 * b)), 1.0)).rgb;
    let grain = bae_hash(frame.seed ^ u32(frame.time * 240.0), px.pos) - 0.5;
    rgb = rgb + grain * params.grain / 100.0 * 0.35;
    // The layer keeps its shape.
    return vec4<f32>(clamp(rgb, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0) * c.a;
}
