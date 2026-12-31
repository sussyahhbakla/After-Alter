import sys; sys.path.insert(0, '/home/user/tmp/deblur/lab/src')
from dla import *; from try4 import norm, flows, g, fl, O
def err(F, F0): return np.sqrt(((F - F0)[48:-48, 48:-48] ** 2).sum(-1).mean())
def truth(c, k, nb):
    """the true motion: where a point of frame k is in frame nb (no jolt in nb)"""
    H, W = c.H, c.W; v, u = np.mgrid[0:H, 0:W].astype(np.float64); u += .5 - W / 2; v += .5 - H / 2
    x, y, a, z = c.pose(k, 0., k); s, q = math.sin(a), math.cos(a); X = x + (q * u - s * v) / z; Y = y + (s * u + q * v) / z
    x, y, a, z = c.pose(nb, 0., nb); s, q = math.sin(a), math.cos(a); X -= x; Y -= y
    U = (q * X + s * Y) * z; V = (-s * X + q * Y) * z; return np.stack([U - u, V - v], -1)
if __name__ == '__main__':
    for name, kw in (('big', dict(jolts={2: (30, 12, .01)})), ('mid', dict(jolts={2: (14, -9, .0)})), ('small', dict(jolts={2: (6, 3, .002)})), ('roll', dict(jolts={2: (10, 5, .05)})),
                     ('soft', dict(kind='soft', jolts={2: (24, 10, .01)}, noise=.02)), ('huge', dict(jolts={2: (60, -30, .02)}))):
        c = Clip(n=5, bend=0., **kw); W, H = c.W, c.H; F0 = truth(c, 2, 1); w0, _ = warp(c.frames[1], F0.astype(np.float32))
        I, N = norm(L(c.frames[2])), norm(L(c.frames[1])); print(name, 'smeared %.2f, by the true motion %.2f' % (psnr(c.frames[2], c.sharp[2], 48), psnr(w0, c.sharp[2], 48)))
        v, u = np.mgrid[0:H, 0:W] + .5
        for texel in (4,):
            a, b = red(I, texel), red(N, texel); ab, ba, size = flows(a, b, texel, W, H); agree, tr, lo = confidence(a, ab, ba); T = 32 // texel
            res = []
            def show(tag, t):
                F = t.eval(u / texel, v / texel) * texel; w1, ok = warp(c.frames[1], F.astype(np.float32)); res.append('%s %.2f px %.2f dB' % (tag, err(F, F0), psnr(w1, c.sharp[2], 48))); return w1
            old = Tiles(size, T); conf = agree * np.minimum(tr / 4e-4, 1)
            for tau in (None, 4., 2., 1., .5): old.fit(ab, conf, 4., tau)
            show('plain', old)
            t = from_flow(size, T, a, ab, agree, 4.); show('tensor', t)
            a2, b2 = red(a, 2), red(b, 2); s2 = (a2.shape[1], a2.shape[0]); t2 = Tiles(s2, T // 2); t2.m = t.m / 2
            if t2.n != t.n: t2.m = t2.m[:t2.n[1], :t2.n[0]]
            t2 = direct(s2, T // 2, a2, b2, t2, 4., 4)
            q = Tiles(size, T); q.m = np.pad(t2.m, ((0, t.n[1] - t2.n[1]), (0, t.n[0] - t2.n[0]), (0, 0)), mode='edge') * 2; show('direct/2', q)
            q = direct(size, T, a, b, q, 4., 4); w1 = show('direct', q)
            print('  texel', texel, ' | '.join(res)); save(O + 'p6_%s.png' % name, w1)
