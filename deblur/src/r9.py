import sys; sys.path.insert(0, "/home/user/tmp/deblur/lab/src")
from r8 import *
from made import *
if __name__ == '__main__':
    new = Lab2(); s = Made(); out = []; up = lambda x: np.repeat(np.repeat(x, 2, 0), 2, 1)
    sh = s.shot((0, 0, 0), (0, 0, 0))
    for by, t in (((31, -17), .02), ((-9, 13), 0.)):
        fr = [sh] * 5; fr[2] = s.shot(*way((0, 0, 0), by, t)); o = np.clip(new.clip(fr, 2, reach=2)[..., :3], 0, 1)
        r = lambda a, m: float(np.sqrt(((a - sh)[m:-m or None, m:-m or None] ** 2).mean()))
        def rim(a): 
            f = (a - sh) ** 2; return float(np.sqrt((f.sum() - f[16:-16, 16:-16].sum()) / (f.size - f[16:-16, 16:-16].size)))
        print(by, t, 'whole %.4f %.4f inside %.4f %.4f rim %.4f %.4f' % (r(fr[2], 0), r(o, 0), r(fr[2], 16), r(o, 16), rim(fr[2]), rim(o)))
        out.append(np.concatenate([up(fr[2]), up(o)], 1)); out.append(np.concatenate([up(sh), up(np.clip(4 * np.abs(o - sh), 0, 1))], 1))
    save('/home/user/tmp/deblur/lab/out/made.png', np.concatenate(out[:2], 0))
