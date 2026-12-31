import sys; sys.path.insert(0, '/home/user/tmp/deblur/lab/src')
from proto import *; from try4 import norm, flows, g, fl, O
def true_flow(c, k, nb, path, jolt):
    pass
for name, kw in (('big', dict(jolts={2: (30, 12, .01)})), ('soft', dict(kind='soft', jolts={2: (24, 10, .01)}, noise=.02))):
    c = Clip(n=5, bend=0., **kw); W, H = c.W, c.H
    I, N = norm(L(c.frames[2])), norm(L(c.frames[1])); S = norm(L(c.sharp[2]))
    texel = 4; v, u = np.mgrid[0:H, 0:W] + .5; T = 32 // texel
    def field(I):
        a, b = red(I, texel), red(N, texel); ab, ba, size = flows(a, b, texel, W, H)
        agree, tr, lo = confidence(a, ab, ba); conf = agree * np.minimum(tr / 4e-4, 1); big = Tiles(size, T)
        for tau in (None, 4., 2., 1., .5): big.fit(ab, conf, 4., tau)
        return big.eval(u / texel, v / texel).astype(np.float32) * texel, conf, ab * texel
    F, conf, raw = field(I); F0, _, raw0 = field(S)
    w1, ok = warp(c.frames[1], F); w0, ok = warp(c.frames[1], F0)
    print(name, 'by smeared %.2f by sharp %.2f' % (psnr(w1, c.sharp[2], 48), psnr(w0, c.sharp[2], 48)), 'field error px: mean', (F - F0)[48:-48, 48:-48].mean((0, 1)), 'rms', np.sqrt(((F - F0)[48:-48, 48:-48] ** 2).sum(-1).mean()))
    e = np.sqrt(((F - F0) ** 2).sum(-1)); 
    for y in range(40, H, 100): print('   ', ' '.join('%.1f(%+.1f,%+.1f)' % (e[y, x], F[y, x, 0] - F0[y, x, 0], F[y, x, 1] - F0[y, x, 1]) for x in range(40, W, 130)))
    save(O + 'd5_%s.png' % name, np.concatenate([w1, np.clip(np.abs(w1 - c.sharp[2]) * 4, 0, 1), np.repeat(np.kron(conf, np.ones((texel, texel)))[..., None], 3, 2)], 0))
