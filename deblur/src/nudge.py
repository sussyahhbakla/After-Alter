"""A direct step after the fits: the motion is moved until the pictures themselves agree."""
import sys; sys.path.insert(0, "/home/user/tmp/deblur/lab/src")
from place import *; import wg, hashlib
P = '/home/user/w/deblur/crates/bae-effects/src/effects/temporal/deblur.wgsl'
CODE = '''
// ---- nudge ----
@compute @workgroup_size(8, 8)
fn calm(@builtin(global_invocation_id) id: vec3u) {
    let size = u.grid.zw;
    let cell = vec2i(id.xy);
    if any(cell >= size) || state[0].x <= 0.0 { return; }
    var sum = vec4f(0.0);
    for (var y = -2; y <= 2; y++) {
        for (var x = -2; x <= 2; x++) {
            let c = textureLoad(t0, clamp(cell + vec2i(x, y), vec2i(0), size - 1), 0);
            sum += exp(-f32(x * x + y * y) / (2.0 * CALM * CALM)) * vec4f(c.xyz, 1.0);
        }
    }
    textureStore(out, cell, vec4f(sum.xyz / sum.w, 1.0));
}
fn slope_of(x: f32) -> vec4f {
    let x2 = x * x;
    return 0.5 * vec4f(-1.0 + 4.0 * x - 3.0 * x2, -10.0 * x + 9.0 * x2, 1.0 + 8.0 * x - 9.0 * x2, 3.0 * x2 - 2.0 * x);
}
// The other frame at `q` (cells): how bright, its slope, and how much there is.
fn calm_at(q: vec2f) -> vec4f {
    let size = u.grid.zw;
    let s = q - 0.5;
    let i = vec2i(floor(s)) - 1;
    let f = fract(s);
    let wx = cubic(f.x);
    let wy = cubic(f.y);
    let dx = slope_of(f.x);
    let dy = slope_of(f.y);
    var sum = vec3f(0.0);
    var least = 1.0;
    for (var y = 0; y < 4; y++) {
        for (var x = 0; x < 4; x++) {
            let c = textureLoad(t0, clamp(i + vec2i(x, y), vec2i(0), size - 1), 0);
            sum += c.y * vec3f(wx[x] * wy[y], dx[x] * wy[y], wx[x] * dy[y]);
            least = min(least, c.z);
        }
    }
    return vec4f(sum, least);
}
@compute @workgroup_size(8, 8)
fn nudge(@builtin(workgroup_id) group: vec3u, @builtin(local_invocation_id) l: vec3u, @builtin(local_invocation_index) i: u32) {
    let at = vec2i(group.xy);
    let source = i32(u.flags.y);
    let n = u.steps.z / 8;
    let size = u.grid.zw;
    let go = state[0].x > 0.0 && all(at < u.fields.xy);
    var a = vec4f(0.0);
    var b = vec4f(0.0);
    var c = vec4f(0.0);
    for (var k = 0; go && k < n * n; k++) {
        let cell = u.steps.z * at + n * vec2i(l.xy) + vec2i(k % n, k / n);
        if any(cell >= size) || any(cell < vec2i(1)) || any(cell >= size - 1) { continue; }
        let p = (vec2f(cell) + 0.5) / f32(u.steps.z);
        let m = motion(source, 1, p);
        let q = vec2f(cell) + 0.5 + m / f32(u.steps.y);
        if any(q < vec2f(1.5)) || any(q > vec2f(size) - 1.5) { continue; }
        let mine = textureLoad(t0, cell, 0);
        let other = calm_at(q);
        var w = min(mine.z, other.w);
        let v = load_flow_in(t1, cell, vec2i(0), size);
        let off = (v - m) / f32(u.steps.y);
        let odd = 1.0 + dot(off, off) / (ODD * ODD);
        w *= WEIGHT / (odd * odd);
        if w <= 0.0 { continue; }
        let g = 0.5 * (other.yz + 0.5 * vec2f(
            textureLoad(t0, cell + vec2i(1, 0), 0).x - textureLoad(t0, cell - vec2i(1, 0), 0).x,
            textureLoad(t0, cell + vec2i(0, 1), 0).x - textureLoad(t0, cell - vec2i(0, 1), 0).x));
        let e = mine.x - other.x;
        a += w * vec4f(g.x * g.x, g.x * g.y, g.y * g.y, 1.0);
        b += w * vec4f(g, g * e);
        c += w * vec4f(e, e * e, 0.0, 0.0);
    }
    parts[0][i] = a;
    parts[1][i] = b;
    parts[2][i] = c;
    workgroupBarrier();
    if go && i < 3u { state[field(source, at) + i32(i)] = summed(i); }
}
@compute @workgroup_size(8, 8)
fn settle(@builtin(global_invocation_id) id: vec3u) {
    let at = vec2i(id.xy);
    if any(at >= u.fields.xy) || state[0].x <= 0.0 { return; }
    let source = i32(u.flags.y);
    let a = around(source, at, 0, WINDOW);
    let b = around(source, at, 1, WINDOW);
    let c = around(source, at, 2, WINDOW);
    let n = max(a.w, 1e-3);
    // Without what is brighter all over.
    let g = a.xyz - vec3f(b.x * b.x, b.x * b.y, b.y * b.y) / n;
    let e = b.zw - b.xy * c.x / n;
    let calm = HOLD * (g.x + g.z) + n * FLOOR;
    let xx = g.x + calm;
    let yy = g.z + calm;
    let d = vec2f(yy * e.x - g.y * e.y, xx * e.y - g.y * e.x) / (xx * yy - g.y * g.y);
    let to = field(source, at) + 5;
    state[to] += vec4f(clamp(d, vec2f(-1.0), vec2f(1.0)) * f32(u.steps.y), 0.0, 0.0);
}
'''
PASS.update(calm='1os', nudge='12s', settle='s')
class Nudged(Lab):
    def __init__(s, rounds=3, CALM=1., ODD=2., WEIGHT='1.0', WINDOW=1., HOLD=.02, FLOOR=1e-6, reps=()):
        t = open(P).read()
        for a, b in reps: assert s_count(t, a), a; t = t.replace(a, b)
        c = CODE
        for k, v in dict(CALM=CALM, ODD=ODD, WEIGHT=WEIGHT, WINDOW=WINDOW, HOLD=HOLD, FLOOR=FLOOR).items(): c = c.replace(k, v if isinstance(v, str) else repr(float(v)))
        t += c; f = '/home/user/tmp/deblur/lab/wgsl/var/%s.wgsl' % hashlib.md5(t.encode()).hexdigest()[:10]; open(f, 'w').write(t); super().__init__(files=['effects/temporal/flow_sampling.wgsl', f]); s.rounds = rounds
    def run(s, entry, u, images, n, fmt=None, state=None):
        if entry == 'agree': s.seen = images[:2]; s.pr = images[0]; s.n8 = n
        if entry == 'bring' and s.rounds:
            w, h = s.pr.size[:2]; c = s.g.tex(w, h, fmt=s.fmt); Lab.run(s, 'calm', u, [s.pr, c], s.n8, None, state); fl = [int(x) for x in np.frombuffer(bytes(u.b), np.int32)[84:86]]
            for r in range(s.rounds): Lab.run(s, 'nudge', u, [c, s.seen[1]], fl, None, state); Lab.run(s, 'settle', u, [], tuple(-(-i // 8) for i in fl), None, state)
        return Lab.run(s, entry, u, images, n, fmt, state)
def s_count(t, a): return t.count(a) >= 1
if __name__ == '__main__':
    clips = make(); print('%-16s' % '', ' '.join('%-26s' % n for n in clips))
    judge(Nudged(0), clips, 'none'); judge(Nudged(1), clips, '1'); judge(Nudged(3), clips, '3'); judge(Nudged(6), clips, '6')
    judge(Nudged(0), clips, 'high none', method=2); judge(Nudged(3), clips, 'high 3', method=2)
