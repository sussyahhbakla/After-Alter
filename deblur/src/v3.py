"""Third version: the flow's grid apart from the grid of the trust test."""
import sys; sys.path.insert(0, "/home/user/tmp/deblur/lab/src")
from v2 import *; import v2, tune, pickle, os
P3 = '/home/user/tmp/deblur/lab/clips3.pkl'
def have3():
    if not os.path.exists(P3):
        d = tune.have(); d += [(n, c.frames, c.sharp) for n, c in (('3px', Clip(n=4, bend=0., jolts={2: (3, 1, 0)})), ('1.6px', Clip(n=4, bend=0., jolts={2: (1.5, .5, 0)})), ('tight', moving.clip(jolt=(12, -7, .0), n=4)))]; pickle.dump(d, open(P3, 'wb'))
    return pickle.load(open(P3, 'rb'))
def analyse(fr, k, sides, texel, M, r0, r1, T, narrow, lam, gate, taus, prior_sigma):
    H, W = fr[k].shape[:2]; A, a, size, m, s, nbs = prepare2(fr, k, sides, texel, M=M); out = {}
    for nb in sides:
        S, B, b = nbs[nb]; kw = {}
        if gate: q = 8; w = fineness(m, texel, r0, r1)[q // 2::q, q // 2::q]; kw = dict(wanted=g.tex(w.shape[1], w.shape[0], np.repeat(w[..., None], 4, 2)), wanted_texel=q * texel)
        ab, ba, _ = flows(a, b, texel, W, H, shift=1, **kw); agree, tr, lo = confidence(a, ab, ba, .5); conf = agree * tr ** 2 / (tr ** 2 + 4e-4 ** 2); wide = Tiles(size, T); [wide.fit(ab, conf, prior_sigma, tau) for tau in (None,) + taus]
        t = Tiles(size, T); [t.fit(ab, conf, narrow, tau, prior=wide, lam=lam) for tau in (None,) + taus]; out[nb] = t
    return out
def deblur4(fr, k, sides, ft=4, tile=32, tt=4, strength=1., tol=(.02, .25), tau2=2., narrow=1., lam=2., M=None, r0=5., r1=7., gate=True, info=None, taus=(4., 2., 1., .5), ps=4.):
    I = fr[k]; H, W = I.shape[:2]; v, u = np.mgrid[0:H, 0:W] + .5
    if M is None: M, _ = tensor_field({i: L(fr[i]) for i in [k] + sides}, k, sides, (8, 5))
    # the vectors' weights are counted in texels: as many for the same area
    ts = analyse(fr, k, sides, ft, M, r0, r1, tile // ft, narrow, lam * (4 / ft) ** 2, gate, tuple(x * 4 / ft for x in taus) if ft < 4 else taus, ps)
    A, a, size, m, s, nbs = prepare2(fr, k, sides, tt, M=M); Y, X = np.mgrid[0:size[1], 0:size[0]] + .5; Ae = enc(A); out = I.copy(); left = np.ones((H, W)); log = []
    for nb in sides:
        S, B, b = nbs[nb]; t = ts[nb]; f = t.eval(X * tt / ft, Y * tt / ft) * ft / tt; x, y = X - .5 + f[..., 0], Y - .5 + f[..., 1]; ins = ((x > .5) & (y > .5) & (x < size[0] - 1.5) & (y < size[1] - 1.5)).astype(np.float64)
        Wl = bil(S, x, y); Wc = enc(Wl); d = Ae - bil(B, x, y); wt = gblur0(ins, 8.) + 1e-6; d = d - gblur0(d * ins[..., None], 8.) / wt[..., None]; r = np.sqrt(gblur0((d * d).sum(-1) / 1.5, 1.5)) * s
        hi = Wc - gblur0(Wc, 3.); con = np.sqrt(gblur0((hi * hi).sum(-1) / 1.5, 2.)) * s; lim = tol[0] + tol[1] * con; tr = (1 - step(lim, tau2 * lim, r)) * ins; tr = gblur0(tr, 1.) * ins
        n = gblur(tr, 12.) + 1e-3; mA = gblur(A * tr[..., None], 12.) / n[..., None]; mB = gblur(Wl * tr[..., None], 12.) / n[..., None]; up_ = lambda q: bil(q, u / tt - .5, v / tt - .5)
        F = t.eval(u / ft, v / ft) * ft; w1, ok = warp(fr[nb], F.astype(np.float32)); gain = np.clip((mA + .004) / (mB + .004), .25, 4.) ** (1 / 2.2); new = w1 * up_(gain); q = up_(tr) * left
        out = out + (q * strength)[..., None] * (new - I); left = left * (1 - up_(tr)); log.append((tr, r, con, w1, new, t))
    if info is not None: info.update(left=left, log=log, M=M)
    return np.clip(out, 0, 1).astype(np.float32)
def table(rows, data=None):
    data = data or have3(); print('%-14s' % '', ' '.join('%13s' % d[0] for d in data)); print('%-14s' % 'smeared', ' '.join('%13.4f' % np.sqrt(((d[1][2] - d[2][2]) ** 2).mean()) for d in data))
    for tag, kw in rows:
        r = []
        for n, fr, sh in data: r.append(score(fr[2], deblur4(fr, 2, [1, 3], **kw), sh[2]))
        print('%-14s' % tag, ' '.join('%.4f %.1f/%2.0f' % (x[2], x[0], x[1]) for x in r), flush=True)
from tune import score
if __name__ == '__main__':
    table([('ft4', {}), ('ft3', dict(ft=3, tile=30)), ('ft2', dict(ft=2)), ('ft2 r7,7', dict(ft=2, r0=7.)), ('ft2 r4,5', dict(ft=2, r0=4., r1=5.)), ('ft1', dict(ft=1)), ('ft4 tt3', dict(tt=3)), ('ft2 tt3', dict(ft=2, tt=3)), ('ft2 tt2', dict(ft=2, tt=2))])
