import sys, time; sys.path.insert(0, '/home/user/tmp/deblur/lab/src')
from scene import *; from gpu import *; from warp import *
O = '/home/user/tmp/deblur/lab/out/'
g = Gpu(); fl = Flow(g)
L = lambda a: a @ np.array([.299, .587, .114], np.float32)
def red(x, n):
    h, w = x.shape[0] // n * n, x.shape[1] // n * n
    return x[:h, :w].reshape(h // n, n, w // n, n).mean((1, 3))
def smear(l, m, taps=25):
    H, W = l.shape; v, u = np.mgrid[0:H, 0:W].astype(np.float32); s = 0
    for e in np.linspace(-.5, .5, taps):
        s = s + sample(l[..., None], u + m[0] * e, v + m[1] * e)[..., 0]
    return s / taps
for name, j in (('big', (30, 12, .01)), ('mid', (14, -9, .0)), ('small', (6, 3, .002))):
    c = Clip(n=5, jolts={2: j}); W, H = c.W, c.H
    I, N = L(c.frames[2]), L(c.frames[1])
    print(name, 'smeared vs sharp %.2f' % psnr(c.frames[2], c.sharp[2]))
    for err in (1., .7, 1.3, 0.):
        Nb = smear(N, (j[0] * err, j[1] * err))
        for texel in (8, 4, 2):
            a, b = red(I, texel), red(Nb, texel)
            p = np.stack([a, b, 0 * a, 0 * a + 1], -1)
            f, size = fl.between(g.tex(p.shape[1], p.shape[0], p), (0, 0, W, H), float(texel)); a = unpack(g.read(f))
            w1, ok = warp(c.frames[1], up(a[:, :size[0]], size, texel, W, H))
            d = np.abs(w1 - c.sharp[2]).mean(-1)
            print('smear x%.1f' % err, 'texel', texel, 'warped %.2f' % psnr(w1, c.sharp[2], 48), 'median abs %.4f' % np.median(d[48:-48, 48:-48]))
            if texel == 4: save(O + 'm_%s_%.1f.png' % (name, err), w1)
