"""The smear fitted to the pictures once the sharp frame lies on this one, then the motion again."""
import sys; sys.path.insert(0, "/home/user/tmp/deblur/lab/src")
from nudge import *; from smeartrue import true_smear, found
MORE = '''
// ---- stroke ----
fn even_of(c: vec4f, gain: f32) -> f32 {
    return (fx_luma(seen(c, gain)) * c.a - state[1].z * c.a) * state[1].w;
}
@compute @workgroup_size(8, 8)
fn trace(@builtin(workgroup_id) group: vec3u, @builtin(local_invocation_id) l: vec3u, @builtin(local_invocation_index) i: u32) {
    let at = vec2i(group.xy);
    let source = i32(u.flags.y);
    let size = u.grid.xy;
    let go = state[0].x > 0.0 && all(at < u.fields.zw);
    let wide = vec2f(size) / vec2f(u.fields.zw);
    let middle = (vec2f(at) + 0.5) * wide;
    let step = f32(u.steps.x);
    var a = vec4f(0.0);
    var b = vec4f(0.0);
    var c = vec4f(0.0);
    var ref_line = vec2f(0.0);
    if go { ref_line = smear_at(middle * step); }
    let from_ = vec2i(floor(middle - wide));
    let to_ = vec2i(ceil(middle + wide));
    let side = (to_ - from_ + 7) / 8;
    let gain = state[1][source];
    for (var k = 0; go && k < side.x * side.y; k++) {
        let cell = from_ + side * vec2i(l.xy) + vec2i(k % side.x, k / side.x);
        if any(cell < vec2i(0)) || any(cell >= size) || (cell.x + cell.y) % SKIP != 0 { continue; }
        let hat = 1.0 - abs(vec2f(cell) + 0.5 - middle) / wide;
        if any(hat <= vec2f(0.0)) { continue; }
        let p = (vec2f(cell) + 0.5) * step;
        let q = (p + motion(source, 1, p / field_size())) / step;
        var m = smear_at(p) / step;
        if dot(m, ref_line) < 0.0 { m = -m; }
        let reach = 0.5 * abs(m) + 1.0;
        if any(q < reach) || any(q > vec2f(size) - reach) { continue; }
        let mine = textureLoad(t0, cell, 0);
        let sharp = smeared(1 + source, q, m, size);
        let there = min(mine.a, sharp.a);
        if there <= 0.0 { continue; }
        let h = max(0.1 * length(m), 0.7);
        let v = even_of(mine, 1.0);
        let e = v - even_of(sharp, gain);
        let d = vec2f(
            even_of(smeared(1 + source, q, m + vec2f(h, 0.0), size), gain) - even_of(smeared(1 + source, q, m - vec2f(h, 0.0), size), gain),
            even_of(smeared(1 + source, q, m + vec2f(0.0, h), size), gain) - even_of(smeared(1 + source, q, m - vec2f(0.0, h), size), gain)) / (2.0 * h);
        // What differs much is something else.
        let odd = 1.0 + e * e / (OFF * OFF);
        let w = there * hat.x * hat.y / (odd * odd);
        a += w * vec4f(d.x * d.x, d.x * d.y, d.y * d.y, 1.0);
        b += w * vec4f(d, d * e);
        c += w * vec4f(e, e * e, 0.0, 0.0);
    }
    parts[0][i] = a;
    parts[1][i] = b;
    parts[2][i] = c;
    workgroupBarrier();
    if go && i < 3u { strokes[3 * (8 * at.y + at.x) + i32(i)] = summed(i); }
}
@compute @workgroup_size(8, 8)
fn stroke(@builtin(global_invocation_id) id: vec3u) {
    let at = vec2i(id.xy);
    if any(at >= u.fields.zw) || state[0].x <= 0.0 { return; }
    let k = 8 * at.y + at.x;
    let t = state[SMEARS + k];
    let step = f32(u.steps.x);
    var m = smear_at((vec2f(at) + 0.5) * vec2f(u.area.zw) / vec2f(u.fields.zw)) / step;
    let a = strokes[3 * k];
    let b = strokes[3 * k + 1];
    let c = strokes[3 * k + 2];
    let n = max(a.w, 1e-3);
    let g = a.xyz - vec3f(b.x * b.x, b.x * b.y, b.y * b.y) / n;
    let e = b.zw - b.xy * c.x / n;
    let calm = HOLDS * (g.x + g.z) + n * FLOORS;
    let xx = g.x + calm;
    let yy = g.z + calm;
    var d = vec2f(yy * e.x - g.y * e.y, xx * e.y - g.y * e.x) / (xx * yy - g.y * g.y);
    let most = max(0.3 * length(m), 0.5);
    d *= min(1.0, most / max(length(d), 1e-6));
    m = (m + d) * step;
    strokes[200 + k] = vec4f(m.x * m.x, m.x * m.y, m.y * m.y, t.w);
}
@compute @workgroup_size(8, 8)
fn stroked(@builtin(global_invocation_id) id: vec3u) {
    let at = vec2i(id.xy);
    if any(at >= u.fields.zw) || state[0].x <= 0.0 { return; }
    let k = 8 * at.y + at.x;
    state[SMEARS + k] = strokes[200 + k];
}
@group(0) @binding(13) var<storage, read_write> strokes: array<vec4f>;
'''
class Stroked(Lab):
    def __init__(s, plan=('s', 's', 's', 'n', 'n', 'n'), second=('n', 'n', 'n'), SKIP=2, OFF=.15, HOLDS=.02, FLOORS=1e-5, **kw):
        n = dict(CALM=1., ODD=2., WEIGHT='1.0', WINDOW=1., HOLD=.02, FLOOR=1e-6); n.update({k: v for k, v in kw.items() if k in n}); t = open(P).read()
        for a, b in kw.get('reps', ()): assert t.count(a) >= 1, a; t = t.replace(a, b)
        c = CODE
        for k, v in n.items(): c = c.replace(k, v if isinstance(v, str) else repr(float(v)))
        d = MORE.replace('SKIP', str(SKIP)).replace('HOLDS', repr(HOLDS)).replace('FLOORS', repr(FLOORS)).replace('OFF', repr(OFF))
        t += c + d; f = '/home/user/tmp/deblur/lab/wgsl/var/%s.wgsl' % hashlib.md5(t.encode()).hexdigest()[:10]; open(f, 'w').write(t); super().__init__(files=['effects/temporal/flow_sampling.wgsl', f]); s.plan = plan, second
        s.st2 = s.g.dev.create_buffer(size=16 * 300, usage=wgpu.BufferUsage.STORAGE)
    def two(s, entry, u, images, n, state):
        """a pass with the second buffer"""
        g = s.g; d = g.dev; V = wgpu.ShaderStage.COMPUTE; key = (entry, 'two')
        if key not in s.k:
            if s.fmt not in s.mods: s.mods[s.fmt] = d.create_shader_module(code=s.src.replace('WORKING_FORMAT', s.fmt))
            e = [{'binding': 0, 'visibility': V, 'buffer': {'type': 'uniform', 'min_binding_size': SIZE}}, {'binding': 11, 'visibility': V, 'buffer': {'type': 'storage', 'min_binding_size': 16}}, {'binding': 13, 'visibility': V, 'buffer': {'type': 'storage', 'min_binding_size': 16}}]
            if images: e.append({'binding': 1, 'visibility': V, 'texture': {'sample_type': 'unfilterable-float', 'view_dimension': '2d'}})
            l = d.create_bind_group_layout(entries=e); s.k[key] = (d.create_compute_pipeline(layout=d.create_pipeline_layout(bind_group_layouts=[l]), compute={'module': s.mods[s.fmt], 'entry_point': entry}), l)
        p, l = s.k[key]; b = d.create_buffer_with_data(data=bytes(u.b), usage=wgpu.BufferUsage.UNIFORM); e = [{'binding': 0, 'resource': {'buffer': b, 'offset': 0, 'size': SIZE}}, {'binding': 11, 'resource': {'buffer': state, 'offset': 0, 'size': state.size}}, {'binding': 13, 'resource': {'buffer': s.st2, 'offset': 0, 'size': s.st2.size}}]
        if images: e.append({'binding': 1, 'resource': images[0].create_view()})
        bg = d.create_bind_group(layout=l, entries=e)
        if g.enc is None: g.enc = d.create_command_encoder()
        ps = g.enc.begin_compute_pass(); ps.set_pipeline(p); ps.set_bind_group(0, bg); ps.dispatch_workgroups(*n, 1); ps.end()
    def run(s, entry, u, images, n, fmt=None, state=None):
        if entry == 'pair': s.small = images[0]; s.n8 = n
        if entry == 'agree': s.seen = images[:2]; s.pr = images[0]
        if entry == 'bring':
            ints = np.frombuffer(bytes(u.b), np.int32); fl = [int(x) for x in ints[84:86]]; sf = [int(x) for x in ints[86:88]]; src = int(np.frombuffer(bytes(u.b), np.uint32)[93]); w, h = s.pr.size[:2]; fresh = None
            for x in s.plan[src]:
                if x == 's': s.two('trace', u, [images[0]], sf, state); s.two('stroke', u, [], (1, 1), state); s.two('stroked', u, [], (1, 1), state); fresh = None
                else:
                    if fresh is None: pr = s.g.tex(w, h, fmt=s.fmt); fresh = s.g.tex(w, h, fmt=s.fmt); Lab.run(s, 'pair', u, [s.small, pr], s.n8, None, state); Lab.run(s, 'calm', u, [pr, fresh], s.n8, None, state)
                    Lab.run(s, 'nudge', u, [fresh, s.seen[1]], fl, None, state); Lab.run(s, 'settle', u, [], tuple(-(-i // 8) for i in fl), None, state)
        return Lab.run(s, entry, u, images, n, fmt, state)
def smears(lab, clips, tag, **kw):
    r = []
    for n, c in clips.items():
        i = {}; lab.clip(c.frames, 2, reach=1, info=i, **kw); l, a, w = found(i); f = i['fields']; yy, xx = np.mgrid[0:f[1], 0:f[0]] + .5; pts = np.stack([xx * c.W / f[0], yy * c.H / f[1]], -1); t = true_smear(c, 2, pts); tl = np.hypot(t[..., 0], t[..., 1]); v = np.stack([l * np.cos(a), l * np.sin(a)], -1); d = np.minimum(np.hypot(*(v - t).transpose(2, 0, 1)), np.hypot(*(v + t).transpose(2, 0, 1))); r.append('%4.1f %4.1f %4.1f           ' % tuple(np.quantile(d, [.25, .5, .9])))
    print('%-16s' % (tag + ' smear off'), ' '.join('%-26s' % x for x in r), flush=True)
if __name__ == '__main__':
    clips = make(); print('%-16s' % '', ' '.join('%-26s' % n for n in clips))
    for tag, lab in (('none', Stroked((), ())), ('s', Stroked('s', '')), ('sss', Stroked('sss', '')), ('ssssss', Stroked('ssssss', '')), ('sssnnn', Stroked()), ('sssnnnsnn', Stroked('sssnnnsnn'))): smears(lab, clips, tag); judge(lab, clips, tag)
