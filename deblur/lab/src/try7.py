import sys; sys.path.insert(0, '/home/user/tmp/deblur/lab/src')
from dla import *; from try4 import flows, g, fl, O; from try6 import truth, err
cases = (('big', dict(jolts={2: (30, 12, .01)})), ('mid', dict(jolts={2: (14, -9, .0)})), ('small', dict(jolts={2: (6, 3, .002)})), ('roll', dict(jolts={2: (10, 5, .05)})),
         ('soft', dict(kind='soft', jolts={2: (24, 10, .01)}, noise=.02)), ('huge', dict(jolts={2: (60, -30, .02)})), ('flick', dict(jolts={2: (14, -9, .0)}, gain=lambda k: 1 if k == 2 else .75)))
def own(l): return (l - l.mean()) / max(l.std(), .02) * .2 + .5
if __name__ == '__main__':
    texel = 4
    for name, kw in cases:
        c = Clip(n=5, bend=0., **kw); W, H = c.W, c.H; F0 = truth(c, 2, 1)
        I, N = L(c.frames[2]), L(c.frames[1]); print(name, 'smeared %.2f' % psnr(c.frames[2], c.sharp[2], 48)); v, u = np.mgrid[0:H, 0:W] + .5
        for how in ('own', 'same', 'local'):
            if how == 'own': a, b = red(own(I), texel), red(own(N), texel)
            elif how == 'same': k = .2 / I.std(); a, b = red((I - I.mean()) * k + .5, texel), red((N - I.mean()) * k + .5, texel)
            else:
                a, b = red(own(I), texel), red(own(N), texel); s = 12.; a, b = (x - gblur0(x, s) + .5 for x in (a, b))
            ab, ba, size = flows(a, b, texel, W, H); agree, tr, lo = confidence(a, ab, ba); T = 32 // texel; res = []
            def show(tag, t):
                F = t.eval(u / texel, v / texel) * texel; w1, ok = warp(c.frames[1], F.astype(np.float32)); res.append('%s %.2f px %.2f' % (tag, err(F, F0), psnr(w1, c.sharp[2], 48)))
            old = Tiles(size, T); conf = agree * np.minimum(tr / 4e-4, 1)
            for tau in (None, 4., 2., 1., .5): old.fit(ab, conf, 4., tau)
            show('plain', old); t = from_flow(size, T, a, ab, agree, 4.); show('tensor', t)
            a2, b2 = red(a, 2), red(b, 2); s2 = (a2.shape[1], a2.shape[0]); t2 = Tiles(s2, T // 2); t2.m = t.m[:t2.n[1], :t2.n[0]] / 2; t2 = direct(s2, T // 2, a2, b2, t2, 4., 4)
            q = Tiles(size, T); q.m = np.pad(t2.m, ((0, t.n[1] - t2.n[1]), (0, t.n[0] - t2.n[0]), (0, 0)), mode='edge') * 2; show('direct/2', q); q = direct(size, T, a, b, q, 4., 4); show('direct', q)
            print('  %-6s' % how, ' | '.join(res))
