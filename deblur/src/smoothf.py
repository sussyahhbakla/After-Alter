import numpy as np
def gblur(a, s):
    r = int(3 * s + 1); k = np.exp(-.5 * (np.arange(-r, r + 1) / s) ** 2); k /= k.sum()
    p = np.pad(a, ((r, r), (0, 0)) + ((0, 0),) * (a.ndim - 2)); a = sum(k[i] * p[i:i + a.shape[0]] for i in range(2 * r + 1))
    p = np.pad(a, ((0, 0), (r, r)) + ((0, 0),) * (a.ndim - 2)); return sum(k[i] * p[:, i:i + a.shape[1]] for i in range(2 * r + 1))
def gblur0(a, s):
    """normalised at the edges"""
    return gblur(a, s) / gblur(np.ones(a.shape[:2] + (1,) * (a.ndim - 2)), s)
def local_affine(f, w, s, iters=4, tau=1.0, affine=True):
    """f: h,w,2 flow in texels; w: weight; window sigma s texels -> smooth flow by robust local affine fits"""
    h, W = f.shape[:2]; y, x = np.mgrid[0:h, 0:W].astype(np.float64)
    out = None; w0 = w.astype(np.float64) + 1e-6; w = w0
    for it in range(iters):
        if affine:
            B = lambda a: gblur(a, s)
            S0 = B(w); Sx = B(w * x); Sy = B(w * y); Sxx = B(w * x * x); Sxy = B(w * x * y); Syy = B(w * y * y)
            mx, my = Sx / S0, Sy / S0
            cxx = Sxx / S0 - mx * mx; cxy = Sxy / S0 - mx * my; cyy = Syy / S0 - my * my
            reg = .15 * s * s; cxx += reg; cyy += reg; det = cxx * cyy - cxy ** 2
            out = np.zeros_like(f, np.float64)
            for c in range(2):
                v = f[..., c]; m = B(w * v) / S0; vx = B(w * v * x) / S0 - m * mx; vy = B(w * v * y) / S0 - m * my
                a = (cyy * vx - cxy * vy) / det; b = (cxx * vy - cxy * vx) / det
                out[..., c] = m + a * (x - mx) + b * (y - my)
        else:
            out = gblur(w[..., None] * f, s) / gblur(w, s)[..., None]
        r2 = ((f - out) ** 2).sum(-1); w = w0 / (1 + r2 / tau ** 2) ** 2
    return out.astype(np.float32), w / w0
