import sys; sys.path.insert(0, "/home/user/tmp/deblur/lab/src")
from r15 import *
if __name__ == '__main__':
    old = made_of('/home/user/tmp/deblur/lab/wgsl/new/old_rim.wgsl'); new = made_of(REPO); _, fr, sh = {x[0]: x for x in twelve()}['soft']
    o, n = [np.clip(l.clip(fr, 2, reach=1, method=2)[..., :3], 0, 1) for l in (old, new)]
    d = ((n - sh[2]) ** 2 - (o - sh[2]) ** 2).mean(-1); H, W = d.shape; B = 60
    b = [(d[y:y + B, x:x + B].sum(), y, x) for y in range(0, H - B + 1, 20) for x in range(0, W - B + 1, 20)]; b.sort(reverse=True); print(b[:6], 'best', b[-3:])
    out = []
    used = []
    for v, y, x in b:
        if any(abs(y - yy) < 80 and abs(x - xx) < 80 for yy, xx in used): continue
        used.append((y, x)); y0 = min(max(y - 30, 0), H - 120); x0 = min(max(x - 30, 0), W - 120); c = lambda a: np.repeat(np.repeat(a[y0:y0 + 120, x0:x0 + 120], 3, 0), 3, 1); out.append(np.concatenate([c(a) for a in (fr[2], o, n, sh[2])], 1)); print(y0, x0)
        if len(out) == 3: break
    save('/home/user/tmp/deblur/lab/out/soft.png', np.concatenate(out, 0))
