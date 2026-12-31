fn four_color_gradient(c: vec4<f32>, px: BaePixel) -> vec4<f32> {
    let p = vec2<f32>(px.pos);
    let distances = vec4<f32>(distance(p, params.point_1), distance(p, params.point_2),
        distance(p, params.point_3), distance(p, params.point_4));
    // AE's Blend adds a squared radius in the denominator of inverse-square weights.
    let radius = bae_scale(params.blend);
    let weights = 1.0 / (distances * distances + radius * radius);
    let rgb = (weights.x * params.color_1.rgb + weights.y * params.color_2.rgb +
        weights.z * params.color_3.rgb + weights.w * params.color_4.rgb) / dot(weights, vec4<f32>(1));
    // AE 26.2.1 adds a random number to each channel, evenly from -n to n levels of 255 for a
    // Jitter of 100 n (500 is the 100 % its control shows). One hash has three of them: its
    // upper, middle and lower eight bits begin one each.
    let random = fract(bae_hash(0u, px.pos) * vec3<f32>(1.0, 256.0, 65536.0));
    let jitter = (random - 0.5) * params.jitter * (2.0 / 25500.0);
    return c.a * generated_blend(vec4<f32>(bae_unpremultiply(c).rgb, 1.0), rgb + jitter, params.opacity * 0.01, params.blending_mode);
}
