import sys; sys.path.insert(0, "/home/user/tmp/deblur/lab/src")
from r17 import *
if __name__ == '__main__':
    T = {x[0]: x for x in twelve()}; _, fr, sh = T['soft']; l = with_([])
    info = {}; o = l.clip(fr, 2, reach=1, method=2, info=info)[..., :3]
    st = info['state']; f = info['fields']; print('grid', info['cg'], info['fg'], 'coarse', info['coarse'], 'fine', info['fine'], 'fields', f)
    # smear at the fields of the smear: state[SMEARS + 8*y + x]
    print('head', st[0], st[1])
    sm = st[2:66].reshape(8, 8, 4); 
    def line(t):
        a, b, c = t[:3]; d = np.hypot((a - c) / 2, b); l1 = (a + c) / 2 + d; th = .5 * np.arctan2(2 * b, a - c); return np.sqrt(max(l1, 0)) * np.array([np.cos(th), np.sin(th)])
    for y in range(3): print('smear', ' '.join('(%5.1f %5.1f)' % tuple(line(sm[y, x])) for x in range(8)))
    base = 66
    def mot(src, x, y): a = st[base + 12 * (f[0] * f[1] * src + f[0] * y + x) + 5]; return a[:2]
    for src in (0, 1):
        for y in range(3): print('src', src, 'row', y, ' '.join('(%5.1f %5.1f)' % tuple(mot(src, x, y)) for x in range(0, min(f[0], 10))))
    x = 120
    print('column 120, green: row, smeared, mended, truth, frame before, frame after'); 
    for r in range(0, 26): print(r, *['%.3f' % v for v in (fr[2][r, x, 1], o[r, x, 1], sh[2][r, x, 1], fr[1][r, x, 1], fr[3][r, x, 1])])
    print('fits', np.round(info['fits'][:6, x // info['coarse'], :2], 2).tolist())
