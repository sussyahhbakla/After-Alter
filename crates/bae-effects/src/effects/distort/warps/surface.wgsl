// As AE 26.2.1: the feather goes in and out of the edge by as much; Normal puts the
// lens over the layer, None leaves the lens alone.
fn magnify(p:vec2f)->vec4f {
    let d=p-pt(1);let mag=v(3)*0.01;
    let dist=select(length(d),max(abs(d.x),abs(d.y)),v(10)>1.5);
    let r=v(2)*u.scale*select(1.,mag,v(11)>1.5);
    let feather=v(4)*u.scale*select(1.,mag,v(11)>2.5);
    let soft=feather+0.75*u.scale;
    let weight=(1.-smoothstep(r-soft,r+soft,dist))*v(5)*0.01;
    var q=pt(1)+d/mag;
    let c=sample_at(p);
    if v(8)==3. {q+=(fract(sin(dot(floor(p),vec2f(12.9898,78.233)))*4375.5453)-0.5)*min(mag-1.,4.);}
    var lens=sample_at(q);
    if v(8)==2. {let h=vec2f(0.5,0)*min(mag-1.,2.);lens=0.25*(sample_at(q+h)+sample_at(q-h)+sample_at(q+h.yx)+sample_at(q-h.yx));}
    if v(12)==2. {return lens*weight+c*(1.-lens.a*weight);}
    if v(12)==11. || v(12)==12. {return premult_dodge_burn(c,lens*weight,u32(v(12)));}
    return generated_blend(c,fx_unpremult(lens).rgb,lens.a*weight,u32(v(12)));
}
// The back of the page at `p` of the layer: the Back Page, stretched over the layer, or
// where there is none paper of Paper Color, as transparent as the layer itself.
fn paper(p:vec2f)->vec4f {
    if u.grid_size.x==0. {let a=sample_at(p).a;return vec4f(u.values[6].rgb*a,a);}
    return fx_bilinear(aux,u.images[1],u.grid_size.zw+(p-u.layer.xy)*u.grid_size.xy,false);
}
// As AE's plug-in (26.2.1): the back of the page is shaded where it curls, darker away
// from the light and with a white sheen toward it. Back Opacity lets what it covers
// through. The fold is as soft as CC Lens's edge.
fn page(p:vec2f)->vec4f {
    let radius=max(1.,v(3)*u.scale);let control=i32(v(8));
    var direction=rotate(vec2f(0,-1),radians(v(2)));var fold=pt(1);
    if control>=3 {
        // The corner lands on Fold Position, or the page starts to curl there
        // where Fold Radius is too large for that.
        let corner=pos(vec2f(f32((control-3)%2),f32((control-3)/2)));let pull=pt(1)-corner;
        if length(pull)<0.001 {return sample_at(p);}
        direction=unit(pull);fold=corner+direction*0.5*(length(pull)+min(3.14159265*radius,length(pull)));
    }
    let along=dot(fold-(p-0.5),direction);
    if along>=radius {return vec4f(0);}
    let edge=min(1.,(radius-along)*0.70710678);
    let curl=asin(clamp(along/radius,0.,1.));
    let front=sample_at(p+direction*(max(along,0.)-radius*curl));
    if v(7)==3. {return front*edge;}
    var back=paper(p+direction*(along+min(along,0.)-radius*(3.14159265-curl)));
    let toward=dot(rotate(vec2f(0,-1),radians(v(4))),direction);
    let sheen=max(0.,0.7-16.*(curl/1.57079633-0.4)*(curl/1.57079633-0.4));
    let lit=vec4f(mix(back.rgb,vec3f(back.a),sheen*toward*toward),back.a);
    let dark=vec4f(back.rgb*(1.-0.5*toward*toward*sin(curl)*sin(curl)),back.a);
    back=select(dark,lit,toward>0.)*v(9)*0.01;
    if v(7)==2. {return back*edge;}
    return (back+front*(1.-back.a))*edge;
}
fn warp(p:vec2f)->vec4f {
    switch u.kind {
        case 2u:{return magnify(p);}
        case 4u:{return page(p);}
        default:{
            // CC Lens, as AE's plug-in reads its picture: Size is of half the layer's
            // diagonal, and Convergence draws in with the square of the distance.
            let d=p-0.5-pt(1);let size=length(u.layer.zw)*v(2)*0.005;let r=length(d);
            if size<=0. {return vec4f(0);}
            let k=1.-v(3)*0.01*r*r/(size*size);
            return sample_at(pt(1)+d*k+0.5)*clamp((size-r)*0.70710678,0.,1.);
        }
    }
}
