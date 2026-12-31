"""Per tile affine motion by normal equations that know which way each texel can tell."""
from proto import *
def basis_sum(size, T, gxx, gxy, gyy, bx, by):
    """24 sums a tile, positions in tiles from its centre"""
    W, H = size; nx, ny = -(-W // T), -(-H // T); Y, X = np.mgrid[0:H, 0:W] + .5
    ti = (X / T).astype(int); tj = (Y / T).astype(int); x = X / T - (ti + .5); y = Y / T - (tj + .5); idx = (tj * nx + ti).ravel()
    acc = lambda a: np.bincount(idx, (a).ravel().astype(np.float64), nx * ny).reshape(ny, nx)
    ph = [np.ones_like(x), x, y, x * x, x * y, y * y]
    A = np.stack([acc(g * p) for g in (gxx, gxy, gyy) for p in ph], -1); b = np.stack([acc(r * p) for r in (bx, by) for p in ph[:3]], -1)
    return A, b
def shift(A, b, dx, dy):
    """sums about a point (-dx,-dy) tiles away: x -> x+dx"""
    o = []
    for k in range(3):
        n, x, y, xx, xy, yy = np.moveaxis(A[..., 6 * k:6 * k + 6], -1, 0)
        o += [n, x + dx * n, y + dy * n, xx + 2 * dx * x + dx * dx * n, xy + dx * y + dy * x + dx * dy * n, yy + 2 * dy * y + dy * dy * n]
    p = []
    for k in range(2):
        n, x, y = np.moveaxis(b[..., 3 * k:3 * k + 3], -1, 0); p += [n, x + dx * n, y + dy * n]
    return np.stack(o, -1), np.stack(p, -1)
def windowed(A, b, sigma):
    ny, nx = A.shape[:2]; R = int(np.ceil(2.5 * sigma)); PA = np.pad(A, ((R, R), (R, R), (0, 0))); Pb = np.pad(b, ((R, R), (R, R), (0, 0))); SA = 0; Sb = 0
    for q in range(-R, R + 1):
        for p in range(-R, R + 1):
            g = math.exp(-.5 * (p * p + q * q) / sigma ** 2); a_, b_ = shift(PA[R + q:R + q + ny, R + p:R + p + nx], Pb[R + q:R + q + ny, R + p:R + p + nx], p, q); SA = SA + g * a_; Sb = Sb + g * b_
    return SA, Sb
def full(A):
    """6x6 for unknowns u,ux,uy,v,vx,vy"""
    M = np.zeros(A.shape[:2] + (6, 6)); I = [[0, 1, 2], [1, 3, 4], [2, 4, 5]]
    for i in range(3):
        for j in range(3):
            M[..., i, j] = A[..., I[i][j]]; M[..., i, j + 3] = M[..., i + 3, j] = A[..., 6 + I[i][j]]; M[..., i + 3, j + 3] = A[..., 12 + I[i][j]]
    return M
def solve(A, b, m0, prior, lam, sigma, eps):
    """m0: where the sums were taken from (b is what is left there); prior model with strength lam (as so much texture, all ways)"""
    M = full(A); q = np.array([1, .5, .5, 1, .5, .5]) ; q = np.array([1, sigma ** 2, sigma ** 2] * 2)
    P = np.stack([prior[..., i] for i in (0, 2, 3, 1, 4, 5)], -1); X0 = np.stack([m0[..., i] for i in (0, 2, 3, 1, 4, 5)], -1)
    for i in range(6): M[..., i, i] += lam * q[i] + eps
    r = b + lam * q * (P - X0)
    d = np.linalg.solve(M, r[..., None])[..., 0]; X = X0 + d
    return np.stack([X[..., i] for i in (0, 3, 1, 2, 4, 5)], -1)
def grads(a):
    p = np.pad(a, 1, mode='edge'); return (p[1:-1, 2:] - p[1:-1, :-2]) * .5, (p[2:, 1:-1] - p[:-2, 1:-1]) * .5
def from_flow(size, T, a, flow, agree, sigma, taus=(None, 4., 2., 1., .5), m=None, prior=None, lam=1e-4, sat=None):
    gx, gy = grads(a); xx, xy, yy = (gblur0(q, 1.) for q in (gx * gx, gx * gy, gy * gy))
    if sat: k = 1 / (xx + yy + sat); xx, xy, yy = xx * k, xy * k, yy * k
    W, H = size; Y, X = np.mgrid[0:H, 0:W] + .5
    t = Tiles(size, T); t.m = np.zeros((t.n[1], t.n[0], 6)) if m is None else m.copy(); base = np.zeros_like(t.m) if prior is None else prior
    for tau in taus:
        r = flow - t.eval(X, Y); w = agree if tau is None else agree / (1 + ((xx * r[..., 0] ** 2 + 2 * xy * r[..., 0] * r[..., 1] + yy * r[..., 1] ** 2) / (xx + yy + 1e-6)) / tau ** 2) ** 2
        A, b = basis_sum(size, T, w * xx, w * xy, w * yy, w * (xx * r[..., 0] + xy * r[..., 1]), w * (xy * r[..., 0] + yy * r[..., 1]))
        SA, Sb = windowed(A, b, sigma); t.m = solve(SA, Sb, t.m, base, lam, sigma, 1e-9)
    return t
def direct(size, T, a, n, t, sigma, iters=3, prior=None, lam=1e-4, k=.02, sat=None):
    """refines on the brightness itself; a: smeared, n: sharp"""
    W, H = size; Y, X = np.mgrid[0:H, 0:W] + .5; gax, gay = grads(a); gnx, gny = grads(n); out = Tiles(size, T); out.m = t.m.copy(); base = t.m if prior is None else prior
    for it in range(iters):
        f = out.eval(X, Y); x, y = X - .5 + f[..., 0], Y - .5 + f[..., 1]; ok = (x > 1) & (y > 1) & (x < W - 2) & (y < H - 2)
        wn = bil(n, x, y); gx = .5 * (bil(gnx, x, y) + gax); gy = .5 * (bil(gny, x, y) + gay); r = a - wn
        w = ok / (1 + (r / k) ** 2) ** 1
        if sat: w = w / (gblur0(gx * gx + gy * gy, 1.) + sat)
        A, b = basis_sum(size, T, w * gx * gx, w * gx * gy, w * gy * gy, w * gx * r, w * gy * r)
        SA, Sb = windowed(A, b, sigma); out.m = solve(SA, Sb, out.m, base, lam, sigma, 1e-9)
    return out
