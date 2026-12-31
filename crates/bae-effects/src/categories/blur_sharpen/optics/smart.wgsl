// Split exp(-x*x) over [-2, 2] into 25 equal-mass bins. The centre
// sample and these mirrored midpoints have equal weight. Nonuniform
// spacing keeps thin features from repeating at regular intervals.
// x[i] = erf_inverse(2 * i * erf(2) / 25), i = 1..12.
const WIDE_TAPS = array<f32,12>(
    0.070684,0.142083,0.214965,0.290212,
    0.368906,0.452469,0.542901,0.643238,
    0.758573,0.898706,1.087334,1.420888,
);

// Smart Blur works on each straight channel, including alpha. In AE 26.2.1
// a 35-level green step blends at radius 3, threshold 50 while a simultaneous
// 56-level red step stays sharp. Both survive at radius 50, threshold 75.
fn evaluate(p:vec2f)->vec4f {
    let r=max(value(1)*u.scale,0.001);
    let threshold=value(2)/255.;
    if u.stage==2u {
        // Only the pixel before a transition is marked. AE leaves the last
        // row and column of the filtered image alone in both edge modes.
        let c=aux_a(p);
        if any(p+1.>=vec2f(u.layer.zw)) {return output(c.rgb,c.a);}
        let dx=abs(aux_a(p+vec2f(1,0))-c);
        let dy=abs(aux_a(p+vec2f(0,1))-c);
        let edge=any(max(dx,dy)>vec4f(threshold*inverseSqrt(max(1.,r))));
        return output(select(select(vec3f(0.),c.rgb,value(3)==3.),vec3f(1.),edge),c.a);
    }

    // Approximate the observed range cutoff by comparing squared contrast
    // over a half radius with the squared threshold. Stop at the first
    // rejected tap on each side so distant similar colours cannot leak in.
    let limit=threshold*inverseSqrt(max(1.,0.5*r));
    let axis=select(vec2f(1,0),vec2f(0,1),u.stage==1u);
    let low=vec2f(u.layer.xy)+0.5;
    let high=vec2f(u.layer.zw)-0.5;
    let c=src(p);
    var sum=vec4f(0.);
    var weights=vec4f(1.);
    var left=vec4f(1.);
    var right=vec4f(1.);
    let count=i32(min(ceil(2.*r),12.));
    for (var i=1;i<=count;i++) {
        var d=round(r*WIDE_TAPS[i-1]);
        var w=1.;
        if r<12. {
            d=max(1.,round(2.*r*f32(i)/f32(count)));
            w=exp(-d*d/(r*r));
        }
        let a=src(clamp(p-axis*d,low,high))-c;
        let b=src(clamp(p+axis*d,low,high))-c;
        left=select(left,vec4f(0.),abs(a)>vec4f(limit));
        right=select(right,vec4f(0.),abs(b)>vec4f(limit));
        sum+=(left*a+right*b)*w;
        weights+=(left+right)*w;
    }
    let color=c+sum/weights;
    return output(color.rgb,color.a);
}
