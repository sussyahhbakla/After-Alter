import sys; sys.path.insert(0, "/home/user/tmp/deblur/lab/src")
from v2 import *; import v2, pickle, os
P = '/home/user/tmp/deblur/lab/clips.pkl'
def have():
    if not os.path.exists(P): pickle.dump([(n, c.frames, c.sharp) for n, c in clips()], open(P, 'wb'))
    return pickle.load(open(P, 'rb'))
def score(I, o, S, m=0):
    a = np.abs(I - S).mean(-1); b = np.abs(o - S).mean(-1); d = b - a; return 1e3 * np.maximum(d, 0).mean(), 1e3 * np.maximum(-d, 0).mean(), np.sqrt(((o - S) ** 2).mean())
if __name__ == '__main__':
    data = have(); base = dict(tol=(.02, .25), tau2=2.)
    for tag, kw in (('.02 .25 2', {}), ('.02 .15 2', dict(tol=(.02, .15))), ('.02 .35 2', dict(tol=(.02, .35))), ('.03 .25 2', dict(tol=(.03, .25))), ('.02 .25 1.5', dict(tau2=1.5)), ('.02 .5 2', dict(tol=(.02, .5))), ('all', dict(tol=(9, 9)))):
        r = []
        for n, fr, sh in data: o = deblur2(fr, 2, [1, 3], **{**base, **kw}); r.append((n, *score(fr[2], o, sh[2])))
        print('%-12s' % tag, ' | '.join('%s -%.1f +%.1f %.4f' % x for x in r))
