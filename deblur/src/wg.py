"""Runs the repository's deblur.wgsl as deblur.rs will: the same passes, sizes and uniforms."""
import sys, math, struct, time; sys.path.insert(0, "/home/user/tmp/deblur/lab/src")
import numpy as np, wgpu
from gpu import Gpu, U, Flow, text, PRELUDE, groups
D = ['effects/temporal/flow_sampling.wgsl', 'effects/temporal/deblur.wgsl']
SIZE = 416
PASS = dict(measure='1o', gather='1o', decide='123456789s', average='123456789os', halve='1os', pair='1os', gate='os', agree='12os', sum='23s', solve='s', bring='1os', lows='1s', even='s',
            judge='1os', soften='12os', lights='1fs', gains='s', mend='123456789fos')
SLOT = dict([(str(i), i) for i in range(1, 10)] + [('o', 10), ('s', 11), ('f', 12)])
class Lab:
    def __init__(s, half=True, files=D, flow='/home/user/tmp/deblur/lab/wgsl/flow.wgsl'):
        s.g = Gpu(); s.files = files; s.fmt = 'rgba16float' if half else 'rgba32float'; s.k = {}; s.flow = Flow(s.g, ['effects/temporal/flow_sampling.wgsl', flow], s.fmt); s.blank = s.g.tex(1, 1, np.zeros((1, 1, 4)), s.fmt)
        s.src = '\n'.join(text(f) for f in PRELUDE + list(files)); s.mods = {}
    def kernel(s, entry, fmt):
        key = (entry, fmt)
        if key not in s.k:
            d = s.g.dev; V = wgpu.ShaderStage.COMPUTE
            if fmt not in s.mods: s.mods[fmt] = d.create_shader_module(code=s.src.replace('WORKING_FORMAT', fmt))
            e = [{'binding': 0, 'visibility': V, 'buffer': {'type': 'uniform', 'min_binding_size': SIZE}}]
            for c in PASS[entry]:
                if c == 'o': e.append({'binding': 10, 'visibility': V, 'storage_texture': {'access': 'write-only', 'format': fmt, 'view_dimension': '2d'}})
                elif c == 's': e.append({'binding': 11, 'visibility': V, 'buffer': {'type': 'storage', 'min_binding_size': 16}})
                else: e.append({'binding': SLOT[c], 'visibility': V, 'texture': {'sample_type': 'unfilterable-float', 'view_dimension': '2d'}})
            l = d.create_bind_group_layout(entries=e); p = d.create_compute_pipeline(layout=d.create_pipeline_layout(bind_group_layouts=[l]), compute={'module': s.mods[fmt], 'entry_point': entry}); s.k[key] = (p, l)
        return s.k[key]
    def run(s, entry, u, images, n, fmt=None, state=None):
        """images: in the order of the slots of the pass, the output among them; n: workgroups"""
        g = s.g; p, l = s.kernel(entry, fmt or s.fmt); b = g.dev.create_buffer_with_data(data=bytes(u.b), usage=wgpu.BufferUsage.UNIFORM); e = [{'binding': 0, 'resource': {'buffer': b, 'offset': 0, 'size': SIZE}}]; it = iter(images)
        for c in PASS[entry]:
            if c == 's': e.append({'binding': 11, 'resource': {'buffer': state, 'offset': 0, 'size': state.size}})
            else: t = next(it); e.append({'binding': SLOT[c], 'resource': (t if t is not None else s.blank).create_view()})
        bg = g.dev.create_bind_group(layout=l, entries=e)
        if g.enc is None: g.enc = g.dev.create_command_encoder()
        ps = g.enc.begin_compute_pass(); ps.set_pipeline(p); ps.set_bind_group(0, bg); ps.dispatch_workgroups(*n, 1); ps.end()
    def measure(s, frame, area, look):
        w, h = area[2:]; blocks = ((w + 31) // 32, (h + 31) // 32); u = U(SIZE).img(0, frame).i(288, *area).f(384, *look); long = max(w, h); f = [max(1, round(8 * n / long)) for n in (w, h)]; u.i(336, 0, 0, *f)
        t = s.g.tex(7 * blocks[0], blocks[1], fmt='rgba32float'); s.run('measure', u, [frame, t], blocks, 'rgba32float'); m = s.g.tex(8, 49, fmt='rgba32float'); s.run('gather', u, [t, m], (1, 7), 'rgba32float'); return m, f
    def deblur(s, frames, present, method=1, strength=1., sens=.5, gamma=2.2, taus=(4., 2., 1., .5), info=None, lam=2., how=1):
        """frames: list of 9 textures or None (0: this one)"""
        g = s.g; own = frames[0]; W, H = own.size[:2]; area = (0, 0, W, H); look = (gamma, strength, sens, 1.); short = min(W, H)
        ms = [None] * 9
        for k in range(9):
            if frames[k] is not None: ms[k], f = s.measure(frames[k], area, look)
        base = max(1, round(short / 270)); coarse = 2 * base; fine = base if method == 2 else coarse; per = 16 * base // fine; cg = [-(-n // coarse) for n in (W, H)]; fg = [-(-n // fine) for n in (W, H)]; fl = [-(-n // 8) for n in cg]
        u = U(SIZE)
        for k in range(9):
            if frames[k] is not None: u.img(32 * k, frames[k])
        u.i(288, *area).i(304, 0, 0, W, H).i(320, *cg, *fg).i(336, *fl, *f).i(352, coarse, fine, per, 0).u(368, sum(1 << k for k in range(1, 9) if frames[k] is not None), 0, how, how).f(384, *look)
        st = g.dev.create_buffer(size=16 * (66 + 12 * 2 * fl[0] * fl[1]), usage=wgpu.BufferUsage.STORAGE | wgpu.BufferUsage.COPY_SRC); run = lambda e, imgs, n: s.run(e, u, imgs, n, None, st); n8 = lambda q: tuple(-(-i // 8) for i in q); tx = lambda w, h: g.tex(w, h, fmt=s.fmt)
        run('decide', ms, (1, 1)); small = tx(3 * fg[0], fg[1]); run('average', frames + [small], n8((3 * fg[0], fg[1])))
        if fine != coarse: comp = tx(3 * cg[0], cg[1]); run('halve', [small, comp], n8((3 * cg[0], cg[1])))
        else: comp = small
        gate = tx(*n8(fg)); run('gate', [gate], n8(gate.size[:2])); trusts = []; dbg = {}
        for src in (0, 1):
            u.u(372, src); pr = tx(*fg); run('pair', [small, pr], n8(fg)); field, _ = s.flow.between(pr, (0, 0), fine, wanted=gate, wanted_texel=8 * fine, shift=1); conf = tx(*fg); run('agree', [pr, field, conf], n8(fg))
            cells = (coarse / fine) ** 2
            for closer in (0, 1):
                u.i(364, closer)
                for t in (0.,) + taus:
                    # (the first closer fit takes all vectors, as the first wide one does)
                    u.f(400, 1. if closer else 4., lam * cells, t * coarse, 0.); run('sum', [field, conf], fl); run('solve', [], n8(fl))
            br = tx(2 * cg[0], cg[1]); run('bring', [comp, br], n8(cg)); run('lows', [br], fl); run('even', [], n8(fl)); jd = tx(*cg); run('judge', [br, jd], n8(cg)); trusts.append(jd); dbg[src] = (pr, field, conf, br, jd)
        fits = tx(*cg); run('soften', trusts + [fits], n8(cg))
        for src in (0, 1): u.u(372, src); run('lights', [comp, fits], fl); run('gains', [], n8(fl))
        o = tx(W, H); run('mend', frames + [fits, o], n8((W, H))); g.flush()
        if info is not None:
            b = g.dev.queue.read_buffer(st); a = np.frombuffer(b, np.float32).reshape(-1, 4); info.update(state=a.copy(), fits=g.read(fits), dbg=dbg, ms=ms, small=small, comp=comp, gate=gate, fields=f, fl=fl, cg=cg, fg=fg, fine=fine, coarse=coarse)
        return g.read(o)
    def clip(s, frames, k, sides=(1, 1), reach=2, **kw):
        """frames: numpy pictures; repairs number k with up to `reach` on each side"""
        t = [None] * 9; up = lambda a: s.g.tex(a.shape[1], a.shape[0], a, s.fmt); t[0] = up(frames[k])
        for d in range(1, reach + 1):
            if sides[0] and k - d >= 0: t[2 * d - 1] = up(frames[k - d])
            if sides[1] and k + d < len(frames): t[2 * d] = up(frames[k + d])
        return s.deblur(t, None, **kw)
def score(I, o, S):
    a = np.abs(I - S).mean(-1); b = np.abs(o - S).mean(-1); d = b - a; return 1e3 * np.maximum(d, 0).mean(), 1e3 * np.maximum(-d, 0).mean(), np.sqrt(((o - S) ** 2).mean())
def table(lab, rows, data):
    print('%-14s' % '', ' '.join('%13s' % d[0] for d in data))
    for tag, kw in rows:
        r = []
        for n, fr, sh in data: o = np.clip(lab.clip(fr, 2, reach=1, **kw)[..., :3], 0, 1); r.append(score(fr[2], o, sh[2]))
        print('%-14s' % tag, ' '.join('%.4f %.1f/%2.0f' % (x[2], x[0], x[1]) for x in r), flush=True)
if __name__ == '__main__':
    from v3 import have3
    lab = Lab(); data = have3(); i = {}; t = time.time(); o = lab.clip(data[0][1], 2, reach=1, info=i); print('ran', time.time() - t); print(i['state'][:2]); print(score(data[0][1][2], o[..., :3], data[0][2][2]))
