// Solve the regularized RGB covariance system using an LDL-transpose factorization.
fn slopes(diag: vec3f, off: vec3f, cov: vec3f, eps: f32) -> vec3f {
    let d0 = max(diag.r, 0.) + eps;
    let l10 = off.x / d0;
    let l20 = off.y / d0;
    let d1 = max(diag.g + eps - l10 * off.x, eps);
    let l21 = (off.z - l20 * off.x) / d1;
    let d2 = max(diag.b + eps - l20 * off.y - l21 * l21 * d1, eps);
    let y1 = cov.y - l10 * cov.x;
    let b = (cov.z - l20 * cov.x - l21 * y1) / d2;
    let g = y1 / d1 - l21 * b;
    return vec3f(cov.x / d0 - l10*g - l20*b, g, b);
}

// For each row, distances to the nearest nonempty and nonopaque pixels.
// A uniformly translucent region belongs to the edge even at zero radius.
fn edge_distances(p: vec2f, radius: f32) -> vec4f {
    var d = vec2f(radius + 1.);
    for (var x = 0.; x <= radius; x += 1.) {
        let l = src(vec2f(max(p.x-x, f32(u.layer.x)+0.5),p.y)).a;
        let r = src(vec2f(min(p.x+x, f32(u.layer.z)-0.5),p.y)).a;
        d = min(d, select(d,vec2f(x),vec2<bool>(max(l,r)>0.,min(l,r)<1.)));
        if all(d <= vec2f(radius)) { break; }
    }
    return vec4f(d,0.,1.);
}

fn edge_view(p: vec2f, radius: f32) -> vec4f {
    let c = src(p);
    var inside = vec2<bool>(c.a > 0., c.a < 1.);
    for (var y = -floor(radius); y <= radius; y += 1.) {
        if all(inside) { break; }
        let row = p.y+y;
        if row < f32(u.layer.y) || row >= f32(u.layer.w) { continue; }
        let d = fx_sample(map_a,u.images[1],vec2f(p.x,row),false).rg;
        inside = inside | (d*d + y*y <= vec2f(radius*radius));
    }
    var rgb = c.rgb;
    if all(inside) {
        rgb = 0.5*(vec3f(1.,1.,0.) + c.rrb);
        if u.store==2u {
            rgb=floor(0.5*(vec3f(255.,255.,0.)+round(c.rrb*255.)))/255.;
        }
    }
    return vec4f(rgb,1.);
}

fn evaluate(p: vec2f) -> vec4f {
    let soft = u.stage == 1u;
    let cleaner = u.stage == 0u;
    if u.index >= 8u {
        let radius = select(0., value(25u)*u.scale, enabled(24u));
        if u.index == 8u { return edge_distances(p,radius); }
        return edge_view(p,radius);
    }
    if u.index < 4u {
        let c = src(p);
        switch u.index {
            case 0u: { return c; }
            case 1u: { return c*c; }
            case 2u: { return vec4f(c.r*c.g, c.r*c.b, c.g*c.b, 0.); }
            default: { return vec4f(c.rgb*c.a, 0.); }
        }
    }
    // Intermediate channels are packed statistics, independent of alpha.
    if u.index == 4u || u.index == 5u {
        let m = fx_bilinear(input_tex, u.images[0], p, false);
        let variance = fx_bilinear(map_a, u.images[1], p, false) - m*m;
        let ia = fx_bilinear(map_c, u.images[3], p, false).rgb;
        if u.index == 5u {
            return vec4f(ia / max(m.a, 1e-6), saturate(2.*sqrt(max(variance.a, 0.))));
        }
        let off = fx_bilinear(map_b,u.images[2],p,false).rgb - m.rrg*m.gbb;
        let eps = select(0.001, 0.02, soft && !enabled(24u));
        let a = slopes(variance.rgb, off, ia - m.rgb*m.a, eps);
        return vec4f(a, m.a-dot(a,m.rgb));
    }

    let c = src(p);
    var a = c.a;
    var edge = 0.;
    var foreground = c.rgb;
    if u.index == 6u {
        let fit = fx_bilinear(map_b,u.images[2],p,false);
        a = saturate(dot(fit.rgb,c.rgb) + fit.a);
        if has(2u) {
            let context = fx_bilinear(map_c,u.images[3],p,false);
            edge = context.a;
            foreground = context.rgb;
        }
    }
    var contrast = value(16u)*0.01;
    var shift = 0.;
    var temporal = select(0.,0.35,enabled(2u));
    if !cleaner {
        contrast = select(value(6u), value(30u), soft)*0.01;
        shift = select(value(23u),value(33u),soft)*0.01;
        temporal = select(value(16u),select(0.,value(29u),value(35u)>2.),soft)*0.005;
        if enabled(8u) { temporal += saturate(value(10u)/360.)*value(9u)/(value(9u)+select(8.,4.,enabled(14u))); }
    }
    if has(0u) { a = mix(a,clamp(aux_a(p).a,a-edge,a+edge),saturate(temporal)*edge); }
    if cleaner {
        let curve = u.values[16].yz;
        if curve.x > 0. {
            if u.store==2u { a=round(a*255.)/255.; }
            a=0.5+curve.y*tanh(curve.x*(2.*a-1.));
        }
        return output(c.rgb,mix(c.a,a,value(1u)*0.01));
    }
    if soft {
        if (contrast > 0. || shift != 0.) && a > 0. && a < 1. {
            if u.store==2u { a=round(a*255.)/255.; }
            let curve = u.values[30].yz;
            let weight = pow(a, curve.x) * curve.y;
            a = weight / ((1. - a) + weight);
        }
    } else {
        a = saturate((a-0.5+shift*edge)/max(1.-contrast,0.01)+0.5);
    }
    if soft && enabled(20u) {
        // Decontamination map: excluded background, source, replacement.
        if a <= 0. { return gray(0.); }
        return gray(select(1.,100./255.,a>=235./255.));
    }
    if enabled(20u) { return gray(edge); }
    var rgb = c.rgb;
    if enabled(11u) {
        rgb = mix(rgb,foreground,value(22u)*0.01*edge*select(1.-a,1.,enabled(12u)));
    }
    return output(rgb,a);
}
