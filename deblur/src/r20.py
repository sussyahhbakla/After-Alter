import sys; sys.path.insert(0, "/home/user/tmp/deblur/lab/src")
from r17 import *
import v2, place
from place import true_motion, motions
def cliplist():
    return list(v2.clips())
def rimmotion(labs, C, method=1, band=40):
    print('%-14s' % ('motion px %d' % method), ' '.join('%-19s' % n for n, _ in C))
    for t, l in labs:
        r = []
        for n, c in C:
            i = {}; l.clip(c.frames, 2, reach=1, info=i, method=method); out = [[], []]
            for src in (0, 1):
                k = int(i['state'][0][1 + src])
                if k == 0: continue
                j = 1 if k == 1 else 3; p, m = motions(i, src, c.W, c.H); tr = true_motion(c, 2, j, p); d = np.hypot(*(m - tr).transpose(2, 0, 1)); q = p + tr
                shown = (q[..., 0] > 0) & (q[..., 1] > 0) & (q[..., 0] < c.W) & (q[..., 1] < c.H); rim = np.minimum(np.minimum(p[..., 0], c.W - p[..., 0]), np.minimum(p[..., 1], c.H - p[..., 1])) < band
                out[0].append(d[shown & rim]); out[1].append(d[shown & ~rim])
            a, b = [np.concatenate(o) for o in out]; r.append('%4.1f %4.1f/%4.1f %4.1f' % (np.median(a), np.quantile(a, .95), np.median(b), np.quantile(b, .95)))
        print('%-14s' % t, ' '.join('%-19s' % x for x in r), flush=True)
if __name__ == '__main__':
    C = cliplist(); print([n for n, _ in C])
    A = [('before', made_of('/home/user/tmp/deblur/lab/wgsl/new/old_rim.wgsl')), ('now', with_([])), ('lean .2', with_([('''    let both = c.xyz * mix(1.0, c.w, hollow) + 0.25 * hollow * o.xyz;
''', '''    c += vec4f(0.2 * measured(k, vec2i(s, WHOLE)).xyz, 0.0);
    o += vec4f(0.2 * measured(k, vec2i(s + 3, WHOLE)).xyz, 0.0);
    let both = c.xyz * mix(1.0, c.w, hollow) + 0.25 * hollow * o.xyz;
''')])), ('within', with_(told()))]
    rimmotion(A, C); rimmotion(A, C, 2)
