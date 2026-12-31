import sys; sys.path.insert(0, "/home/user/tmp/deblur/lab/src")
import numpy as np, math
np.seterr(over='ignore')
M, D = 100, 2
def i64(v): return np.asarray(v).astype(np.int64)
def u(v): return i64(v).astype(np.uint64)
def hsh(x, y, seed):
    x, y = np.broadcast_arrays(i64(x), i64(y))
    a = (u(x) * np.uint64(0x2545F4914F6CDD1D)) ^ (u(y) * np.uint64(0x09E3779B97F4A7C1))
    h = a + np.uint64((int(seed) * 0x5851F42D4C957F2D) % (1 << 64))
    h ^= h >> np.uint64(31); h = h * np.uint64(0xBF58476D1CE4E5B9); h ^= h >> np.uint64(29)
    return ((h >> np.uint64(40)).astype(np.float64) / (1 << 24)).astype(np.float32)
def color(x, y):
    def noise(cell, seed):
        i, j = x // cell, y // cell; U, V = (x % cell) / cell, (y % cell) / cell
        at = lambda a, b: hsh(i + a, j + b, seed); mix = lambda a, b, t: a + (b - a) * t
        return mix(mix(at(0, 0), at(1, 0), U), mix(at(0, 1), at(1, 1), U), V)
    n20 = noise(6, 20)
    c = np.stack([.12 + .45 * noise(150, k) + .12 * noise(23, 7 + k) + .12 * n20 for k in range(3)], -1)
    for cell, seed in ((170, 31), (90, 32), (46, 33), (22, 34)):
        i, j = x // cell, y // cell; at = lambda n: hsh(i, j, 100 * seed + n)
        U, V = (x % cell) / cell, (y % cell) / cell
        l, t = .05 + .4 * at(1), .05 + .4 * at(2); r, b = l + .2 + .3 * at(3), t + .2 + .3 * at(4)
        box = (U > l) & (U < r) & (V > t) & (V < b); p, q = (U - (l + r) / 2) / (r - l), (V - (t + b) / 2) / (b - t)
        inside = np.where(at(5) < .6, box, p * p + q * q < .25)
        bar = (at(6) < .4) & (((U * at(7) + V * at(8)) * 9) % 1 < .4)
        m = inside & ~bar & (at(0) <= .55)
        c = np.where(m[..., None], np.stack([.04 + .9 * at(10 + k) for k in range(3)], -1), c)
    return c.astype(np.float32)
class Made:
    def __init__(s, w=384, h=216):
        s.w, s.h = w, h; W, H = (w + 2 * M) * D, (h + 2 * M) * D
        y, x = np.mgrid[0:H, 0:W]; d = color(x, y); e = np.pad(d, ((0, 1), (0, 1), (0, 0)), 'edge')
        s.t = (e[:-1, :-1] + e[1:, :-1] + e[:-1, 1:] + e[1:, 1:]) / 4; s.size = (W, H)
    def seen(s, x, y):
        X = np.clip((x + M) * D - .5, 0, s.size[0] - 1.001); Y = np.clip((y + M) * D - .5, 0, s.size[1] - 1.001)
        i, j = X.astype(int), Y.astype(int); U, V = (X - i)[..., None], (Y - j)[..., None]; t = s.t
        a = t[j, i] * (1 - U) + t[j, np.minimum(i + 1, s.size[0] - 1)] * U; b = t[np.minimum(j + 1, s.size[1] - 1), i] * (1 - U) + t[np.minimum(j + 1, s.size[1] - 1), np.minimum(i + 1, s.size[0] - 1)] * U
        return a * (1 - V) + b * V
    def shot(s, a, b):
        # cameras: (x, y, turned)
        far = math.hypot(b[0] - a[0], b[1] - a[1]) + abs(b[2] - a[2]) * s.w; n = int(np.clip(math.ceil(2 * far), 1, 64)); acc = 0
        y, x = np.mgrid[0:s.h, 0:s.w] + .5; x = x - s.w / 2; y = y - s.h / 2
        for i in range(n):
            g = (i + .5) / n; c = [p + (q - p) * g for p, q in zip(a, b)]; S, C = math.sin(c[2]), math.cos(c[2])
            v = s.seen(C * x - S * y + s.w / 2 + c[0], S * x + C * y + s.h / 2 + c[1]); acc = acc + (v if n == 1 else v ** 2.4)
        return (acc if n == 1 else (acc / n) ** (1 / 2.4)).astype(np.float32)
def way(c, by, turned): return [tuple([c[0] + by[0] * p, c[1] + by[1] * p, c[2] + turned * p]) for p in (-.5, .5)]
def hand(t): return (1.4 * t, math.sin(.8 * t), 0.)
