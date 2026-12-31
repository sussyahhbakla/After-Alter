import sys; sys.path.insert(0, "/home/user/tmp/deblur/lab/src")
from r1 import *
from scene import *
wg2.NEW = '/home/user/w/deblur/crates/bae-effects/src/effects/temporal/deblur.wgsl'
def centred(j, turned=0., at=2, **kw):
    # the camera stands still, and is hit around where it stood
    dx, dy = j
    def path(t): return (1200. - (.8 * dx if abs(t - at) < .25 else 0), 760. - (.8 * dy if abs(t - at) < .25 else 0), -turned / 2 if abs(t - at) < .25 else 0., 1.)
    return Clip(n=5, path=path, bend=0., jolts={at: (dx, dy, turned)}, **kw)
BANDS = ((0, 1), (1, 2), (2, 4), (4, 8), (8, 12), (12, 16), (16, 24), (24, 32), (32, 48), (48, 80))
def table(o, fr, sh, k=2):
    H, W = o.shape[:2]; e = lambda a: np.sqrt(((a - sh[k]) ** 2).mean(-1)); y, x = np.mgrid[0:H, 0:W]
    dx = np.minimum(x, W - 1 - x); dy = np.minimum(y, H - 1 - y); r = []
    for lab, dd, oth in (('sides', dx, dy), ('top/bottom', dy, dx)):
        s = ''
        for a, b in BANDS:
            m = (dd >= a) & (dd < b) & (oth > 60); s += ' %d-%d %.3f/%.3f' % (a, b, np.sqrt((e(fr[k])[m] ** 2).mean()), np.sqrt((e(o)[m] ** 2).mean()))
        r.append('   %-10s %s' % (lab, s))
    return '\n'.join(r)
if __name__ == '__main__':
    new = Lab2(); out = []
    for j, t in (((31, -17), .02), ((31, -17), 0.), ((-9, 13), 0.), ((60, 0), 0.)):
        c = centred(j, t); fr, sh = c.frames, c.sharp
        o = np.clip(new.clip(fr, 2, reach=1)[..., :3], 0, 1)
        print(j, t, 'neighbour against the truth: %.4f' % np.sqrt(((fr[1] - sh[2]) ** 2).mean())); print(table(o, fr, sh))
        out.append(np.concatenate([fr[2][:, :160], o[:, :160], sh[2][:, :160], np.clip(4 * np.abs(o - sh[2])[:, :160], 0, 1), fr[2][:, -160:], o[:, -160:], sh[2][:, -160:], np.clip(4 * np.abs(o - sh[2])[:, -160:], 0, 1)], 1))
    save('/home/user/tmp/deblur/lab/out/centred.png', np.concatenate(out[:2], 0))
