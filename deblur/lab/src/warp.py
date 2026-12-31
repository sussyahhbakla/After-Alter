import numpy as np
def up(f, size, texel, W, H):
    """flow at every pixel from texels"""
    v, u = np.mgrid[0:H, 0:W].astype(np.float32); X = (u + .5) / texel - .5; Y = (v + .5) / texel - .5
    X = np.clip(X, 0, size[0] - 1.0001); Y = np.clip(Y, 0, size[1] - 1.0001)
    i = X.astype(int); j = Y.astype(int); a = (X - i)[..., None]; b = (Y - j)[..., None]
    i1 = np.minimum(i + 1, size[0] - 1); j1 = np.minimum(j + 1, size[1] - 1)
    return (f[j, i] * (1 - a) + f[j, i1] * a) * (1 - b) + (f[j1, i] * (1 - a) + f[j1, i1] * a) * b
def cubic(img, X, Y):
    H, W = img.shape[:2]; i = np.floor(X).astype(int); j = np.floor(Y).astype(int); fx = (X - i).astype(np.float32); fy = (Y - j).astype(np.float32)
    def w(x): return [.5 * (-x + 2 * x * x - x ** 3), .5 * (2 - 5 * x * x + 3 * x ** 3), .5 * (x + 4 * x * x - 3 * x ** 3), .5 * (-x * x + x ** 3)]
    wx, wy = w(fx), w(fy); out = 0
    for b in range(4):
        r = 0
        for a in range(4): r = r + wx[a][..., None] * img[np.clip(j + b - 1, 0, H - 1), np.clip(i + a - 1, 0, W - 1)]
        out = out + wy[b][..., None] * r
    return out
def warp(img, F):
    H, W = F.shape[:2]; v, u = np.mgrid[0:H, 0:W].astype(np.float32)
    X = u + F[..., 0]; Y = v + F[..., 1]
    ok = (X >= 0) & (Y >= 0) & (X <= img.shape[1] - 1) & (Y <= img.shape[0] - 1)
    return cubic(img, X, Y).astype(np.float32), ok
