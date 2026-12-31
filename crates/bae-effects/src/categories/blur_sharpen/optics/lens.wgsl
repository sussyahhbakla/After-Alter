// The steps of Camera Lens Blur around the iris (iris.wgsl).
fn light(c: vec4f) -> vec3f {
    var rgb = c.rgb;
    if enabled(22) { rgb = sign(rgb) * pow(abs(rgb), vec3f(2.2)); }
    let luma = fx_luma(rgb);
    let gain = max(0., luma - value(18)) * value(17) * 0.05;
    return (rgb + gain * mix(vec3f(1.), rgb / max(luma, 0.001), value(19) * 0.01)) * c.a;
}
// How far out of focus a pixel is, of the farthest that Blur Focal Distance leaves: 0 to 1.
fn distance_at(p: vec2f) -> f32 {
    let layer_size = vec2f(u.layer.zw - u.layer.xy);
    let size = vec2f(u.images[1].size) / u.images[1].scale;
    let xy = p - vec2f(u.layer.xy);
    let uv = select(xy - 0.5 * (layer_size - size), xy * size / max(layer_size, vec2f(1.)), value(12) == 2.);
    let map = aux_a(u.images[1].origin + uv);
    var depth = fx_luma(map.rgb);
    if value(11) > 1. { depth = map[u32(value(11)) - 2u]; }
    let far = abs(saturate(depth) - value(13)) / max(value(13), 1. - value(13));
    return select(far, 1. - far, enabled(14));
}
fn evaluate(p: vec2f) -> vec4f {
    switch u.stage {
        case 0u: { let c = src(p); return vec4f(light(c), c.a); }
        case 1u: { return vec4f(distance_at(p), 0., 0., 1.); }
        default: { return fx_bilinear(map_a, u.images[1], p, false); }
    }
}
