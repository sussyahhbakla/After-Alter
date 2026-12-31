"""The smear the passes find against the known one."""
import sys; sys.path.insert(0, "/home/user/tmp/deblur/lab/src")
from place import *
def true_smear(c, k, pts):
    W, H = c.W, c.H; out = []
    x2, y2, a2, z2 = c.pose(k, 0., k); s2, c2 = math.sin(a2), math.cos(a2); u, v = pts[..., 0] - W / 2, pts[..., 1] - H / 2
    X = x2 + (c2 * u - s2 * v) / z2; Y = y2 + (s2 * u + c2 * v) / z2
    for e in (-.5, .5):
        x, y, a, z = c.pose(k, e, k); s, co = math.sin(a), math.cos(a); out.append(np.stack([(co * (X - x) + s * (Y - y)) * z, (-s * (X - x) + co * (Y - y)) * z], -1))
    return out[1] - out[0]
def found(info):
    f = info['fields']; t = info['state'][2:66].reshape(8, 8, 4)[:f[1], :f[0]]; half = .5 * (t[..., 0] - t[..., 2]); e = np.sqrt(half ** 2 + t[..., 1] ** 2); l = np.sqrt(np.maximum(.5 * (t[..., 0] + t[..., 2]) + e, 0)); a = .5 * np.arctan2(2 * t[..., 1], t[..., 0] - t[..., 2]); return l, a, t[..., 3]
if __name__ == '__main__':
    clips = make(); lab = Lab()
    for n, c in clips.items():
        i = {}; lab.clip(c.frames, 2, reach=1, info=i); l, a, w = found(i); f = i['fields']; yy, xx = np.mgrid[0:f[1], 0:f[0]] + .5; pts = np.stack([xx * c.W / f[0], yy * c.H / f[1]], -1); t = true_smear(c, 2, pts); tl = np.hypot(t[..., 0], t[..., 1]); ta = np.arctan2(t[..., 1], t[..., 0]); da = np.abs((a - ta + np.pi / 2) % np.pi - np.pi / 2)
        print('%-6s true length %.1f..%.1f  found/true: ' % (n, tl.min(), tl.max()), np.quantile(l / tl, [0, .1, .25, .5, .75, .9, 1]).round(2), ' angle off (deg):', np.degrees(np.quantile(da, [.25, .5, .75, .9, 1])).round(1))
