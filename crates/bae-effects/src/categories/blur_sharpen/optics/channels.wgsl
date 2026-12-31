struct Lane {
    source: vec4i,
    out: vec4i,
    factor: vec2i,
    radius: i32,
    padding: u32,
}
struct Params {
    lane: array<Lane,4>,
    roi: vec4i,
    source: vec4i,
    horizontal: u32,
    vertical: u32,
    repeat_edge: u32,
    store: u32,
    native_scale: f32,
    same_level: u32,
    halo: i32,
    horizontal_radius: i32,
    source_shift: vec2f,
    weights: array<vec4f,25>,
}
@group(0) @binding(0) var<uniform> u: Params;
@group(0) @binding(1) var a: texture_2d<f32>;
@group(0) @binding(2) var b: texture_2d<f32>;
@group(0) @binding(3) var c: texture_2d<f32>;
@group(0) @binding(4) var d: texture_2d<f32>;
@group(0) @binding(5) var color_out: texture_storage_2d<WORKING_FORMAT,write>;

fn load_edge(tex: texture_2d<f32>, q: vec2i, rect: vec4i) -> vec4f {
    if u.repeat_edge != 0u {return textureLoad(tex,clamp(q,rect.xy,rect.zw-1)-rect.xy,0);}
    if any(q<rect.xy) || any(q>=rect.zw) {return vec4f(0.);}
    return textureLoad(tex,q-rect.xy,0);
}
fn hor(tex: texture_2d<f32>, id: vec2i, ch: u32) -> f32 {
    let l = u.lane[ch];
    let halo = u.halo;
    if l.radius == 0 || any(id >= l.out.zw-l.out.xy+vec2i(0,2*halo)) { return 0.; }
    let p = id+l.out.xy-vec2i(0,halo);
    let r = select(0,l.radius,u.horizontal!=0u);
    let center = load_edge(tex,p,l.source)[ch];
    if r == 0 {return center;}
    var sum = center*u.weights[0][ch];
    for (var i=1; i<=r; i++) {
        let dx=vec2i(i,0);
        sum += (load_edge(tex,p-dx,l.source)[ch]+load_edge(tex,p+dx,l.source)[ch])*u.weights[i][ch];
    }
    return sum;
}
@compute @workgroup_size(8,8)
fn horizontal(@builtin(global_invocation_id) invocation: vec3u) {
    let p=vec2i(invocation.xy);
    if any(invocation.xy>=textureDimensions(color_out)){return;}
    if u.same_level != 0u {
        // All four convolutions use the same source texel at each offset.
        let center_xy = p + u.lane[0].out.xy - vec2i(0, u.halo);
        let rect = u.lane[0].source;
        var color = load_edge(a, center_xy, rect) * select(vec4f(1.), u.weights[0], u.horizontal_radius != 0);
        for (var i = 1; i <= u.horizontal_radius; i++) {
            let dx = vec2i(i, 0);
            color += u.weights[i] * (load_edge(a, center_xy-dx, rect) + load_edge(a, center_xy+dx, rect));
        }
        textureStore(color_out, p, color);
        return;
    }
    textureStore(color_out, p, vec4f(hor(a, p, 0u), hor(b, p, 1u), hor(c, p, 2u), hor(d, p, 3u)));
}

fn vertical_sum(p: vec2i) -> vec4f {
    let center = p + vec2i(0, u.halo);
    var color = textureLoad(a, center, 0) * select(vec4f(1.), u.weights[0], u.vertical != 0u);
    for (var i = 1; i <= u.halo; i++) {
        let dy = vec2i(0, i);
        color += u.weights[i] * (textureLoad(a, center-dy, 0) + textureLoad(a, center+dy, 0));
    }
    return color;
}

// In the alpha pass, recover the original straight colour. In the colour pass
// the filtered RGB already includes the new coverage. Only the integer formats
// need a clamp to the coverage range.
fn compose(color: vec4f, before: f32) -> vec4f {
    let rgb = select(vec3f(0.), color.rgb * (color.a / select(1., before, before != 0.)), before != 0.);
    return fx_stored(vec4f(rgb, color.a), u.store);
}

@compute @workgroup_size(8,8)
fn vertical(@builtin(global_invocation_id) invocation: vec3u) {
    if any(invocation.xy >= textureDimensions(color_out)) { return; }
    textureStore(color_out, invocation.xy, vertical_sum(vec2i(invocation.xy)));
}

@compute @workgroup_size(8,8)
fn vertical_native(@builtin(global_invocation_id) invocation: vec3u) {
    if any(vec2i(invocation.xy) >= u.roi.zw-u.roi.xy) { return; }
    let before = load_edge(b, vec2i(invocation.xy) + u.roi.xy, u.source).a;
    textureStore(color_out, invocation.xy, compose(vertical_sum(vec2i(invocation.xy)), before));
}
// What was there, between its texels.
fn unblurred(p: vec2f) -> vec4f {
    let q = p-0.5;
    let base=vec2i(floor(q)); let f=fract(q);
    let pixel=load_edge(b,base,u.source);
    if all(f==vec2f(0.)) { return pixel; }
    return mix(mix(pixel,load_edge(b,base+vec2i(1,0),u.source),f.x),
               mix(load_edge(b,base+vec2i(0,1),u.source),load_edge(b,base+vec2i(1,1),u.source),f.x),f.y);
}
fn result(p:vec2f,ch:u32,there:vec4f)->f32 {
    let l=u.lane[ch];
    if l.radius==0 { return there[ch]; }
    let q=p/vec2f(l.factor)-0.5;
    let base=vec2i(floor(q)); let f=fract(q);
    let local=base-l.out.xy;
    let center=textureLoad(a,local,0)[ch];
    if all(f==vec2f(0.)){return center;}
    return mix(mix(center,textureLoad(a,local+vec2i(1,0),0)[ch],f.x),
               mix(textureLoad(a,local+vec2i(0,1),0)[ch],textureLoad(a,local+vec2i(1,1),0)[ch],f.x),f.y);
}
@compute @workgroup_size(8,8)
fn resolve(@builtin(global_invocation_id) invocation:vec3u) {
    if any(invocation.xy>=textureDimensions(color_out)){return;}
    let p=(vec2f(u.roi.xy)+vec2f(invocation.xy)+0.5)*u.native_scale + u.source_shift;
    let there = unblurred(p);
    let color = vec4f(result(p, 0u, there), result(p, 1u, there), result(p, 2u, there), result(p, 3u, there));
    textureStore(color_out, invocation.xy, compose(color, there.a));
}
