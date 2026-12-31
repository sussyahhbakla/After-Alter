import sys, time; sys.path.insert(0, '/home/user/tmp/deblur/lab/src')
from scene import *
L = lambda a: a @ np.array([.299, .587, .114], np.float32)
def red(x, n):
    h, w = x.shape[0] // n * n, x.shape[1] // n * n
    return x[:h, :w].reshape(h // n, n, w // n, n).mean((1, 3))
TH = np.arange(8) * np.pi / 8; D = np.stack([np.cos(TH), np.sin(TH)], -1)
def energies(l, scales=(1, 2, 4, 8)):
    """directional mean squared gradient, scales x directions, over the variance of the picture"""
    out = []
    for s in scales:
        a = red(l, s); gx = (a[:-1, 1:] - a[:-1, :-1] + a[1:, 1:] - a[1:, :-1]) * .5; gy = (a[1:, :-1] - a[:-1, :-1] + a[1:, 1:] - a[:-1, 1:]) * .5
        xx, xy, yy = (gx * gx).mean(), (gx * gy).mean(), (gy * gy).mean()
        out.append([d[0] ** 2 * xx + 2 * d[0] * d[1] * xy + d[1] ** 2 * yy for d in D])
    return np.array(out) / l.var()
def ratios(clip, r=2):
    E = [energies(L(f)) for f in clip.frames]; res = []
    for k in range(clip.n):
        side = []
        for ks in (range(max(0, k - r), k), range(k + 1, min(clip.n, k + r + 1))):
            side.append(np.max([E[i] for i in ks], 0) if len(ks) else None)
        ref = [s for s in side if s is not None]; ref = np.min(ref, 0)
        q = E[k] / ref; res.append(q.min(1))
    return np.array(res), E
if __name__ == '__main__':
    W, H = 640, 360
    tests = {
     'jolt 30': dict(jolts={3: (30, 12, .01)}), 'jolt 14': dict(jolts={3: (14, -9, 0)}), 'jolt 6': dict(jolts={3: (6, 3, 0)}), 'jolt 3': dict(jolts={3: (3, 1, 0)}), 'jolt 1.5': dict(jolts={3: (1.5, 0, 0)}),
     'two 20': dict(jolts={3: (20, 12, .01), 4: (-12, 16, 0)}), 'sharp': dict(), 'fast sharp': dict(path=lambda t: (900 + 60 * t, 640 + 25 * t, .02 * t, 1.)), 'zoom': dict(path=lambda t: (1200, 760, 0, 1.0 + .05 * t)),
     'even smear': dict(path=lambda t: (900 + 40 * t, 700, 0, 1.), exposure=.5), 'pan starts': dict(path=lambda t: (900 + (40 * max(0, t - 3.0)), 700, 0, 1.), exposure=.5),
     'noise 3%, jolt 14': dict(jolts={3: (14, -9, 0)}, noise=.03), 'noise 6%, jolt 14': dict(jolts={3: (14, -9, 0)}, noise=.06), 'noise 3%, jolt 6': dict(jolts={3: (6, 3, 0)}, noise=.03), 'noise 3%, sharp': dict(noise=.03),
     'flicker': dict(gain=lambda k: 1 - .3 * (k % 2)), 'soft, jolt 14': dict(kind='soft', jolts={3: (14, -9, 0)}), 'soft': dict(kind='soft'), 'soft noise 3%, jolt 14': dict(kind='soft', jolts={3: (14, -9, 0)}, noise=.03),
    }
    for n, kw in tests.items():
        c = Clip(W=W, H=H, n=7, steps=16, **kw); q, _ = ratios(c)
        print('%-24s' % n, ' | '.join(' '.join('%.2f' % v for v in r) for r in q))
