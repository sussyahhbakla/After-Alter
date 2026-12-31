fn bae_unpremultiply(c:vec4f)->vec4f { return fx_unpremult(c); }
fn evaluate(p:vec2f)->vec4f {
    let base=fx_sample(input_tex,u.images[0],p,false);
    var linked=textureLoad(map_a,vec2i(0),0);
    let sample_mode=u32(value(2u));
    if u.store==2u && (sample_mode==1u || sample_mode==3u || sample_mode==4u || sample_mode==8u) {
        linked=floor(linked*255.)/255.;
    }
    let stencil=enabled(3u);
    let amount=value(4u)*0.01;
    let mode=u32(value(5u));
    // Color Link treats Dodge, Burn and Exclusion like Normal.
    if mode==1u || mode==10u || mode==11u || mode==16u {
        return mix(base,linked*select(1.,base.a,stencil),amount);
    }
    let color=fx_unpremult(linked).rgb;
    let opacity=amount*linked.a;
    // The shared blend table also contains a leading Copy slot.
    if stencil {
        let c=generated_blend(vec4f(fx_unpremult(base).rgb,1),color,opacity,mode+1u);
        return output(c.rgb,base.a);
    }
    if mode==15u {
        // Difference subtracts the premultiplied pixel, including its
        // rounding in an 8 bpc project, from the linked colour.
        let pixel=select(base.rgb,round(base.rgb*255.)/255.,u.store==2u);
        return mix(base,vec4f(abs(pixel-color),1.),opacity);
    }
    return generated_blend(base,color,opacity,mode+1u);
}
