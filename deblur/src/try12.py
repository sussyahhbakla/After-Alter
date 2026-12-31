import sys; sys.path.insert(0, "/home/user/tmp/deblur/lab/src")
from chain import *; import smearest as se; from try7 import cases; import moving; from try9 import true_smear, fit; from try6 import truth, err
def smear_tensor(SI, SN, scales=(1, 2, 4), eps=1e-9):
    """by the scale whose ratio is lowest"""
    best = np.zeros(SI.shape[:-2] + (3,)); br = np.full(SI.shape[:-2], .9)
    for si, s in enumerate(scales):
        a, b, d = np.moveaxis(SN[..., si, :], -1, 0); t = (a + d) * .02 + eps; a = a + t; d = d + t; A, B, D = np.moveaxis(SI[..., si, :], -1, 0); A = A + t; D = D + t
        det = a * d - b * b; tr = (A * d + D * a - 2 * B * b) / det; dt = (A * D - B * B) / det; r = tr / 2 - np.sqrt(np.maximum(tr * tr / 4 - dt, 0))
        ux, uy = -(B - r * b), (A - r * a); vx, vy = (D - r * d), -(B - r * b); k = (ux * ux + uy * uy) < (vx * vx + vy * vy); ux = np.where(k, vx, ux); uy = np.where(k, vy, uy); n = np.sqrt(ux * ux + uy * uy) + 1e-30; ux /= n; uy /= n
        l = se.length(r) * s; g = (r < .5) | (r < br) & (br > .5); br = np.where(g, r, br); best = np.where(g[..., None], np.stack([ux * ux, ux * uy, uy * uy], -1) * (l * l)[..., None], best)
    return best, br
def tensor_field(fr, k, sides, grid=(8, 5), sigma=1.):
    T = {i: se.tile_tensors(fr[i], (1, 2, 4), grid) for i in [k] + sides}; loc = {i: gblur0(T[i], sigma) / fr[i].var() for i in T}
    ref = loc[sides[0]] if len(sides) == 1 else np.minimum(loc[sides[0]], loc[sides[1]]); 
    if len(sides) > 1:  # the less sharp side, by trace
        q = [loc[i][..., 0] + loc[i][..., 2] for i in sides]; ref = np.where((q[0] < q[1])[..., None], loc[sides[0]], loc[sides[1]])
    return smear_tensor(loc[k], ref)
def field_at(M, size): 
    ny, nx = M.shape[:2]; Y, X = np.mgrid[0:size[1], 0:size[0]] + .5; return se.axis(bil(M, X * nx / size[0] - .5, Y * ny / size[1] - .5))
def exposure(I, N, grid=(8, 5), dead=.1):
    """brightness of N as I has it: gain and shift, none while it could be the content"""
    ty, tx = I.shape[0] // grid[1], I.shape[1] // grid[0]; a, b = (x[:ty * grid[1], :tx * grid[0]].reshape(grid[1], ty, grid[0], tx).mean((1, 3)) for x in (I, N))
    g = max(a.std(), 1e-3) / max(b.std(), 1e-3); g = float(np.exp(np.sign(np.log(g)) * max(0, abs(np.log(g)) - dead))); o = np.median(a - g * b); o = float(np.sign(o) * max(0, abs(o) - .01)); return g, o
def prepare(c, k, sides, texel, expo=True):
    I = L(c.frames[k]); s = .2 / max(I.std(), .02); nrm = lambda x, g=1., o=0.: (L(x) * g + o - I.mean()) * s + .5
    a = red(nrm(c.frames[k]), texel); size = (a.shape[1], a.shape[0]); M, r = tensor_field({i: L(c.frames[i]) for i in [k] + sides}, k, sides); m = field_at(M, size) / texel
    out = {}
    for nb in sides:
        g_, o_ = exposure(I, L(c.frames[nb])) if expo else (1., 0.); b0 = red(nrm(c.frames[nb], g_, o_), texel); b = smear_map(b0, m, 16); out[nb] = (b0, b)
    return a, size, m, out
if __name__ == '__main__':
    texel = 4; T = 8
    lst = [(n, Clip(n=4, bend=0., **k)) for n, k in cases] + [('move', moving.clip(n=4)), ('noisy', Clip(n=4, bend=0., jolts={2: (24, 10, .01)}, noise=.05))]
    for name, c in lst:
        W, H = c.W, c.H; F0 = truth(c, 2, 1); v, u = np.mgrid[0:H, 0:W] + .5; a, size, m, nbs = prepare(c, 2, [1, 3], texel); b0, b = nbs[1]
        print('%-6s true %s est %s' % (name, true_smear(c, 2)[270, 480].round(), (m[size[1] // 2, size[0] // 2] * texel).round()), end=' ')
        for tag, B, lu in (('sharp', b0, 0), ('matched', b, 0), ('matched+shift', b, 1)):
            ab, ba, _ = flows(a, B, texel, W, H, shift=lu); agree, tr, lo = confidence(a, ab, ba); conf = agree * tr ** 2 / (tr ** 2 + 4e-4 ** 2); t = Tiles(size, T); [t.fit(ab, conf, 4., tau) for tau in (None, 4., 2., 1., .5)]
            F = t.eval(u / texel, v / texel) * texel; w1, ok = warp(c.frames[1], F.astype(np.float32)); raw = np.sqrt(((ab * texel - red(F0, texel)) ** 2).sum(-1)); 
            print('| %s conf %.2f raw med %.2f wide %.2f px %.2f dB' % (tag, conf.mean(), np.median(raw[conf > .3]), err(F, F0), psnr(w1, c.sharp[2], 48)), end=' ')
            if name == 'move':
                fig = np.array([38.5, 13.8]); w = (slice(110, 135), slice(85, 130)); print(' figure: conf %.2f raw err %.2f' % (conf[w].mean(), np.median(np.sqrt(((ab[w] * texel - fig) ** 2).sum(-1))[conf[w] > .3])), end=' ')
        print(' expo %.3f %.3f' % exposure(L(c.frames[2]), L(c.frames[1])))
