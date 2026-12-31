import sys, time; sys.path.insert(0, '/home/user/tmp/deblur/lab/src')
from scene import *; from gpu import *
t = time.time()
c = Clip(n=5, jolts={2: (30, 12, .01)})
print('scene', time.time() - t)
print('smeared vs sharp', psnr(c.frames[2], c.sharp[2]))
O = '/home/user/tmp/deblur/lab/out/'; os.makedirs(O, exist_ok=True)
save(O + 'f1.png', c.frames[1]); save(O + 'f2.png', c.frames[2]); save(O + 's2.png', c.sharp[2])
g = Gpu(); print(g.adapter.summary)
fl = Flow(g)
L = lambda a: a @ np.array([.299, .587, .114], np.float32)
def pair(a, b, n):
    h, w = a.shape[0] // n * n, a.shape[1] // n * n
    r = lambda x: L(x)[:h, :w].reshape(h // n, n, w // n, n).mean((1, 3))
    p = np.stack([r(a), r(b), 0 * r(a), 0 * r(a) + 1], -1); return p
for other in (1, 3):
    p = pair(c.frames[2], c.frames[other], 4)
    t = time.time(); f, size = fl.between(g.tex(p.shape[1], p.shape[0], p), (0, 0, 960, 540), 4.); a = unpack(g.read(f)); print('flow', time.time() - t, a.shape)
    ab, ba = a[:, :size[0]], a[:, size[0]:]
    print(np.median(ab, (0, 1)), np.median(ba, (0, 1)), ab.std((0, 1)))
