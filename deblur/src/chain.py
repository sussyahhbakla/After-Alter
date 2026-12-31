import sys, time; sys.path.insert(0, '/home/user/tmp/deblur/lab/src')
from proto import *; from try4 import flows, g, fl, O
def boxf(a, r): 
    k = 2 * r + 1; p = np.pad(a, ((r, r), (r, r)) + ((0, 0),) * (a.ndim - 2), mode='edge').astype(np.float64); c = np.cumsum(p, 0); c = np.concatenate([c[k - 1:k], c[k:] - c[:-k]], 0); c2 = np.cumsum(c, 1); return np.concatenate([c2[:, k - 1:k], c2[:, k:] - c2[:, :-k]], 1) / k ** 2
ANG = 8; LEN = (1.5, 2.5, 4., 6., 9., 13., 18.)
CAND = [(0., 0.)] + [(l * math.cos(k * math.pi / ANG), l * math.sin(k * math.pi / ANG)) for l in LEN for k in range(ANG)]
def shifted(a, dx, dy):
    h, w = a.shape[:2]; y, x = np.mgrid[0:h, 0:w].astype(np.float32); return bil(a, x + dx, y + dy)
def smeared(a, m, step=1.0):
    n = max(1, int(math.ceil(math.hypot(*m) / step))); s = 0
    for k in range(n): e = (k + .5) / n - .5; s = s + shifted(a, m[0] * e, m[1] * e)
    return s / n
def smear_map(a, M, n=12):
    h, w = a.shape[:2]; y, x = np.mgrid[0:h, 0:w].astype(np.float32); s = 0
    for k in range(n): e = (k + .5) / n - .5; s = s + bil(a, x + M[..., 0] * e, y + M[..., 1] * e)
    return s / n
def fit_smear(a, W, ok, T, sigma=1.5, glob=.25):
    """the straight smear of W that gives a, a tile"""
    h, w = a.shape; nx, ny = -(-w // T), -(-h // T); Y, X = np.mgrid[0:h, 0:w]; idx = ((Y // T) * nx + X // T).ravel(); acc = lambda q: np.bincount(idx, q.ravel().astype(np.float64), nx * ny).reshape(ny, nx)
    n = acc(ok); C = []
    for m in CAND:
        d = a - smeared(W, m); C.append(acc(ok * d * d) - acc(ok * d) ** 2 / np.maximum(n, 1))
    C = np.stack(C, -1); S = gblur(C, sigma) + glob * C.mean((0, 1)); j = S.argmin(-1); return np.array(CAND, np.float32)[j], j, C.sum((0, 1))
def tiles_to(M, size, T, signed=False):
    h, w = size[1], size[0]; Y, X = np.mgrid[0:h, 0:w] + .5; return bil(M, X / T - .5, Y / T - .5)
def nearest(M, size, T):
    Y, X = np.mgrid[0:size[1], 0:size[0]]; return M[Y // T, X // T]
