import sys; sys.path.insert(0, "/home/user/tmp/deblur/lab/src")
from p4 import *; from scene import save
d = [d for d in twelve() if d[0] == 'soft'][0]; n, fr, sh = d; out = []
for tag, L_ in (('now', Stroked('', '', **K)), ('finer', lab('sssnnn', 'nnn', 8.)), ('floor', lab('sssnnn', 'nnn', 8., FLOOR=1e-4))):
    i = {}; o = np.clip(L_.clip(fr, 2, reach=1, info=i)[..., :3], 0, 1); e = np.clip(np.abs(o - sh[2]) * 4, 0, 1); f = i['fits']; t = f[..., 0]; t = np.repeat(np.repeat(t, 4, 0), 4, 1)[:540, :960]; out.append(np.concatenate([o, e, np.repeat(t[..., None], 3, 2)], 1)); print(tag, score(fr[2], o, sh[2]), 'sharp frames', i['state'][0])
    es = np.abs(o - sh[2]).mean(-1); print('  error by thirds of the height and width', [[round(float(1e3 * es[a:a + 180, b:b + 320].mean()), 1) for b in (0, 320, 640)] for a in (0, 180, 360)])
out.append(np.concatenate([fr[2], np.clip(np.abs(fr[2] - sh[2]) * 4, 0, 1), sh[2]], 1)); save('/home/user/tmp/deblur/lab/out/soft.png', np.concatenate(out, 0)[::2, ::2])
