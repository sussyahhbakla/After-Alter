fn soft_tint(c: vec4<f32>, px: BaePixel) -> vec4<f32> {
    let s = bae_unpremultiply(c);
    let light = dot(s.rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
    let tinted = mix(s.rgb, params.tint.rgb * light * 1.6, params.amount / 100.0);
    return bae_premultiply(vec4<f32>(tinted, s.a));
}
