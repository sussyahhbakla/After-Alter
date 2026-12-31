import sys; sys.path.insert(0, '/home/user/tmp/deblur/lab/src')
from scene import *
_a = load('astronaut.png'); _h, _w = _a.shape[:2]; _y, _x = np.mgrid[0:_h, 0:_w].astype(np.float32)
# the figure: head and shoulders, by a hand-made outline
_m = np.maximum(((_x - 225) / 82) ** 2 + ((_y - 95) / 112) ** 2 < 1, (((_x - 215) / 215) ** 2 + ((_y - 400) / 235) ** 2 < 1)).astype(np.float32)
_FG = np.concatenate([lin(_a) * _m[..., None], _m[..., None]], -1)
def over(im, fg, x, y, s=1.):
    """fg (premultiplied, linear) with its corner at x,y"""
    H, W = im.shape[:2]; v, u = np.mgrid[0:H, 0:W].astype(np.float32); X = (u + .5 - x) / s - .5; Y = (v + .5 - y) / s - .5
    h, w = fg.shape[:2]; ins = (X > 0) & (Y > 0) & (X < w - 1.01) & (Y < h - 1.01); c = sample(fg, X, Y) * ins[..., None]
    return im * (1 - c[..., 3:]) + c[..., :3]
_b, _c = np.mgrid[-24:24, -24:24] + .5; _d = np.clip(20 - np.sqrt(_b * _b + _c * _c), 0, 1)[..., None]
_BALL = np.concatenate([np.array([.9, .75, .05]) * (.6 + .4 * np.clip((-_b - _c) / 30, -1, 1))[..., None] * _d, _d], -1).astype(np.float32)
def person(par=1.6, own=(3., 0.), ball=(38., 9.), scale=.9, at=(330., 120.)):
    def f(im, k, e, pose, rest):
        t = k + 0.; dx, dy = pose[0] - 1200., pose[1] - 760.
        x = at[0] - par * dx + own[0] * t; y = at[1] - par * dy + own[1] * t; im = over(im, _FG, x, y, scale)
        if ball: tt = k + .5 * e; im = over(im, _BALL, 60 + ball[0] * tt * 3 - dx, 90 + ball[1] * tt * 3 - dy, 1.)
        return im
    return f
def clip(jolt=(24, 10, .01), n=5, kind='wall', at=2, **kw): return Clip(kind=kind, n=n, bend=0., jolts={at: jolt}, fg=person(**kw))
if __name__ == '__main__':
    c = clip(); O = '/home/user/tmp/deblur/lab/out/'; save(O + 'mv.png', np.concatenate([c.frames[1], c.frames[2], c.sharp[2]], 0)[::1, ::1])
