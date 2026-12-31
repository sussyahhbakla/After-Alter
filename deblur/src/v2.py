"""Second version of the chain: smears in light, compares encoded values."""
import sys; sys.path.insert(0, "/home/user/tmp/deblur/lab/src")
from try12 import *
from smoothf import gblur0
def step(a, b, x): t = np.clip((x - a) / (b - a), 0, 1); return t * t * (3 - 2 * t)
enc = lambda l: np.clip(l, 0, None) ** (1 / 2.2)
def small(x, texel): return red(lin(x), texel)
def expo(Ia, Na, dead=.1):
    """gain and shift between two encoded lumas, from tile means"""
    return exposure(Ia, Na, dead=dead)
def prepare2(fr, k, sides, texel, grid=(8, 5), M=None):
    A = small(fr[k], texel); a = L(enc(A).astype(np.float32)); mean, s = a.mean(), .2 / max(a.std(), .02); size = (a.shape[1], a.shape[0])
    if M is None: M, r = tensor_field({i: L(fr[i]) for i in [k] + sides}, k, sides, grid)
    m = field_at(M, size) / texel; out = {}
    for nb in sides:
        S = small(fr[nb], texel); B = enc(smear_map(S, m, 16)).astype(np.float32); g, o = expo(a, L(enc(S).astype(np.float32))); out[nb] = (S, B, (L(B) * g + o - mean) * s + .5)
    return A, (a - mean) * s + .5, size, m, s, out
def fineness(m, texel, r0=5., r1=7.):
    """how far the flow is refined: >.5 all levels, >.25 all but the finest; m: smear in texels"""
    l = np.hypot(m[..., 0], m[..., 1]); return np.where(l < r0, 1., np.where(l < 2 * r1, .4, 0.))
def fields2(a, b, texel, W, H, T=8, narrow=1., lam=2., tol=.5, shift=1, m=None, r0=5., r1=7.):
    size = (a.shape[1], a.shape[0]); kw = {}
    if m is not None:
        q = 8; w = fineness(m, texel, r0, r1)[q // 2::q, q // 2::q]; kw = dict(wanted=g.tex(w.shape[1], w.shape[0], np.repeat(w[..., None], 4, 2)), wanted_texel=q * texel)
    ab, ba, _ = flows(a, b, texel, W, H, shift=shift, **kw); agree, tr, lo = confidence(a, ab, ba, tol); conf = agree * tr ** 2 / (tr ** 2 + 4e-4 ** 2)
    wide = Tiles(size, T); [wide.fit(ab, conf, 4., tau) for tau in (None, 4., 2., 1., .5)]
    t = Tiles(size, T); [t.fit(ab, conf, narrow, tau, prior=wide, lam=lam) for tau in (None, 4., 2., 1., .5)]; return wide, t, conf
def deblur2(fr, k, sides, texel=4, T=8, strength=1., info=None, tol=(.02, .25), narrow=1., lam=2., M=None, wide_only=False, tau2=2., gate=True, r0=5., r1=7.):
    I = fr[k]; H, W = I.shape[:2]; v, u = np.mgrid[0:H, 0:W] + .5
    A, a, size, m, s, nbs = prepare2(fr, k, sides, texel, M=M); Y, X = np.mgrid[0:size[1], 0:size[0]] + .5; Ae = enc(A)
    out = I.copy(); left = np.ones((H, W)); log = []
    for nb in sides:
        S, B, b = nbs[nb]; wide, t, conf = fields2(a, b, texel, W, H, T, narrow, lam, m=m if gate else None, r0=r0, r1=r1); t = wide if wide_only else t; f = t.eval(X, Y); x, y = X - .5 + f[..., 0], Y - .5 + f[..., 1]
        ins = ((x > .5) & (y > .5) & (x < size[0] - 1.5) & (y < size[1] - 1.5)).astype(np.float64)
        Wc = enc(bil(S, x, y)); Wb = bil(B, x, y); wt = gblur0(ins, 8.) + 1e-6; low = lambda q: gblur0(q * ins[..., None], 8.) / wt[..., None]
        d = (Ae - low(Ae)) - (Wb - low(Wb)); r = np.sqrt(gblur0((d * d).sum(-1) / 1.5, 1.5)) * s
        hi = Wc - gblur0(Wc, 3.); con = np.sqrt(gblur0((hi * hi).sum(-1) / 1.5, 2.)) * s
        lim = tol[0] + tol[1] * con; tr = (1 - step(lim, tau2 * lim, r)) * ins; tr = gblur0(tr, 1.) * ins
        Wl = bil(S, x, y); n = gblur(tr, 12.) + 1e-3; mA = gblur(A * tr[..., None], 12.) / n[..., None]; mB = gblur(Wl * tr[..., None], 12.) / n[..., None]
        up_ = lambda q: bil(q, u / texel - .5, v / texel - .5)
        F = t.eval(u / texel, v / texel) * texel; w1, ok = warp(fr[nb], F.astype(np.float32)); gain = np.clip((mA + .004) / (mB + .004), .25, 4.) ** (1 / 2.2)
        new = w1 * up_(gain); q = up_(tr) * left
        out = out + (q * strength)[..., None] * (new - I); left = left * (1 - up_(tr)); log.append((tr, r, con, w1, new, t, conf))
    if info is not None: info.update(left=left, log=log, m=m)
    return np.clip(out, 0, 1).astype(np.float32)
def clips(n=4):
    return [(n_, Clip(n=n, bend=0., **k)) for n_, k in cases] + [('move', moving.clip(n=n)), ('noisy', Clip(n=n, bend=0., jolts={2: (24, 10, .01)}, noise=.05))]
def report(name, c, o, i, k=2):
    gone = 1 - i['left']; e = lambda a, w=1: float(np.sqrt((((a - c.sharp[k]) ** 2).mean(-1) * w).sum() / (np.sum(w * np.ones(a.shape[:2])))))
    q = gone; print('%-6s error %.4f -> %.4f (x%.2f), where taken %.4f -> %.4f (x%.2f), taken %.3f, mean of the output less the true one %+.4f (smeared %+.4f)' % (name, e(c.frames[k]), e(o), e(c.frames[k]) / e(o), e(c.frames[k], q), e(o, q), e(c.frames[k], q) / e(o, q), gone.mean(), o.mean() - c.sharp[k].mean(), c.frames[k].mean() - c.sharp[k].mean()))
    g3 = lambda q: np.repeat(np.clip(q, 0, 1)[..., None], 3, 2); save(O + 'v2_%s.png' % name, np.concatenate([np.concatenate([c.frames[k], o], 1), np.concatenate([c.sharp[k], g3(gone)], 1)], 0))
if __name__ == '__main__':
    for name, c in clips(): i = {}; o = deblur2(c.frames, 2, [1, 3], info=i); report(name, c, o, i)
