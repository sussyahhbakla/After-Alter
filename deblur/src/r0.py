"""The rim: how far off a band at the edges of the picture is, and the rest."""
import sys; sys.path.insert(0, "/home/user/tmp/deblur/lab/src")
from p4 import *; import wg2
wg2.NEW = '/home/user/w/deblur/crates/bae-effects/src/effects/temporal/deblur.wgsl'
from wg2 import Lab2
def parts(o, t, b=40):
    d = ((o - t) ** 2).mean(-1); m = np.ones(d.shape, bool); m[b:-b, b:-b] = False
    return np.sqrt(d.mean()), np.sqrt(d[m].mean()), np.sqrt(d[~m].mean())
def rows(labs, data, names=None, **kw):
    if names: data = [d for d in data if d[0] in names]
    print('%-16s' % '', ' '.join('%-20s' % d[0] for d in data)); print('%-16s' % 'smeared', ' '.join('%.4f %.4f %.4f ' % parts(d[1][2], d[2][2]) for d in data), flush=True)
    for tag, l in labs:
        r = []
        for n, fr, sh in data: o = np.clip(l.clip(fr, 2, reach=1, **kw)[..., :3], 0, 1); r.append('%.4f %.4f %.4f ' % parts(o, sh[2]))
        print('%-16s' % tag, ' '.join(r), flush=True)
if __name__ == '__main__':
    print('whole, a band of 40 pixels at the rim, inside'); rows([('now', Lab2())], twelve())
