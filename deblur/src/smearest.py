import sys; sys.path.insert(0, "/home/user/tmp/deblur/lab/src")
from proto import *
def tile_tensors(l, scales=(1, 2, 4, 8), grid=(8, 5)):
    """gradient tensors a tile and scale: ny,nx,scale,3 (sums) and counts"""
    H, W = l.shape; nx, ny = grid; out = np.zeros((ny, nx, len(scales), 3)); cnt = np.zeros((ny, nx, len(scales)))
    for si, s in enumerate(scales):
        a = red(l, s); gx = (a[:-1, 1:] - a[:-1, :-1] + a[1:, 1:] - a[1:, :-1]) * .5; gy = (a[1:, :-1] - a[:-1, :-1] + a[1:, 1:] - a[:-1, 1:]) * .5
        y, x = np.mgrid[0:gx.shape[0], 0:gx.shape[1]]; ti = np.minimum(((x + 1) * s * nx / W).astype(int), nx - 1); tj = np.minimum(((y + 1) * s * ny / H).astype(int), ny - 1); idx = (tj * nx + ti).ravel()
        for c, q in enumerate((gx * gx, gx * gy, gy * gy)): out[..., si, c] = np.bincount(idx, q.ravel(), nx * ny).reshape(ny, nx)
        cnt[..., si] = np.bincount(idx, minlength=nx * ny).reshape(ny, nx)
    return out / cnt[..., None]
def rho(z): return 1 / (1 + .35 * z ** 1.3)
def length(r): return ((1 / np.clip(r, .02, .995) - 1) / .35) ** (1 / 1.3)
def smear_tensor(SI, SN, scales=(1, 2, 4, 8), eps=1e-9):
    """SI, SN: ..., scale, 3 -> smear as a tensor m m^T (px^2) by the scale that tells most"""
    best = np.zeros(SI.shape[:-2] + (3,)); bl = np.zeros(SI.shape[:-2])
    for si, s in enumerate(scales):
        a, b, d = np.moveaxis(SN[..., si, :], -1, 0); t = (a + d) * .02 + eps; a = a + t; d = d + t; A, B, D = np.moveaxis(SI[..., si, :], -1, 0); A = A + t; D = D + t
        # smallest of u'SI u / u'SN u
        det = a * d - b * b; tr = (A * d + D * a - 2 * B * b) / det; dt = (A * D - B * B) / det; r = tr / 2 - np.sqrt(np.maximum(tr * tr / 4 - dt, 0))
        ux, uy = -(B - r * b), (A - r * a); vx, vy = (D - r * d), -(B - r * b); k = (ux * ux + uy * uy) < (vx * vx + vy * vy); ux = np.where(k, vx, ux); uy = np.where(k, vy, uy); n = np.sqrt(ux * ux + uy * uy) + 1e-30; ux /= n; uy /= n
        l = length(r) * s * (r < .9); g = l > bl; bl = np.where(g, l, bl); best = np.where(g[..., None], np.stack([ux * ux, ux * uy, uy * uy], -1) * (l * l)[..., None], best)
    return best
def axis(M):
    a, b, d = np.moveaxis(M, -1, 0); t = np.sqrt(((a - d) / 2) ** 2 + b * b); l = (a + d) / 2 + t; th = .5 * np.arctan2(2 * b, a - d); return np.stack([np.cos(th), np.sin(th)], -1) * np.sqrt(np.maximum(l, 0))[..., None]
if __name__ == '__main__':
    from try7 import cases; import moving; from try9 import true_smear
    lst = [(n, Clip(n=4, bend=0., **k)) for n, k in cases] + [('move', moving.clip(n=4)), ('noisy', Clip(n=4, bend=0., jolts={2: (24, 10, .01)}, noise=.05))]
    for name, c in lst:
        I, N1, N2 = (L(c.frames[k]) for k in (2, 1, 3)); T = [tile_tensors(x) for x in (I, N1, N2)]
        G = [t.mean((0, 1)) for t in T]; var = [x.var() for x in (I, N1, N2)]
        g = axis(smear_tensor(G[0] / var[0], np.minimum(G[1] / var[1], G[2] / var[2])))
        loc = [gblur0(t, 1.) for t in T]; m = axis(smear_tensor(loc[0] / var[0], np.minimum(loc[1] / var[1], loc[2] / var[2]))); tm = true_smear(c, 2)
        print(name, 'true middle', tm[270, 480], 'estimated', g)
        for j in (0, 2, 4): print('    ', '  '.join('%3.0f,%3.0f(%3.0f,%3.0f)' % (*(m[j, i] * np.sign(m[j, i] @ tm[int((j + .5) * 108), int((i + .5) * 120)] + 1e-9)), *tm[int((j + .5) * 108), int((i + .5) * 120)]) for i in range(0, 8)))
