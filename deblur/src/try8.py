import sys; sys.path.insert(0, '/home/user/tmp/deblur/lab/src')
from dla import *; from try4 import flows, g, fl, O; from try6 import truth, err; from try7 import cases
texel = 4
for name, kw in cases[:6]:
    c = Clip(n=5, bend=0., **kw); W, H = c.W, c.H; F0 = truth(c, 2, 1)
    I, N = L(c.frames[2]), L(c.frames[1]); print(name, 'smeared %.2f' % psnr(c.frames[2], c.sharp[2], 48)); v, u = np.mgrid[0:H, 0:W] + .5
    k = .2 / I.std(); a, b = red((I - I.mean()) * k + .5, texel), red((N - I.mean()) * k + .5, texel)
    ab, ba, size = flows(a, b, texel, W, H); agree, tr, lo = confidence(a, ab, ba); T = 32 // texel; res = []
    def show(tag, t):
        F = t.eval(u / texel, v / texel) * texel; w1, ok = warp(c.frames[1], F.astype(np.float32)); res.append('%s %.2f px %.2f' % (tag, err(F, F0), psnr(w1, c.sharp[2], 48)))
    old = Tiles(size, T); conf = agree * np.minimum(tr / 4e-4, 1)
    for tau in (None, 4., 2., 1., .5): old.fit(ab, conf, 4., tau)
    show('plain', old)
    for sat in (1e-4, 4e-4, 2e-3):
        t = from_flow(size, T, a, ab, agree, 4., sat=sat, lam=1e-2); show('tensor sat %g' % sat, t)
        q = direct(size, T, a, b, t, 4., 6, sat=sat, lam=1e-2, k=.05); show('+direct', q)
    print('   ', ' | '.join(res))
