// Ordered dithering: a pattern of 8 x 8 thresholds says which of two colours a pixel gets.

// Never past the edge of the picture: there is nothing there, and nothing is not dark or light.
fn inside(p: vec2<f32>) -> vec2<f32> {
    let r = bae_rect_input();
    return clamp(p, vec2<f32>(r.min) + 0.5, vec2<f32>(r.max) - 0.5);
}

fn threshold(cell: vec2<i32>) -> f32 {
    var x = u32(cell.x & 7);
    var y = u32(cell.y & 7);
    var v = 0u;
    // (The bits of x ^ y and y, woven into each other from the lowest up: Bayer's matrix.)
    let m = x ^ y;
    for (var i = 0u; i < 3u; i = i + 1u) {
        v = (v << 2u) | (((m >> i) & 1u) << 1u) | ((y >> i) & 1u);
    }
    return (f32(v) + 0.5) / 64.0 - 0.5;
}

fn nearest_pc(c: vec3<f32>) -> vec3<f32> {
    var pc = array<vec3<f32>, 16>(
        vec3<f32>(0.0, 0.0, 0.0), vec3<f32>(0.11, 0.17, 0.33), vec3<f32>(0.49, 0.15, 0.33), vec3<f32>(0.0, 0.53, 0.32),
        vec3<f32>(0.67, 0.32, 0.21), vec3<f32>(0.37, 0.34, 0.31), vec3<f32>(0.76, 0.76, 0.78), vec3<f32>(1.0, 0.95, 0.91),
        vec3<f32>(1.0, 0.0, 0.30), vec3<f32>(1.0, 0.64, 0.0), vec3<f32>(1.0, 0.93, 0.15), vec3<f32>(0.0, 0.89, 0.21),
        vec3<f32>(0.16, 0.68, 1.0), vec3<f32>(0.51, 0.46, 0.61), vec3<f32>(1.0, 0.47, 0.66), vec3<f32>(1.0, 0.80, 0.67));
    var best = 1e9;
    var out = pc[0];
    for (var i = 0; i < 16; i = i + 1) {
        let d = (pc[i] - c) * vec3<f32>(0.55, 0.77, 0.45);
        let far = dot(d, d);
        if (far < best) {
            best = far;
            out = pc[i];
        }
    }
    return out;
}

@compute @workgroup_size(8, 8)
fn dither(@builtin(global_invocation_id) id: vec3<u32>) {
    let pixel = bae_target_pixel(id);
    if (!bae_in_target(pixel)) {
        return;
    }
    let size = max(bae_scale(params.size), 1.0);
    let cell = floor((vec2<f32>(pixel) + 0.5) / size);
    let middle = (cell + 0.5) * size;
    var sum = vec4<f32>(0.0);
    for (var i = 0; i < 4; i = i + 1) {
        let o = vec2<f32>(f32(i & 1), f32(i >> 1u)) - 0.5;
        sum = sum + bae_sample_input(inside(middle + o * size * 0.5));
    }
    let c = bae_unpremultiply(sum * 0.25);
    // Whole pixels: no soft edges in this picture.
    let alpha = select(0.0, 1.0, c.a > 0.5);
    let t = threshold(vec2<i32>(cell)) * params.spread / 100.0;
    let rgb = clamp(c.rgb + params.brightness / 100.0, vec3<f32>(0.0), vec3<f32>(1.0));
    let lum = bae_luma(vec4<f32>(rgb, 1.0));
    var out: vec3<f32>;
    switch (params.palette) {
        case 1u: {
            out = select(params.dark.rgb, params.light.rgb, lum + t > 0.5);
        }
        case 2u: {
            let green = array<vec3<f32>, 4>(vec3<f32>(0.06, 0.22, 0.06), vec3<f32>(0.19, 0.38, 0.19), vec3<f32>(0.55, 0.67, 0.06), vec3<f32>(0.61, 0.74, 0.06));
            let n = i32(clamp(floor(lum * 3.0 + t + 0.5), 0.0, 3.0));
            out = green[n];
        }
        case 3u: {
            out = nearest_pc(rgb + t * 0.24);
        }
        default: {
            let n = f32(max(params.steps, 2) - 1);
            out = clamp(floor(rgb * n + t + 0.5) / n, vec3<f32>(0.0), vec3<f32>(1.0));
        }
    }
    bae_store(pixel, vec4<f32>(out, 1.0) * alpha);
}
