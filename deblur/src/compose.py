import sys; sys.path.insert(0, "/home/user/tmp/deblur/lab/src")
from try12 import *
from smoothf import gblur0
def step(a, b, x): t = np.clip((x - a) / (b - a), 0, 1); return t * t * (3 - 2 * t)
def fields(a, b, texel, W, H, T=8, narrow=1., lam=2.):
    size = (a.shape[1], a.shape[0]); ab, ba, _ = flows(a, b, texel, W, H, shift=1); agree, tr, lo = confidence(a, ab, ba); conf = agree * tr ** 2 / (tr ** 2 + 4e-4 ** 2)
    wide = Tiles(size, T); [wide.fit(ab, conf, 4., tau) for tau in (None, 4., 2., 1., .5)]
    t = Tiles(size, T); [t.fit(ab, conf, narrow, tau, prior=wide, lam=lam) for tau in (None, 4., 2., 1., .5)]; return wide, t, conf
def deblur(fr, k, sides, texel=4, T=8, strength=1., info=None, tol=(.02, .25), narrow=1., lam=2.):
    I = fr[k]; H, W = I.shape[:2]; v, u = np.mgrid[0:H, 0:W] + .5
    class C: pass
    c = C(); c.frames = fr; c.W, c.H = W, H; a, size, m, nbs = prepare(c, k, sides, texel); Y, X = np.mgrid[0:size[1], 0:size[0]] + .5; I0 = L(I); s = .2 / max(I0.std(), .02); sm_I = red(I, texel)
    out = I.copy(); left = np.ones((H, W)); log = []
    for nb in sides:
        b0, b = nbs[nb]; wide, t, conf = fields(a, b, texel, W, H, T, narrow, lam); f = t.eval(X, Y); x, y = X - .5 + f[..., 0], Y - .5 + f[..., 1]
        ins = ((x > .5) & (y > .5) & (x < size[0] - 1.5) & (y < size[1] - 1.5)).astype(np.float64)
        sn = red(fr[nb], texel); Wc = bil(sn, x, y); Wb = bil(smear_map(sn, m, 16), x, y)  # colours, sharp and smeared
        wt = gblur0(ins, 8.) + 1e-6; low = lambda q: gblur0(q * ins[..., None], 8.) / wt[..., None]
        d = (sm_I - low(sm_I)) - (Wb - low(Wb)); r = np.sqrt(gblur0((d * d).sum(-1) / 1.5, 1.5)) * s
        hi = Wc - gblur0(Wc, 3.); con = np.sqrt(gblur0((hi * hi).sum(-1) / 1.5, 2.)) * s
        lim = tol[0] + tol[1] * con; tr = (1 - step(lim, 2 * lim, r)) * ins; tr = gblur0(np.minimum(tr, 1), 1.) * ins
        A = gblur(sm_I * tr[..., None], 12.); B = gblur(Wc * tr[..., None], 12.); n = gblur(tr, 12.) + 1e-4; mA, mB = A / n[..., None], B / n[..., None]
        up_ = lambda q: bil(q, u / texel - .5, v / texel - .5)
        F = t.eval(u / texel, v / texel) * texel; w1, ok = warp(fr[nb], F.astype(np.float32)); lA, lB = L(mA.astype(np.float32)), L(mB.astype(np.float32)); gain = np.clip((lA + .02) / (lB + .02), .5, 2.)[..., None]
        new = w1 * up_(gain) + up_(mA - mB * gain); q = up_(tr) * left
        out = out + (q * strength)[..., None] * (new - I); left = left * (1 - up_(tr)); log.append((tr, r, con, w1, new))
    if info is not None: info.update(left=left, log=log, m=m)
    return np.clip(out, 0, 1).astype(np.float32)
if __name__ == '__main__':
    import time
    lst = [(n, Clip(n=4, bend=0., **k)) for n, k in cases] + [('move', moving.clip(n=4)), ('noisy', Clip(n=4, bend=0., jolts={2: (24, 10, .01)}, noise=.05))]
    for name, c in lst:
        i = {}; o = deblur(c.frames, 2, [1, 3], info=i); gone = 1 - i['left']; e = lambda a: np.sqrt(np.mean((a - c.sharp[2]) ** 2))
        print('%-6s smeared %.2f -> %.2f dB, error %.4f -> %.4f (x%.2f), taken %.2f, mean %.4f -> %.4f' % (name, psnr(c.frames[2], c.sharp[2], 0), psnr(o, c.sharp[2], 0), e(c.frames[2]), e(o), e(c.frames[2]) / e(o), gone.mean(), c.frames[2].mean(), o.mean()))
        g3 = lambda q: np.repeat(np.clip(q, 0, 1)[..., None], 3, 2); save(O + 'x_%s.png' % name, np.concatenate([np.concatenate([c.frames[2], o], 1), np.concatenate([c.sharp[2], g3(gone)], 1)], 0))
