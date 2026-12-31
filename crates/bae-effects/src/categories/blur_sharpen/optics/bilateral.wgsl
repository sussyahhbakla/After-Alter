fn bilateral_output(rgb:vec3f, alpha:f32)->vec4f {
    // Colorize also controls the output, including the upsample fallback.
    return output(select(vec3f(fx_luma(rgb)),rgb,enabled(3)),alpha);
}
fn evaluate(p:vec2f)->vec4f {
    let c=src(p);
    let r=value(1)*u.scale;
    let sigma=max(value(2)/255.,0.0001);
    let chroma=enabled(3);
    if u.index == 1u {
        // Joint bilateral upsample: compare four coarse guidance samples to the
        // full-resolution center so a colour edge cannot leak across the tile.
        let image = u.images[1];
        let xy = (p-image.origin)*image.scale-0.5;
        let base = vec2i(floor(xy)); let f = fract(xy);
        var sum = vec3f(0.); var weight = 0.;
        for (var y=0; y<=1; y++) { for (var x=0; x<=1; x++) {
            let texel = clamp(base + vec2i(x,y), vec2i(0), vec2i(image.size)-1);
            let pos = image.origin + (vec2f(texel)+0.5)/image.scale;
            let d = aux_b(pos).rgb - c.rgb;
            let distance = select(pow(abs(fx_luma(d)),2.), dot(d,d)/3., chroma);
            let w = select(1.-f.x,f.x,x==1)*select(1.-f.y,f.y,y==1)*exp(-0.5*distance/(sigma*sigma));
            sum += fx_load(map_a,image,texel,true).rgb*w; weight += w;
        }}
        if weight > 1e-6 {return bilateral_output(sum/weight,c.a);}
        return bilateral_output(c.rgb,c.a);
    }
    var sum=c.rgb;var norm=1.;
    let taps=i32(clamp(ceil(r),1.,5.));
    for(var y=-taps;y<=taps;y++){for(var x=-taps;x<=taps;x++){
        if x==0 && y==0{continue;}
        let uv=vec2f(f32(x),f32(y))/f32(taps);
        let q=clamp(p+uv*r,vec2f(u.layer.xy)+0.5,vec2f(u.layer.zw)-0.5);
        let other=src(q);let d=other.rgb-c.rgb;
        let distance=select(pow(abs(fx_luma(d)),2.),dot(d,d)/3.,chroma);
        let w=exp(-2.*dot(uv,uv)-0.5*distance/(sigma*sigma))*other.a;
        sum+=w*other.rgb;norm+=w;
    }}
    return bilateral_output(sum/norm,c.a);
}
