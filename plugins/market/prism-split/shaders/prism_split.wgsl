// Sixteen places along the way, each with its colour of the spectrum.

// Never past the edge of the picture: there is nothing there, and nothing is not dark or light.
fn inside(p: vec2<f32>) -> vec2<f32> {
    let r = bae_rect_input();
    return clamp(p, vec2<f32>(r.min) + 0.5, vec2<f32>(r.max) - 0.5);
}

const STEPS: i32 = 16;

// Red at 0, green in the middle, blue at 1. Together they are white.
fn spectrum(t: f32) -> vec3<f32> {
    let r = clamp(1.0 - abs(t - 0.10) * 2.4, 0.0, 1.0);
    let g = clamp(1.0 - abs(t - 0.50) * 2.6, 0.0, 1.0);
    let b = clamp(1.0 - abs(t - 0.90) * 2.4, 0.0, 1.0);
    return vec3<f32>(r, g, b);
}

@compute @workgroup_size(8, 8)
fn split(@builtin(global_invocation_id) id: vec3<u32>) {
    let pixel = bae_target_pixel(id);
    if (!bae_in_target(pixel)) {
        return;
    }
    let p = vec2<f32>(pixel) + 0.5;
    let b = frame.layer_bounds;
    let size = vec2<f32>(b.max - b.min);
    let a = radians(params.angle);
    var way = vec2<f32>(cos(a), sin(a)) * bae_scale(params.amount);
    if (params.mode == 2u) {
        let from_center = (p - params.center) / (0.5 * length(size));
        let r = length(from_center);
        let clear = params.clear / 100.0;
        way = from_center / max(r, 1e-4) * smoothstep(clear, 1.0, r) * bae_scale(params.amount);
    }
    // A pixel of the picture stays in it; one beside it shows what is thrown out there.
    let r = bae_rect_input();
    let own = all(pixel >= r.min) && all(pixel < r.max) && bae_load_input(pixel).a > 0.999;
    var sum = vec3<f32>(0.0);
    var weight = vec3<f32>(0.0);
    var alpha = 0.0;
    for (var i = 0; i < STEPS; i = i + 1) {
        let t = (f32(i) + 0.5) / f32(STEPS);
        let c = bae_sample_input(select(p + way * (t - 0.5), inside(p + way * (t - 0.5)), own));
        let w = spectrum(t);
        sum = sum + bae_to_linear(c).rgb * w;
        weight = weight + w;
        alpha = max(alpha, c.a);
    }
    let split = bae_from_linear(vec4<f32>(sum / weight, alpha));
    bae_store(pixel, mix(split, bae_load_input(pixel), params.blend / 100.0));
}
