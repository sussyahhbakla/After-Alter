// The picture on the tube: bent, in lines, in dots, glowing.

fn bent(uv: vec2<f32>) -> vec2<f32> {
    let k = params.curve / 100.0 * 0.32;
    let c = uv * 2.0 - 1.0;
    let r = c.yx * c.yx;
    return (c * (1.0 + r * k) * (1.0 - 0.18 * k) + 1.0) * 0.5;
}

fn at(uv: vec2<f32>) -> vec4<f32> {
    let b = frame.layer_bounds;
    return bae_sample_input(vec2<f32>(b.min) + uv * vec2<f32>(b.max - b.min));
}

fn shifted(uv: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let d = (uv - 0.5) * 2.0 * bae_scale(params.shift) / size;
    let g = at(uv);
    return vec4<f32>(at(uv + d).r, g.g, at(uv - d).b, g.a);
}

@compute @workgroup_size(8, 8)
fn tube(@builtin(global_invocation_id) id: vec3<u32>) {
    let pixel = bae_target_pixel(id);
    if (!bae_in_target(pixel)) {
        return;
    }
    let b = frame.layer_bounds;
    let size = vec2<f32>(b.max - b.min);
    let uv = bent((vec2<f32>(pixel) + 0.5 - vec2<f32>(b.min)) / size);
    // The edge of the glass, one pixel soft.
    let inside = min(uv, 1.0 - uv) * size;
    let glass = clamp(min(inside.x, inside.y) + 0.5, 0.0, 1.0);
    if (glass <= 0.0) {
        bae_store(pixel, vec4<f32>(0.0, 0.0, 0.0, 1.0) * bae_load_input(pixel).a);
        return;
    }
    let pitch = max(bae_scale(params.pitch), 1.0);
    let p = uv * size;
    // One line of the picture at a time, as the beam draws it.
    let row = (floor(p.y / pitch) + 0.5) * pitch;
    let line_uv = vec2<f32>(uv.x, mix(uv.y, row / size.y, params.lines / 100.0));
    var c = shifted(line_uv, size);
    var halo = vec3<f32>(0.0);
    let reach = pitch * 1.6;
    for (var y = -2; y <= 2; y = y + 1) {
        for (var x = -2; x <= 2; x = x + 1) {
            let o = vec2<f32>(f32(x), f32(y));
            let s = at(uv + o * reach / size).rgb;
            halo = halo + s * s * exp(-dot(o, o) * 0.35);
        }
    }
    halo = halo / 7.6;
    let lum = clamp(bae_luma(vec4<f32>(c.rgb, 1.0)), 0.0, 1.0);
    // The beam is wider where it is brighter.
    let off = abs(fract(p.y / pitch) - 0.5) * 2.0;
    let beam = exp(-off * off * mix(5.5, 1.6, lum));
    var rgb = c.rgb * mix(1.0, beam * 1.35, params.lines / 100.0);
    let third = i32(floor(p.x / max(pitch / 3.0, 1.0))) % 3;
    let dots = select(vec3<f32>(0.42), vec3<f32>(1.75), vec3<i32>(0, 1, 2) == vec3<i32>(third));
    rgb = rgb * mix(vec3<f32>(1.0), dots, params.mask / 100.0);
    rgb = rgb + halo * params.glow / 100.0 * 0.9;
    let far = length((uv - 0.5) * vec2<f32>(1.1, 1.2));
    rgb = rgb * mix(1.0, smoothstep(0.86, 0.28, far), params.dark / 100.0);
    let blink = bae_hash(frame.seed, vec2<i32>(i32(floor(frame.time * 30.0)), 3)) - 0.5;
    rgb = rgb * (1.0 + blink * params.flicker / 100.0 * 0.6);
    bae_store(pixel, vec4<f32>(max(rgb, vec3<f32>(0.0)), 1.0) * c.a * glass + vec4<f32>(0.0, 0.0, 0.0, 1.0) * c.a * (1.0 - glass));
}
