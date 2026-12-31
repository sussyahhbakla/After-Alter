fn composite_generator(p: vec2i, rgb: vec3f) -> vec4f {
    let base = texel(p);
    if params.blending_mode == 22u {
        // Both VR generators transfer HSV value, preserving the base hue
        // and saturation. A black base has zero saturation.
        let value = max(rgb.r,max(rgb.g,rgb.b));
        let peak = max(base.r,max(base.g,base.b));
        let tint = select(vec3f(1.),base.rgb/max(peak,1e-8),peak>0.);
        let mixed = mix(base.rgb,tint*(value*base.a),params.opacity*0.01);
        return bae_depth_clamp(vec4f(mixed,base.a));
    }
    let result = generated_blend(vec4f(bae_unpremultiply(base).rgb,1),rgb,
        params.opacity*0.01,params.blending_mode);
    return bae_depth_clamp(base.a*result);
}
