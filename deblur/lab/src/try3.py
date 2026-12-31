import sys, time; sys.path.insert(0, '/home/user/tmp/deblur/lab/src')
from scene import *; from gpu import *; from warp import *; from smoothf import *
O = '/home/user/tmp/deblur/lab/out/'
g = Gpu(); fl = Flow(g)
L = lambda a: a @ np.array([.299, .587, .114], np.float32)
def red(x, n):
    h, w = x.shape[0] // n * n, x.shape[1] // n * n
    return x[:h, :w].reshape(h // n, n, w // n, n).mean((1, 3))
for name, j in (('big', (30, 12, .01)), ('mid', (14, -9, .0)), ('small', (6, 3, .002)), ('roll', (10, 5, .05))):
    c = Clip(n=5, jolts={2: j}); W, H = c.W, c.H
    I, N = L(c.frames[2]), L(c.frames[1])
    print(name, 'smeared vs sharp %.2f' % psnr(c.frames[2], c.sharp[2], 48))
    for texel in (8, 4):
        a, b = red(I, texel), red(N, texel)
        p = np.stack([a, b, 0 * a, 0 * a + 1], -1)
        f, size = fl.between(g.tex(p.shape[1], p.shape[0], p), (0, 0, W, H), float(texel)); q = unpack(g.read(f))
        ab, ba = q[:, :size[0]] / texel, q[:, size[0]:] / texel
        # both ways agree?
        y, x = np.mgrid[0:size[1], 0:size[0]].astype(np.float32)
        back = sample(ba, x + ab[..., 0], y + ab[..., 1]); e = np.sqrt(((ab + back) ** 2).sum(-1))
        gx = np.gradient(a, axis=1); gy = np.gradient(a, axis=0); tex = np.minimum(np.sqrt(gblur0(gx ** 2 + gy ** 2, 1.5)) / .02, 1) ** 2
        conf = tex * np.exp(-(e / .5) ** 2)
        for s in (32, 64, 128):
            m, _ = local_affine(ab, conf, s / texel, tau=.5)
            w1, ok = warp(c.frames[1], up(m * texel, size, texel, W, H))
            d = np.abs(w1 - c.sharp[2]).mean(-1)
            print('texel', texel, 'window', s, 'warped %.2f' % psnr(w1, c.sharp[2], 48), 'median abs %.4f' % np.median(d[48:-48, 48:-48]))
            if s == 64: save(O + 'sm_%s_%d.png' % (name, texel), w1)
