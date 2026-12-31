import sys; sys.path.insert(0, '/home/user/tmp/deblur/lab/src')
from proto import *
g = Gpu(); fl = Flow(g); O = '/home/user/tmp/deblur/lab/out/'
def norm(l): return (l - l.mean()) / max(l.std(), .02) * .2 + .5
def flows(a, b, texel, W, H, **kw):
    p = np.stack([a, b, 0 * a, 0 * a + 1], -1)
    f, size = fl.between(g.tex(p.shape[1], p.shape[0], p), (0, 0, W, H), float(texel), **kw); q = unpack(g.read(f)) / texel
    return q[:, :size[0]], q[:, size[0]:], size
def centroid(c, k): return None
if __name__ == '__main__':
    for name, kw in (('big', dict(jolts={2: (30, 12, .01)})), ('mid', dict(jolts={2: (14, -9, .0)})), ('small', dict(jolts={2: (6, 3, .002)})), ('roll', dict(jolts={2: (10, 5, .05)})), ('soft', dict(kind='soft', jolts={2: (24, 10, .01)}, noise=.02))):
        c = Clip(n=5, bend=0., **kw); W, H = c.W, c.H
        I, N = norm(L(c.frames[2])), norm(L(c.frames[1]))
        print(name, 'smeared %.2f' % psnr(c.frames[2], c.sharp[2], 48))
        for texel in (4, 2):
            a, b = red(I, texel), red(N, texel); ab, ba, size = flows(a, b, texel, W, H)
            agree, tr, lo = confidence(a, ab, ba)
            v, u = np.mgrid[0:H, 0:W] + .5
            for wn, conf in (('trace', agree * np.minimum(tr / 4e-4, 1)), ('low', agree * np.minimum(lo / 4e-5, 1))):
                T = 32 // texel; big = Tiles(size, T)
                for tau in (None, 4., 2., 1., .5): big.fit(ab, conf, 4., tau)
                s1 = Tiles(size, T); s1.m = big.m.copy()
                for tau in (1., .5, .5): s1.fit(ab, conf, 1.5, tau, prior=big, lam=16.)
                r = []
                for t in (big, s1):
                    F = t.eval(u / texel, v / texel).astype(np.float32) * texel; w1, ok = warp(c.frames[1], F); r.append(psnr(w1, c.sharp[2], 48))
                print('  texel', texel, wn, 'wide %.2f  narrow %.2f' % tuple(r))
            save(O + 'p4_%s_%d.png' % (name, texel), w1)
