fn auto_point(i:u32)->vec2f {
    let uv=fract((f32(i)+0.5)*vec2f(0.618034,0.414214));
    return mix(vec2f(u.layer.xy),vec2f(u.layer.zw),0.1+0.8*uv);
}
// Match Grain and Remove Grain share the display pass. Only the latter
// rounds its preview rectangle to pixel boundaries and draws two rows inside.
fn grain_edge(p:vec2f,center:vec2f,size:vec2f)->f32 {
    if mask_view()==4u {
        return max(abs(p.x-center.x)-0.5*size.x,abs(p.y-center.y)-0.5*size.y);
    }
    let extent=floor(size+0.5);
    let lo=floor(center+0.5)-floor(extent*0.5);
    let d=max(lo-p,p-(lo+extent));
    return max(d.x,d.y);
}
fn sample_boxes(p:vec2f, base:u32)->bool {
    for(var i=0u;i<u32(value(count_id()));i++){
        var center=auto_point(i);
        if value(selection_id())==2.{center=u.values[base+i].xy;}
        let size=vec2f(value(size_id())*u.scale);
        if mask_view()==3u && value(selection_id())==2. {
            let edge=grain_edge(p,center,size);
            if edge<0. && edge>=-2.{return true;}
        } else {
            let d=abs(p-center)-0.5*size;
            let edge=max(d.x,d.y);
            if edge<0. && edge>=-1.{return true;}
        }
    }
    return false;
}
fn evaluate(p:vec2f)->vec4f {
    let c=src(p);
    let view=u32(value(view_id()));
    if view==mask_view(){return gray(matte(p,c.rgb));}
    if view==2u || (mask_view()==4u && view==3u){
        if sample_boxes(p,select(first_point(),70u,view==3u)){return u.values[sample_box_id()];}
        if mask_view()==4u && view==2u && has(2u){
            let uv=(p-vec2f(u.layer.xy))/max(vec2f(u.layer.zw-u.layer.xy),vec2f(1.));
            let ref_pixel=aux_c(u.images[3].origin+uv*vec2f(u.images[3].size)/u.images[3].scale);
            return output(ref_pixel.rgb,ref_pixel.a);
        }
        return output(c.rgb,c.a);
    }
    if view==1u{
        let size=u.scale*vec2f(value(width_id()),value(height_id()));
        let edge=grain_edge(p,u.values[center_id()].xy,size);
        if edge>0.{return output(c.rgb,c.a);}
        if edge>=-select(1.,2.,mask_view()==3u) && enabled(box_id()){return u.values[box_color_id()];}
    }
    let sigma=fx_load(map_a,u.images[1],vec2i(0),true).rgb;
    return output(mix(process(p,c,sigma),c.rgb,kept(p,c.rgb)),c.a);
}
