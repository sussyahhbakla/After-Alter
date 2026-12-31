import sys; sys.path.insert(0, "/home/user/tmp/deblur/lab/src")
from r1 import *
from scene import *
wg2.NEW = '/home/user/w/deblur/crates/bae-effects/src/effects/temporal/deblur.wgsl'; new = Lab2()
still = lambda t: (1200., 760., 0., 1.)
out = []
for name, j in (('14,-8', (14, -8, 0)), ('40,10', (40, 10, 0)), ('30,0', (30, 0, 0))):
    c = Clip(n=4, path=still, bend=0., jolts={2: j}); fr, sh = c.frames, c.sharp
    o = np.clip(new.clip(fr, 2, reach=1)[..., :3], 0, 1); H, W = o.shape[:2]
    e = lambda a: np.sqrt(((a - sh[2]) ** 2).mean(-1))
    y, x = np.mgrid[0:H, 0:W]; d = np.minimum(np.minimum(x, W - 1 - x), np.minimum(y, H - 1 - y)); dx = np.minimum(x, W - 1 - x); dy = np.minimum(y, H - 1 - y)
    print(name, 'neighbour itself against the truth: %.4f' % np.sqrt(((fr[1] - sh[2]) ** 2).mean()))
    for lab, dd, oth in (('sides', dx, dy), ('top/bottom', dy, dx)):
        s = ''
        for a, b in ((0, 1), (1, 2), (2, 4), (4, 8), (8, 12), (12, 16), (16, 24), (24, 32), (32, 48), (48, 80)):
            m = (dd >= a) & (dd < b) & (oth > 60); s += ' %d-%d %.3f/%.3f' % (a, b, np.sqrt((e(fr[2])[m] ** 2).mean()), np.sqrt((e(o)[m] ** 2).mean()))
        print('  ', lab, s)
    out.append(np.concatenate([fr[2][:, :160], o[:, :160], sh[2][:, :160], np.clip(4 * np.abs(o - sh[2])[:, :160], 0, 1), fr[2][:, -160:], o[:, -160:], sh[2][:, -160:], np.clip(4 * np.abs(o - sh[2])[:, -160:], 0, 1)], 1))
save('/home/user/tmp/deblur/lab/out/tripod.png', np.concatenate(out[:2], 0))
