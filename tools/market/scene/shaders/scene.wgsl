// Mountains in the evening, over a lake: light and dark, soft and hard edges, all colours.

fn noise(x: f32, seed: u32) -> f32 {
    let i = floor(x);
    let f = x - i;
    let u = f * f * (3.0 - 2.0 * f);
    let a = bae_hash(seed, vec2<i32>(i32(i), 7));
    let b = bae_hash(seed, vec2<i32>(i32(i) + 1, 7));
    return mix(a, b, u);
}

fn ridge(x: f32, seed: u32, rough: f32) -> f32 {
    var sum = 0.0;
    var size = 0.5;
    var at = x;
    for (var i = 0u; i < 6u; i = i + 1u) {
        let n = noise(at, seed + i);
        sum = sum + size * mix(n, 1.0 - abs(2.0 * n - 1.0), rough);
        size = size * 0.5;
        at = at * 2.03 + 3.7;
    }
    return sum;
}

fn sky(uv: vec2<f32>) -> vec3<f32> {
    let top = vec3<f32>(0.09, 0.12, 0.33);
    let middle = vec3<f32>(0.62, 0.25, 0.45);
    let low = mix(vec3<f32>(0.98, 0.55, 0.36), vec3<f32>(1.0, 0.70, 0.30), params.warmth);
    let t = clamp(uv.y / 0.62, 0.0, 1.0);
    var c = mix(top, middle, smoothstep(0.0, 0.62, t));
    c = mix(c, low, smoothstep(0.45, 1.0, t));
    let sun = vec2<f32>(0.635, 0.40);
    let d = length((uv - sun) * vec2<f32>(1.7778, 1.0));
    c = c + vec3<f32>(1.0, 0.62, 0.32) * 0.55 * exp(-d * 5.0);
    c = mix(c, vec3<f32>(1.0, 0.93, 0.76), smoothstep(0.088, 0.084, d));
    let cloud = noise(uv.x * 5.0 + noise(uv.y * 22.0, 91u) * 1.4, 31u) * noise(uv.y * 34.0 + uv.x * 1.5, 57u);
    return c + vec3<f32>(0.42, 0.20, 0.17) * smoothstep(0.35, 0.75, cloud) * smoothstep(0.05, 0.3, uv.y);
}

fn land(uv: vec2<f32>) -> vec3<f32> {
    var c = sky(uv);
    let haze = vec3<f32>(0.93, 0.50, 0.42);
    for (var i = 0u; i < 5u; i = i + 1u) {
        let f = f32(i);
        let far = 1.0 - f / 4.6;
        let height = 0.36 + f * 0.062;
        let top = height + 0.21 * (1.0 - ridge(uv.x * (2.2 + f * 0.8) + f * 9.3, 11u + i * 7u, 0.75)) - 0.045;
        if (uv.y > top) {
            let deep = clamp((uv.y - top) / 0.22, 0.0, 1.0);
            let near = mix(vec3<f32>(0.10, 0.09, 0.22), vec3<f32>(0.03, 0.05, 0.10), f / 4.0);
            var body = mix(near, haze, pow(far, 1.7) * 0.86);
            body = mix(body, haze, deep * far * 0.35);
            let lit = noise(uv.x * 46.0 + uv.y * 70.0, 71u + i);
            c = body * (0.92 + 0.16 * lit);
        }
    }
    return c;
}

fn scene(c: vec4<f32>, px: BaePixel) -> vec4<f32> {
    let shore = 0.745;
    var uv = px.uv;
    var tint = vec3<f32>(1.0);
    if (uv.y > shore) {
        let below = (uv.y - shore) / (1.0 - shore);
        let wave = (noise(uv.y * 240.0 + uv.x * 7.0, 17u) - 0.5) * (0.004 + 0.022 * below);
        uv = vec2<f32>(uv.x + wave, shore - (uv.y - shore) * 1.35 + wave * 0.6);
        tint = mix(vec3<f32>(0.78, 0.80, 0.92), vec3<f32>(0.34, 0.40, 0.62), below);
    }
    var out = land(uv) * tint;
    if (px.uv.y > shore) {
        let line = noise(px.uv.y * 420.0, 5u) * noise(px.uv.x * 24.0 + px.uv.y * 60.0, 6u);
        out = out + vec3<f32>(0.9, 0.55, 0.4) * smoothstep(0.62, 0.9, line) * 0.22;
    }
    return vec4<f32>(clamp(out, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
