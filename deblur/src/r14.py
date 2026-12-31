import sys; sys.path.insert(0, "/home/user/tmp/deblur/lab/src")
from r13 import *
if __name__ == '__main__':
    l = made_of(NEXT); s = Made(); out = []; up = lambda x: np.repeat(np.repeat(x, 2, 0), 2, 1); sh = s.shot((0, 0, 0), (0, 0, 0))
    for by, t in (((31, -17), .02), ((12, 25), 0.)):
        for hq in (1, 2):
            fr = [sh] * 5; fr[2] = s.shot(*way((0, 0, 0), by, t)); info = {}; o = np.clip(l.clip(fr, 2, reach=2, method=hq, info=info)[..., :3], 0, 1)
            print(by, t, 'method', hq, 'rim/inside', rimband(fr[2], sh, 16), rimband(o, sh, 16))
            st = info['state']; f = info['fields']; base = 66
            for src in (0, 1):
                a = np.array([[st[base + 12 * (f[0] * f[1] * src + f[0] * y + x) + 5][:2] for x in range(f[0])] for y in range(f[1])])
                print('  source', src, 'moved at the fields of the rim, px: worst %.2f, mean %.2f; inside: worst %.2f mean %.2f' % (np.abs(np.concatenate([a[0], a[-1], a[1:-1, 0], a[1:-1, -1]])).max(), np.abs(np.concatenate([a[0], a[-1], a[1:-1, 0], a[1:-1, -1]])).mean(), np.abs(a[1:-1, 1:-1]).max(), np.abs(a[1:-1, 1:-1]).mean()))
            if hq == 1: out.append(np.concatenate([up(o), up(np.clip(4 * np.abs(o - sh), 0, 1))], 1))
    save('/home/user/tmp/deblur/lab/out/made2.png', np.concatenate(out, 0))
