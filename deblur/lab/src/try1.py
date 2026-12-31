import sys, time; sys.path.insert(0, '/home/user/tmp/deblur/lab/src')
from scene import *; from gpu import *; from warp import *
O = '/home/user/tmp/deblur/lab/out/'
g = Gpu(); fl = Flow(g)
L = lambda a: a @ np.array([.299, .587, .114], np.float32)
def pair(a, b, n):
    h, w = a.shape[0] // n * n, a.shape[1] // n * n
    r = lambda x: L(x)[:h, :w].reshape(h // n, n, w // n, n).mean((1, 3))
    return np.stack([r(a), r(b), 0 * r(a), 0 * r(a) + 1], -1)
for name, j in (('big', (30, 12, .01)), ('mid', (14, -9, .0)), ('small', (6, 3, .002))):
    c = Clip(n=5, jolts={2: j}); W, H = c.W, c.H
    print(name, 'smeared vs sharp %.2f' % psnr(c.frames[2], c.sharp[2]))
    for texel in (8, 4, 2):
        p = pair(c.frames[2], c.frames[1], texel)
        f, size = fl.between(g.tex(p.shape[1], p.shape[0], p), (0, 0, W, H), float(texel)); a = unpack(g.read(f))
        ab = up(a[:, :size[0]], size, texel, W, H); ba = up(a[:, size[0]:], size, texel, W, H)
        w1, ok = warp(c.frames[1], ab)
        # what the sharp frame itself would give (no smear)
        p = pair(c.sharp[2], c.frames[1], texel)
        f, size = fl.between(g.tex(p.shape[1], p.shape[0], p), (0, 0, W, H), float(texel)); a = unpack(g.read(f))
        w2, _ = warp(c.frames[1], up(a[:, :size[0]], size, texel, W, H))
        d = np.abs(w1 - c.sharp[2]).mean(-1)
        print(texel, 'warp by smeared flow %.2f' % psnr(w1, c.sharp[2], 48), ' by sharp flow %.2f' % psnr(w2, c.sharp[2], 48), 'median abs %.4f' % np.median(d[48:-48, 48:-48]))
        save(O + 'w_%s_%d.png' % (name, texel), w1)
