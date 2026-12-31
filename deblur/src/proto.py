"""The steps after the raw flow, in numpy, laid out as the GPU passes will be."""
import sys; sys.path.insert(0, '/home/user/tmp/deblur/lab/src')
from scene import *; from gpu import *; from warp import *; from smoothf import gblur, gblur0
L = lambda a: a @ np.array([.299, .587, .114], np.float32)
def red(x, n):
    h, w = x.shape[0] // n * n, x.shape[1] // n * n
    return x[:h, :w].reshape(h // n, n, w // n, n, *x.shape[2:]).mean((1, 3))
def bil(a, X, Y):
    h, w = a.shape[:2]; X = np.clip(X, 0, w - 1.0001); Y = np.clip(Y, 0, h - 1.0001); i = X.astype(int); j = Y.astype(int); f = X - i; g = Y - j
    if a.ndim == 3: f = f[..., None]; g = g[..., None]
    i1 = np.minimum(i + 1, w - 1); j1 = np.minimum(j + 1, h - 1)
    return (a[j, i] * (1 - f) + a[j, i1] * f) * (1 - g) + (a[j1, i] * (1 - f) + a[j1, i1] * f) * g
class Tiles:
    """motion models: an affine one a tile of `T` texels, blended between the tile centres"""
    def __init__(s, size, T): s.T = T; s.n = (-(-size[0] // T), -(-size[1] // T)); s.size = size; s.m = None
    def eval(s, X, Y):
        nx, ny = s.n; T = s.T; gx = X / T - .5; gy = Y / T - .5
        i = np.clip(np.floor(gx), 0, max(nx - 2, 0)).astype(int); j = np.clip(np.floor(gy), 0, max(ny - 2, 0)).astype(int)
        f = np.clip(gx - i, 0, 1); g = np.clip(gy - j, 0, 1); out = 0
        for dj in (0, 1):
            for di in (0, 1):
                a = np.minimum(i + di, nx - 1); b = np.minimum(j + dj, ny - 1); w = (f if di else 1 - f) * (g if dj else 1 - g)
                q = s.m[b, a]; dx = X / T - (a + .5); dy = Y / T - (b + .5)
                out = out + w[..., None] * np.stack([q[..., 0] + q[..., 2] * dx + q[..., 3] * dy, q[..., 1] + q[..., 4] * dx + q[..., 5] * dy], -1)
        return out
    def fit(s, flow, conf, sigma, tau, reg=.5, prior=None, lam=0.0):
        """flow in texels at texel centres; sigma in tiles; prior: Tiles with strength lam (in weight of texels)"""
        W, H = s.size; T = s.T; nx, ny = s.n; Y, X = np.mgrid[0:H, 0:W] + .5
        w = conf.astype(np.float64)
        if tau is not None and s.m is not None:
            r = flow - s.eval(X, Y); w = w / (1 + (r ** 2).sum(-1) / tau ** 2) ** 2
        ti = (X / T).astype(int); tj = (Y / T).astype(int); dx = X / T - (ti + .5); dy = Y / T - (tj + .5); u, v = flow[..., 0], flow[..., 1]
        idx = tj * nx + ti; acc = lambda a: np.bincount(idx.ravel(), a.ravel(), nx * ny).reshape(ny, nx)
        M = np.stack([acc(w * q) for q in (1, dx, dy, dx * dx, dx * dy, dy * dy, u, v, u * dx, u * dy, v * dx, v * dy)], -1)
        R = int(np.ceil(2.5 * sigma)); out = np.zeros((ny, nx, 6)); tot = np.zeros((ny, nx))
        P = np.pad(M, ((R, R), (R, R), (0, 0)))
        S = 0
        for b in range(-R, R + 1):
            for a in range(-R, R + 1):
                g = math.exp(-.5 * (a * a + b * b) / sigma ** 2); q = P[R + b:R + b + ny, R + a:R + a + nx]
                n, x, y, xx, xy, yy, U, V, Ux, Uy, Vx, Vy = np.moveaxis(q, -1, 0)
                S = S + g * np.stack([n, x + a * n, y + b * n, xx + 2 * a * x + a * a * n, xy + a * y + b * x + a * b * n, yy + 2 * b * y + b * b * n, U, V, Ux + a * U, Uy + b * U, Vx + a * V, Vy + b * V], -1)
        n, x, y, xx, xy, yy, U, V, Ux, Uy, Vx, Vy = np.moveaxis(S, -1, 0)
        if prior is not None:  # as if so many texels around the tile said what the wider fit does
            p = prior.m; q = sigma * sigma
            n = n + lam; xx = xx + lam * q; yy = yy + lam * q; U = U + lam * p[..., 0]; V = V + lam * p[..., 1]
            Ux = Ux + lam * q * p[..., 2]; Uy = Uy + lam * q * p[..., 3]; Vx = Vx + lam * q * p[..., 4]; Vy = Vy + lam * q * p[..., 5]
        n = n + 1e-6; mx, my = x / n, y / n
        cxx = xx / n - mx * mx + reg; cxy = xy / n - mx * my; cyy = yy / n - my * my + reg; det = cxx * cyy - cxy ** 2
        # shrink the slopes to the prior's (or none)
        for c, (Z, Zx, Zy) in enumerate(((U, Ux, Uy), (V, Vx, Vy))):
            m = Z / n; ax = Zx / n - m * mx; ay = Zy / n - m * my
            if prior is not None: ax = ax + reg * prior.m[..., 2 + 2 * c]; ay = ay + reg * prior.m[..., 3 + 2 * c]
            A = (cyy * ax - cxy * ay) / det; B = (cxx * ay - cxy * ax) / det
            out[..., c] = m - A * mx - B * my; out[..., 2 + 2 * c] = A; out[..., 3 + 2 * c] = B
        s.m = out; s.w = n; return s
def confidence(a, ab, ba, tol=.5):
    h, w = a.shape; y, x = np.mgrid[0:h, 0:w].astype(np.float32)
    back = bil(ba, x + ab[..., 0], y + ab[..., 1]); e2 = ((ab + back) ** 2).sum(-1)
    gx = np.gradient(a, axis=1); gy = np.gradient(a, axis=0)
    xx, xy, yy = (gblur0(q, 1.5) for q in (gx * gx, gx * gy, gy * gy)); tr = xx + yy; dt = np.maximum(xx * yy - xy * xy, 0); lo = tr / 2 - np.sqrt(np.maximum(tr * tr / 4 - dt, 0))
    return np.exp(-e2 / tol ** 2), tr, lo
