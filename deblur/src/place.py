"""How far the brought frame is from its right place, in pixels: the motion the passes find against the known one."""
import sys, time; sys.path.insert(0, "/home/user/tmp/deblur/lab/src")
from wg import *; from scene import Clip
def true_motion(c, k, j, pts, es=np.linspace(-.5, .5, 25)):
    W, H = c.W, c.H; x2, y2, a2, z2 = c.pose(j, 0., j); s2, c2 = math.sin(a2), math.cos(a2); acc = 0
    es = es if k in c.jolts else [0.]
    for e in es:
        x, y, a, z = c.pose(k, float(e), k); s, co = math.sin(a), math.cos(a); u, v = pts[..., 0] - W / 2, pts[..., 1] - H / 2
        X = x + (co * u - s * v) / z - x2; Y = y + (s * u + co * v) / z - y2
        acc = acc + np.stack([(c2 * X + s2 * Y) * z2 + W / 2, (-s2 * X + c2 * Y) * z2 + H / 2], -1)
    return acc / len(es) - pts
def motions(info, src, W, H):
    """the found motion at the cells of the coarse grid (as motion() in deblur.wgsl)"""
    st = info['state']; fl = info['fl']; cg = info['cg']; co = info['coarse']; f = st[66 + 12 * (src * fl[0] * fl[1]):][:12 * fl[0] * fl[1]].reshape(fl[1], fl[0], 12, 4); a, b = f[:, :, 5], f[:, :, 6]
    yy, xx = np.mgrid[0:cg[1], 0:cg[0]] + .5; px, py = xx * co, yy * co; p = np.stack([px / (8 * co), py / (8 * co)], -1); q = p - .5; i = np.clip(np.floor(q).astype(int), 0, np.maximum(np.array(fl) - 2, 0)); fr = np.clip(q - i, 0, 1); out = 0
    for dy in (0, 1):
        for dx in (0, 1):
            ix = np.minimum(i[..., 0] + dx, fl[0] - 1); iy = np.minimum(i[..., 1] + dy, fl[1] - 1); w = (fr[..., 0] if dx else 1 - fr[..., 0]) * (fr[..., 1] if dy else 1 - fr[..., 1]); d = p - np.stack([ix, iy], -1) - .5; A, B = a[iy, ix], b[iy, ix]
            out = out + w[..., None] * np.stack([A[..., 0] + A[..., 2] * d[..., 0] + A[..., 3] * d[..., 1], A[..., 1] + B[..., 0] * d[..., 0] + B[..., 1] * d[..., 1]], -1)
    return np.stack([px, py], -1), out
J = dict(big=dict(jolts={2: (30, 14, .0)}), mid=dict(jolts={2: (16, -9, 0)}), small=dict(jolts={2: (7, 4, 0)}), roll=dict(jolts={2: (6, 3, .05)}), three=dict(jolts={2: (3, 1, 0)}), bent=dict(jolts={2: (22, 10, .01)}, bend=.3), noisy=dict(jolts={2: (16, -9, 0)}, noise=.03))
def make(names=None, **kw):
    return {n: Clip(**{**dict(n=4, bend=0.), **v, **kw}) for n, v in J.items() if names is None or n in names}
def judge(lab, clips, tag, **kw):
    r = []
    for n, c in clips.items():
        i = {}; o = lab.clip(c.frames, 2, reach=1, info=i, **kw); e = []
        for src in (0, 1):
            k = int(i['state'][0][1 + src])
            if k == 0: continue
            j = 1 if k == 1 else 3; p, m = motions(i, src, c.W, c.H); t = true_motion(c, 2, j, p); d = np.hypot(*(m - t).transpose(2, 0, 1)); q = p + t; ok = (q[..., 0] > 16) & (q[..., 1] > 16) & (q[..., 0] < c.W - 16) & (q[..., 1] < c.H - 16); tr = i['fits'][..., src] > .5; ok &= tr; e.append((np.median(d[ok]), np.quantile(d[ok], .9), tr.mean()))
        r.append((e, rms_(o, c)))
    print('%-16s' % tag, ' '.join('%s %.4f' % (' '.join('%.2f/%.2f' % x[:2] for x in e), s) for e, s in r), flush=True)
def rms_(o, c): return np.sqrt(((np.clip(o[..., :3], 0, 1) - c.sharp[2]) ** 2)[24:-24, 24:-24].mean())
if __name__ == '__main__':
    t = time.time(); clips = make(); print('made in', round(time.time() - t), 's'); print('%-16s' % '', ' '.join('%-26s' % n for n in clips)); lab = Lab()
    judge(lab, clips, 'standard'); judge(lab, clips, 'high', method=2)
