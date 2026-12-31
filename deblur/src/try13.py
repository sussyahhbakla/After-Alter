import sys; sys.path.insert(0, "/home/user/tmp/deblur/lab/src")
from try12 import *
from smoothf import gblur0
def fields(a, b, texel, W, H, T=8):
    size = (a.shape[1], a.shape[0]); ab, ba, _ = flows(a, b, texel, W, H, shift=1); agree, tr, lo = confidence(a, ab, ba); conf = agree * tr ** 2 / (tr ** 2 + 4e-4 ** 2)
    Y, X = np.mgrid[0:size[1], 0:size[0]] + .5
    wide = Tiles(size, T); [wide.fit(ab, conf, 4., tau) for tau in (None, 4., 2., 1., .5)]
    out = [('wide', wide)]
    for s, lam in ((2., 4.), (1., 2.)):
        t = Tiles(size, T); t.m = wide.m.copy()
        # start from what the vectors around say, not from the wide fit: a figure of its own has its own motion
        [t.fit(ab, conf, s, tau, prior=wide, lam=lam) for tau in (None, 4., 2., 1., .5)]; out.append(('s%g' % s, t))
    med = ab; w = conf + 1e-3; raw = gblur(w[..., None] * ab, 1.5) / gblur(w, 1.5)[..., None]; out.append(('raw', raw))
    return out, conf, ab
def ev(t, X, Y): return t.eval(X, Y) if isinstance(t, Tiles) else bil(t, X - .5, Y - .5)
if __name__ == '__main__':
    c = moving.clip(n=4); W, H = c.W, c.H; texel = 4; v, u = np.mgrid[0:H, 0:W] + .5; a, size, m, nbs = prepare(c, 2, [1, 3], texel); Y, X = np.mgrid[0:size[1], 0:size[0]] + .5
    fig = (slice(260, 520), slice(400, 560)); bgr = (slice(40, 500), slice(48, 270)); panel = []
    for nb in (1, 3):
        b0, b = nbs[nb]; F, conf, ab = fields(a, b, texel, W, H); row = []; res = []
        for tag, t in F:
            f = ev(t, X, Y); x, y = X - .5 + f[..., 0], Y - .5 + f[..., 1]; w = bil(b, x, y); d = a - w; d = d - gblur0(d, 8.) ; r = np.sqrt(gblur0(d * d, 1.5)); res.append(r)
            Fp = ev(t, u / texel, v / texel) * texel; w1, ok = warp(c.frames[nb], Fp.astype(np.float32)); row.append(w1)
            q = lambda s: -20 * math.log10(np.sqrt(np.mean((w1[s] - c.sharp[2][s]) ** 2)))
            print(nb, tag, 'all %.2f figure %.2f left %.2f' % (psnr(w1, c.sharp[2], 48), q(fig), q(bgr)))
        R = np.stack([gblur0(r, 1.) for r in res], -1); j = R.argmin(-1); best = np.choose(np.kron(j, np.ones((texel, texel), int))[..., None], row); print(nb, 'best of all %.2f' % psnr(best, c.sharp[2], 48), np.bincount(j.ravel()) / j.size)
        vis = lambda r: np.repeat(np.kron(np.clip(r * 8, 0, 1), np.ones((texel, texel)))[..., None], 3, 2)
        panel.append(np.concatenate([np.concatenate([best, vis(R.min(-1))], 1), np.concatenate([row[2], vis(res[2])], 1)], 0))
    save(O + 'c13_1.png', panel[0]); save(O + 'c13_3.png', panel[1])
