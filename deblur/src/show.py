import sys; sys.path.insert(0, "/home/user/tmp/deblur/lab/src"); from vary import *
from PIL import Image
def u8(a): return Image.fromarray((np.clip(a, 0, 1) * 255 + .5).astype(np.uint8))
def sheet(path, rows):
    h, w = rows[0][0].shape[:2]; im = Image.new('RGB', (w * len(rows[0]), h * len(rows)))
    for y, r in enumerate(rows):
        for x, a in enumerate(r): im.paste(u8(a), (w * x, h * y))
    im.save(path)
if __name__ == '__main__':
    data = {d[0]: d for d in have3()}; lab = variant()
    for n in sys.argv[1:]:
        _, fr, sh = data[n]; i = {}; o = lab.clip(fr, 2, reach=1, info=i)[..., :3]; oh = lab.clip(fr, 2, reach=1, method=2)[..., :3]; f = np.repeat(np.repeat(i['fits'], i['coarse'], 0), i['coarse'], 1)[:fr[2].shape[0], :fr[2].shape[1]]
        t = np.stack([f[..., 0], f[..., 1], np.zeros_like(f[..., 0])], -1)
        sheet('/home/user/tmp/deblur/lab/out/w_%s.png' % n, [[fr[2], sh[2]], [o, oh], [t, np.abs(o - sh[2]) * 4]]); print(n)
