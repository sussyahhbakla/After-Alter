import sys; sys.path.insert(0, "/home/user/tmp/deblur/lab/src")
from r1 import *
from scene import *
import subprocess
open('/home/user/tmp/deblur/lab/wgsl/new/old_rim.wgsl', 'w').write(subprocess.run(['git', '-C', '/home/user/w/deblur', 'show', '0128685:crates/bae-effects/src/effects/temporal/deblur.wgsl'], capture_output=True, text=True).stdout)
REPO = '/home/user/w/deblur/crates/bae-effects/src/effects/temporal/deblur.wgsl'
wg2.NEW = '/home/user/tmp/deblur/lab/wgsl/new/old_rim.wgsl'; old = Lab2(); wg2.NEW = REPO; new = Lab2()
still = lambda t: (1200., 760., 0., 1.)
class C2(Clip): pass
def ball(cx, cy, vx, vy, r=60):
    def f(im, k, e, p, base):
        # in the world: moves on its own, and with the camera's jolt like all else
        y, x = np.mgrid[0:im.shape[0], 0:im.shape[1]].astype(np.float32); X = x + p[0] - 1200; Y = y + p[1] - 760
        u = cx + vx * (k + e * .0); v = cy + vy * k; d = np.hypot(X - u, Y - v); m = np.clip(r - d, 0, 1)[..., None]
        s = np.where((np.floor((X - u + Y - v) / 14) % 2 == 0)[..., None], np.array([.9, .75, .1], np.float32), np.array([.05, .1, .4], np.float32))
        return im * (1 - m) + s * m
    return f
cases = []
c = Clip(n=4, path=still, bend=0., jolts={2: (14, -8, 0)}); cases.append(('tripod', c))
c = Clip(n=4, path=still, bend=0., jolts={2: (40, 10, 0)}); cases.append(('tripod far', c))
for n, a in (('enters right', (1000, 250, -40, 0)), ('along rim', (930, 100, 0, 70)), ('leaves left', (120, 300, -50, 0)), ('top', (400, 10, 30, 5))):
    cases.append((n, Clip(n=4, path=still, bend=0., jolts={2: (14, -8, 0)}, fg=ball(*a))))
data = [(n, c.frames, c.sharp) for n, c in cases]
rows([('before', old), ('after', new)], data)
def worse(l, fr, sh):
    o = np.clip(l.clip(fr, 2, reach=1)[..., :3], 0, 1); a = np.abs(fr[2] - sh[2]).mean(-1); b = np.abs(o - sh[2]).mean(-1); d = b - a; m = np.ones(d.shape, bool); m[40:-40, 40:-40] = False
    return 'rim worse %.2f better %.2f' % (1e3 * np.maximum(d, 0)[m].mean(), 1e3 * np.maximum(-d, 0)[m].mean()), o
out = []
for n, fr, sh in data:
    a, oa = worse(old, fr, sh); b, ob = worse(new, fr, sh); print('%-14s before: %s | after: %s' % (n, a, b)); out.append(np.concatenate([fr[2], ob, sh[2]], 1)[::2, ::2])
save('/home/user/tmp/deblur/lab/out/rimball.png', np.concatenate(out[2:], 0))
