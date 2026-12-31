"""The finer fit on the twelve clips with all their faults."""
import sys, os, time; sys.path.insert(0, "/home/user/tmp/deblur/lab/src")
from p3 import *; import v2, moving
C = '/home/user/tmp/deblur/lab/twelve.npz'
def twelve():
    if not os.path.exists(C):
        d = [(n, c.frames, c.sharp) for n, c in v2.clips()]
        d = [d[0], *d[1:]] if isinstance(d[0], tuple) else d
        more = (('3px', Clip(n=4, bend=0., jolts={2: (3, 1, 0)})), ('1.6px', Clip(n=4, bend=0., jolts={2: (1.5, .5, 0)})), ('tight', moving.clip(jolt=(12, -7, .0), n=4)))
        d += [(n, c.frames, c.sharp) for n, c in more]
        np.savez(C, names=np.array([x[0] for x in d]), frames=np.array([x[1] for x in d], np.float16), sharp=np.array([x[2] for x in d], np.float16)[:, 1:3])
    z = np.load(C); fr = z['frames'].astype(np.float32); sh = z['sharp'].astype(np.float32); return [(str(n), list(fr[i]), [None, sh[i][0], sh[i][1], None]) for i, n in enumerate(z['names'])]
def full(lab, tag, data, **kw):
    r = []
    for n, fr, sh in data:
        i = {}; o = np.clip(lab.clip(fr, 2, reach=1, info=i, **kw)[..., :3], 0, 1); s = score(fr[2], o, sh[2]); f = i['fits']; t = f[..., 0] + (1 - f[..., 0]) * f[..., 1]; r.append('%.4f %.1f %2.0f%%' % (s[2], s[0], 100 * t.mean()))
    print('%-14s' % tag, ' '.join('%-14s' % x for x in r), flush=True)
if __name__ == '__main__':
    t = time.time(); data = twelve(); print('made in', round(time.time() - t)); print('%-14s' % '', ' '.join('%-14s' % d[0] for d in data)); print('%-14s' % 'smeared', ' '.join('%-14.4f' % np.sqrt(((d[1][2] - d[2][2]) ** 2).mean()) for d in data))
    full(Stroked('', '', **K), 'now', data); full(lab('sssnnn', 'nnn', 12.), 'finer fit', data); full(lab('sssnnn', 'nnn', 8.), 'far 8', data)
    full(Stroked('', '', **K), 'now, high', data, method=2); full(lab('sssnnn', 'nnn', 12.), 'finer, high', data, method=2)
