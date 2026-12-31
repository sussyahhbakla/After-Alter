import sys; sys.path.insert(0, "/home/user/tmp/deblur/lab/src")
from p4 import *; import nudge, stroke
A = nudge.CODE.index('@compute @workgroup_size(8, 8)\nfn settle')
SETTLE = '''
fn step_of(source: i32, at: vec2i, sigma: f32, hold: f32, lean: vec2f) -> vec2f {
    let a = around(source, at, 0, sigma);
    let b = around(source, at, 1, sigma);
    let c = around(source, at, 2, sigma);
    let n = max(a.w, 1e-3);
    // Without what is brighter all over.
    let g = a.xyz - vec3f(b.x * b.x, b.x * b.y, b.y * b.y) / n;
    let e = b.zw - b.xy * c.x / n;
    let calm = 0.02 * (g.x + g.z) + hold * f32(u.steps.z * u.steps.z);
    let xx = g.x + calm;
    let yy = g.z + calm;
    let r = e + calm * lean;
    return clamp(vec2f(yy * r.x - g.y * r.y, xx * r.y - g.y * r.x) / (xx * yy - g.y * g.y), vec2f(-1.0), vec2f(1.0));
}
@compute @workgroup_size(8, 8)
fn settle(@builtin(global_invocation_id) id: vec3u) {
    let at = vec2i(id.xy);
    if any(at >= u.fields.xy) || state[0].x <= 0.0 { return; }
    let source = i32(u.flags.y);
    let wide = step_of(source, at, WIDE, HOLDW, vec2f(0.0));
    let d = step_of(source, at, NEAR, HOLDN, wide);
    let to = field(source, at) + 5;
    state[to] += vec4f(d * f32(u.steps.y), 0.0, 0.0);
}
'''
OLDCODE = nudge.CODE
def two(a='sssnnn', b='nnn', WIDE=3., HOLDW=1e-5, HOLDN=1e-4, NEAR=1., **k):
    c = SETTLE
    for n, v in dict(WIDE=WIDE, HOLDW=HOLDW, HOLDN=HOLDN, NEAR=NEAR).items(): c = c.replace(n, repr(float(v)))
    stroke.CODE = OLDCODE[:A] + c; l = lab(a, b, 8., **k); stroke.CODE = OLDCODE; return l
if __name__ == '__main__':
    data = [d for d in twelve() if d[0] in ('big', 'mid', 'roll', 'soft', 'huge', 'move', 'noisy', 'tight')]; print('%-14s' % '', ' '.join('%-14s' % d[0] for d in data))
    full(lab('sssnnn', 'nnn', 8.), 'one window', data)
    for w in (2., 3.):
        for h in (1e-4, 1e-3): full(two(WIDE=w, HOLDN=h), 'wide %g %g' % (w, h), data)
    full(two(WIDE=2., HOLDN=1e-2), 'wide 2 1e-2', data)
