import sys; sys.path.insert(0, "/home/user/tmp/deblur/lab/src")
from v2 import *; from tune import have, score
def deblur3(fr, k, sides, texel=4, T=8, tol=(.02, .25), tau2=2., narrow=1., lam=2., keep=.7, info=None, reach=1, cand=True):
    I = fr[k]; H, W = I.shape[:2]; v, u = np.mgrid[0:H, 0:W] + .5
    A, a, size, m, s, nbs = prepare2(fr, k, sides, texel); Y, X = np.mgrid[0:size[1], 0:size[0]] + .5; Ae = enc(A); out = I.copy(); left = np.ones((H, W))
    for nb in sides:
        S, B, b = nbs[nb]; wide, t, conf = fields2(a, b, texel, W, H, T, narrow, lam)
        def look_at(f, want=False):
            x, y = X - .5 + f[..., 0], Y - .5 + f[..., 1]; ins = ((x > .5) & (y > .5) & (x < size[0] - 1.5) & (y < size[1] - 1.5)).astype(np.float64); Wb = bil(B, x, y); wt = gblur0(ins, 8.) + 1e-6
            d = Ae - Wb; d = d - gblur0(d * ins[..., None], 8.) / wt[..., None]; r = np.sqrt(gblur0((d * d).sum(-1) / 1.5, 1.5)) * s
            if not want: return r + (1 - ins) * 9
            Wc = enc(bil(S, x, y)); hi = Wc - gblur0(Wc, 3.); con = np.sqrt(gblur0((hi * hi).sum(-1) / 1.5, 2.)) * s; lim = tol[0] + tol[1] * con; tr = (1 - step(lim, tau2 * lim, r)) * ins; return gblur0(tr, 1.) * ins, bil(S, x, y)
        f = t.eval(X, Y); 
        if cand:
            r0 = look_at(f); best = r0 * keep; F = f.copy(); nx, ny = t.n; pick = np.zeros(r0.shape, int)
            for dj in range(-reach, reach + 1):
                for di in range(-reach, reach + 1):
                    i = np.clip((X / T).astype(int) + di, 0, nx - 1); j = np.clip((Y / T).astype(int) + dj, 0, ny - 1); q = t.m[j, i]; dx = X / T - (i + .5); dy = Y / T - (j + .5)
                    g = np.stack([q[..., 0] + q[..., 2] * dx + q[..., 3] * dy, q[..., 1] + q[..., 4] * dx + q[..., 5] * dy], -1); r = look_at(g); z = r < best; best = np.where(z, r, best); F[z] = g[z]; pick[z] = 1
            f = F
        tr, Wl = look_at(f, True)
        n = gblur(tr, 12.) + 1e-3; mA = gblur(A * tr[..., None], 12.) / n[..., None]; mB = gblur(Wl * tr[..., None], 12.) / n[..., None]; up_ = lambda q: bil(q, u / texel - .5, v / texel - .5)
        # the warps of the four cells around, blended
        gx, gy = u / texel - .5, v / texel - .5; i0 = np.floor(gx).astype(int); j0 = np.floor(gy).astype(int); fx, fy = gx - i0, gy - j0; w1 = 0
        for dj in (0, 1):
            for di in (0, 1):
                i = np.clip(i0 + di, 0, size[0] - 1); j = np.clip(j0 + dj, 0, size[1] - 1); w = (fx if di else 1 - fx) * (fy if dj else 1 - fy)
                # each cell's motion carried on to the pixel by the smooth field's slope
                g = f[j, i] + (t.eval(u / texel, v / texel) - t.eval(i + .5, j + .5)); w1 = w1 + w[..., None] * warp(fr[nb], (g * texel).astype(np.float32))[0]
        gain = np.clip((mA + .004) / (mB + .004), .25, 4.) ** (1 / 2.2); new = w1 * up_(gain); q = up_(tr) * left; out = out + q[..., None] * (new - I); left = left * (1 - up_(tr))
    if info is not None: info.update(left=left)
    return np.clip(out, 0, 1).astype(np.float32)
if __name__ == '__main__':
    data = [d for d in have() if d[0] in ('big', 'roll', 'move', 'noisy')]
    for tag, kw in (('none', dict(cand=False)), ('3x3 .7', {}), ('3x3 .5', dict(keep=.5)), ('5x5 .6', dict(keep=.6, reach=2))):
        r = []
        for n, fr, sh in data:
            i = {}; o = deblur3(fr, 2, [1, 3], info=i, **kw); r.append((n, *score(fr[2], o, sh[2]), (1 - i['left']).mean()))
            if n == 'move': save(O + 'c3_%s.png' % tag.replace(' ', '_'), np.concatenate([np.concatenate([fr[2], o], 1), np.concatenate([sh[2], np.repeat((1 - i['left'])[..., None], 3, 2)], 1)], 0))
        print('%-8s' % tag, ' | '.join('%s -%.1f +%.1f %.4f taken %.3f' % x for x in r))
