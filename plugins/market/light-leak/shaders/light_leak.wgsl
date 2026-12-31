fn soft(x: f32, seed: f32) -> f32 {
    return 0.5 + 0.25 * (sin(x * 1.3 + seed) + sin(x * 2.17 + seed * 2.1));
}

fn light_leak(c: vec4<f32>, px: BaePixel) -> vec4<f32> {
    let size = vec2<f32>(frame.layer_bounds.max - frame.layer_bounds.min);
    let aspect = vec2<f32>(size.x / max(size.y, 1.0), 1.0);
    let a = radians(params.side);
    let toward = vec2<f32>(cos(a), sin(a));
    let p = (px.uv - 0.5) * aspect;
    let half = 0.5 * (abs(toward.x) * aspect.x + abs(toward.y));
    // 0 at the side the light comes in, along it `along`.
    let depth = (dot(p, toward) + half) / (2.0 * half);
    let along = dot(p, vec2<f32>(-toward.y, toward.x));
    let t = frame.time * params.speed / 100.0;
    let seed = f32(params.variation) * 2.399;
    let reach = max(params.reach / 100.0, 0.01);
    let bend = soft(along * 1.6 + t * 0.55, seed) * 0.9 + 0.25;
    let wide = exp(-pow(depth / (reach * bend), 1.6) * 1.9);
    let core = exp(-pow(depth / (reach * bend * 0.42), 1.4) * 2.2);
    let at = (soft(t * 0.8, seed + 5.0) - 0.5) * 1.3;
    let streak = exp(-pow((along - at + depth * 0.35) * 3.4, 2.0)) * exp(-depth * 1.4 / reach);
    let light = (bae_to_linear(params.near).rgb * wide * 0.75
        + bae_to_linear(params.far).rgb * (core * 0.85 + streak * 0.5)) * params.strength / 100.0;
    let s = bae_to_linear(bae_unpremultiply(c));
    // As light adds up on film: never over white.
    let lit = 1.0 - (1.0 - clamp(s.rgb, vec3<f32>(0.0), vec3<f32>(1.0))) * exp(-light * 1.4);
    return bae_premultiply(bae_from_linear(vec4<f32>(max(lit, s.rgb), s.a)));
}
