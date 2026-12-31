import sys; sys.path.insert(0, '/home/user/tmp/deblur/lab/src')
from dla import *; from try4 import flows, g, fl, O; from try6 import truth, err; from try7 import cases
from try2s import smear
def fit(size, T, f, a, ab, ba, sigma=4., m=None, taus=(None, 4., 2., 1., .5)):
    agree, tr, lo = confidence(a, ab, ba); conf = agree * np.minimum(tr / 4e-4, 1); t = Tiles(size, T)
    if m is not None: t.m = m
    for tau in taus: t.fit(f, conf, sigma, tau)
    return t
def smear_field(l, M, taps=25):
    H, W = l.shape; v, u = np.mgrid[0:H, 0:W].astype(np.float32); s = 0
    for e in np.linspace(-.5, .5, taps): s = s + bil(l, u + M[..., 0] * e, v + M[..., 1] * e)
    return s / taps
def true_smear(c, k):
    a, b = c.pose(k, -.5, k), c.pose(k, .5, k); H, W = c.H, c.W; v, u = np.mgrid[0:H, 0:W] + .5; u -= W / 2; v -= H / 2; r = []
    for x, y, an, z in (a, b): s, q = math.sin(an), math.cos(an); r.append(np.stack([x + (q * u - s * v) / z, y + (s * u + q * v) / z], -1))
    return (r[1] - r[0]).astype(np.float32)
if __name__ == '__main__':
    for texel in (4, 2):
        print('texel', texel)
        for name, kw in cases[:6]:
            c = Clip(n=5, bend=0., **kw); W, H = c.W, c.H; F0 = truth(c, 2, 1); I, N = L(c.frames[2]), L(c.frames[1]); v, u = np.mgrid[0:H, 0:W] + .5
            k = .2 / I.std(); I, N = (I - I.mean()) * k + .5, (N - I.mean()) * k + .5; res = []
            def show(tag, F):
                w1, ok = warp(c.frames[1], F.astype(np.float32)); res.append('%s %.2f px %.2f' % (tag, err(F, F0), psnr(w1, c.sharp[2], 48)))
            a, b = red(I, texel), red(N, texel); ab, ba, size = flows(a, b, texel, W, H); T = 32 // texel
            t = fit(size, T, ab, a, ab, ba); F = t.eval(u / texel, v / texel) * texel; show('first', F); M = true_smear(c, 2)
            for how in ('', 'matched'):
                F1 = F
                for it in range(2):
                    X, Y = u - .5 + F1[..., 0], v - .5 + F1[..., 1]; Nw = bil(N, X, Y)
                    if how: Nw = smear_field(Nw, M)
                    b2 = red(Nw, texel); ab, ba, _ = flows(a, b2, texel, W, H); Y0, X0 = np.mgrid[0:size[1], 0:size[0]] + .5
                    tot = ab + bil(red(F1, texel), X0 - .5 + ab[..., 0], Y0 - .5 + ab[..., 1]) / texel
                    t2 = fit(size, T, tot, a, ab, ba, 4.); F1 = t2.eval(u / texel, v / texel) * texel; show('again %s %d' % (how, it), F1)
            print('  %-6s' % name, ' | '.join(res))
