import sys; sys.path.insert(0, "/home/user/tmp/deblur/lab/src")
from chain import *; import moving
from try9 import true_smear
c = moving.clip(); W, H = c.W, c.H; texel = 4; T = 8; v, u = np.mgrid[0:H, 0:W] + .5
I = L(c.frames[2]); k = .2 / I.std(); nrm = lambda x: (L(x) - I.mean()) * k + .5; a = red(nrm(c.frames[2]), texel); size = (a.shape[1], a.shape[0]); Y, X = np.mgrid[0:size[1], 0:size[0]] + .5
print('smeared %.2f' % psnr(c.frames[2], c.sharp[2], 48)); outs = []
for nb in (1, 3):
    b = red(nrm(c.frames[nb]), texel); ab, ba, _ = flows(a, b, texel, W, H); agree, tr, lo = confidence(a, ab, ba); conf = agree * tr ** 2 / (tr ** 2 + 4e-4 ** 2)
    wide = Tiles(size, T); [wide.fit(ab, conf, 4., tau) for tau in (None, 4., 2., 1., .5)]
    nar = Tiles(size, T); nar.m = wide.m.copy(); [nar.fit(ab, conf, 1.25, tau, prior=wide, lam=8.) for tau in (4., 2., 1., .5)]
    row = []
    for tag, t in (('wide', wide), ('narrow', nar)):
        f = t.eval(X, Y); x, y = X - .5 + f[..., 0], Y - .5 + f[..., 1]; ok = ((x > 0) & (y > 0) & (x < size[0] - 1) & (y < size[1] - 1)).astype(np.float64); w = bil(b, x, y)
        m, j, Cg = fit_smear(a, w, ok, 16); print(nb, tag, 'best smear of all', np.array(CAND[Cg.argmin()]) * texel, 'a tile', np.array(CAND, np.float32)[np.bincount(j.ravel()).argmax()] * texel)
        rr = np.abs(a - smear_map(w, nearest(m, size, 16))); r0 = np.abs(a - w)
        F = t.eval(u / texel, v / texel) * texel; w1, okp = warp(c.frames[nb], F.astype(np.float32)); print('   warped %.2f' % psnr(w1, c.sharp[2], 48)); row.append(w1); row.append(np.repeat(np.kron(np.clip(boxf(rr, 2) * 8, 0, 1), np.ones((texel, texel)))[..., None], 3, 2))
    outs.append(np.concatenate([np.concatenate(row[:2], 1), np.concatenate(row[2:], 1)], 0))
save(O + 'c10_1.png', outs[0]); save(O + 'c10_3.png', outs[1])
