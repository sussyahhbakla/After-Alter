fn duotone(c: vec4<f32>, px: BaePixel) -> vec4<f32> {
    let s = bae_unpremultiply(c);
    let k = params.contrast / 100.0;
    let gain = select(1.0 + k, 1.0 / max(1.0 - k, 0.02), k > 0.0);
    var t = clamp((bae_luma(vec4<f32>(s.rgb, 1.0)) - 0.5) * gain + 0.5, 0.0, 1.0);
    t = pow(t, exp2(-params.balance / 50.0));
    var out = mix(params.shadows.rgb, params.highlights.rgb, t);
    if (params.three != 0u) {
        out = mix(
            mix(params.shadows.rgb, params.middle.rgb, clamp(t * 2.0, 0.0, 1.0)),
            params.highlights.rgb, clamp(t * 2.0 - 1.0, 0.0, 1.0));
    }
    return bae_premultiply(vec4<f32>(mix(out, s.rgb, params.blend / 100.0), s.a));
}
