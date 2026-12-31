"""Test clips with a known sharp picture for every frame: a camera over a wall of photos, with jolts."""
import os, sys, math
import numpy as np
from PIL import Image
SK = '/home/user/tmp/deblur/lab/venv/lib/python3.13/site-packages/skimage/data/'
def load(n, size=None):
    i = Image.open(SK + n).convert('RGB')
    if size: i = i.resize(size, Image.LANCZOS)
    return np.asarray(i, np.float32) / 255
def canvas(kind='wall'):
    rng = np.random.default_rng(5)
    if kind == 'wall':
        c = np.zeros((1500, 2400, 3), np.float32)
        c[:] = np.linspace(.25, .6, 2400)[None, :, None] * np.array([1, .95, .85], np.float32)
        def put(im, x, y):
            h, w = im.shape[:2]; c[y:y + h, x:x + w] = im[:max(0, 1500 - y), :max(0, 2400 - x)]
        put(load('astronaut.png'), 900, 420); put(load('motorcycle_left.png'), 1440, 380); put(load('coffee.png'), 260, 330)
        put(load('chelsea.png'), 430, 760); put(load('rocket.jpg'), 1420, 910); put(load('brick.png'), 900, 960)
        put(load('gravel.png'), 380, 1080); put(load('page.png'), 1050, 210); put(load('text.png'), 420, 130)
        put(load('grass.png'), 2070, 910); put(load('camera.png'), -0 + 0, 600); put(load('hubble_deep_field.jpg')[:300, :700], 1500, 60)
        return c
    if kind == 'soft':  # large low-contrast areas, few details
        y, x = np.mgrid[0:1500, 0:2400].astype(np.float32)
        c = np.stack([.45 + .2 * y / 1500, .55 + .15 * y / 1500, .8 - .2 * y / 1500], -1)
        r = load('rocket.jpg', (1280, 854)); c[500:1354, 600:1880] = r
        return c.astype(np.float32)
    if kind == 'bike':
        i = load('motorcycle_left.png', (2223, 1500)); return i
    raise KeyError(kind)
def lin(a): return np.clip(a, 0, None) ** 2.2
def gam(a): return np.clip(a, 0, None) ** (1 / 2.2)
def sample(c, X, Y):
    h, w = c.shape[:2]; X = np.clip(X, 0, w - 1.001); Y = np.clip(Y, 0, h - 1.001)
    i = X.astype(np.int32); j = Y.astype(np.int32); f = (X - i)[..., None].astype(np.float32); g = (Y - j)[..., None].astype(np.float32)
    return (c[j, i] * (1 - f) + c[j, i + 1] * f) * (1 - g) + (c[j + 1, i] * (1 - f) + c[j + 1, i + 1] * f) * g
def look(c, pose, W, H, ss=1):
    x, y, a, z = pose; s, k = math.sin(a), math.cos(a)
    out = 0
    for oy in range(ss):
        for ox in range(ss):
            v, u = np.mgrid[0:H, 0:W].astype(np.float32); u = u + (ox + .5) / ss - W / 2; v = v + (oy + .5) / ss - H / 2
            out = out + sample(c, x + (k * u - s * v) / z - .5, y + (s * u + k * v) / z - .5)
    return out / ss ** 2
class Clip:
    """frames: what the camera saw (gamma coded); sharp: at mid exposure; smear: jolts {frame: (dx, dy, da)}"""
    def __init__(self, kind='wall', W=960, H=540, n=9, jolts=None, path=None, noise=0.0, seed=1, start=(1200., 760., 0., 1.), steps=24, bend=0.3, fg=None, exposure=0.0, gain=None):
        self.W, self.H, self.n = W, H, n; self.jolts = jolts or {}
        c = lin(canvas(kind)); rng = np.random.default_rng(seed)
        path = path or (lambda t: (start[0] + 9 * t + 5 * math.sin(t * 1.3), start[1] + 4 * t + 4 * math.cos(t * .9), start[2] + .004 * math.sin(t), start[3]))
        kick = {k: rng.normal(size=2) for k in self.jolts}
        def pose(t, e, k):
            p = list(path(t + exposure * e))
            if k in self.jolts:
                dx, dy, da = self.jolts[k]; q = e + bend * (4 * e * e - 1) * .25  # not an even motion
                p[0] += dx * q + dx * .8; p[1] += dy * q + dy * .8 + bend * (e * e - .08) * abs(dx) * .3; p[2] += da * (q + .5)
            return p
        self.pose = pose; self.frames, self.sharp = [], []
        for k in range(n):
            smear = k in self.jolts or exposure > 0
            es = np.linspace(-.5, .5, steps) if smear else [0.]
            acc = 0; sh = None
            for e in es:
                im = look(c, pose(k, float(e), k), W, H)
                if fg is not None: im = fg(im, k, float(e), pose(k, float(e), k), path(k))
                acc = acc + im
            s = look(c, pose(k, 0., k), W, H)
            if fg is not None: s = fg(s, k, 0., pose(k, 0., k), path(k))
            f = gam(acc / len(es)); g = 1 if gain is None else gain(k)
            f = f * g; s = gam(s) * g
            if noise: f = f + rng.normal(0, noise, f.shape); s = s
            self.frames.append(np.clip(f, 0, 1).astype(np.float32)); self.sharp.append(np.clip(s, 0, 1).astype(np.float32))
def rms(a, b, m=8):
    d = (a - b)[m:-m, m:-m]; return float(np.sqrt(np.mean(d * d)))
def psnr(a, b, m=8): return -20 * math.log10(max(rms(a, b, m), 1e-9))
def save(p, a): Image.fromarray((np.clip(a[..., :3], 0, 1) * 255 + .5).astype(np.uint8)).save(p)
