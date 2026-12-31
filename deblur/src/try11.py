import sys; sys.path.insert(0, "/home/user/tmp/deblur/lab/src")
from chain import *; import moving
c = moving.clip(); W, H = c.W, c.H; texel = 4
I = L(c.frames[2]); k = .2 / I.std(); nrm = lambda x: (L(x) - I.mean()) * k + .5; a = red(nrm(c.frames[2]), texel); size = (a.shape[1], a.shape[0])
p2, p1 = c.pose(2, 0., 2), c.pose(1, 0., 1); d = np.array([p2[0] - p1[0], p2[1] - p1[1]]); print('bg should be', d, 'figure', 1.6 * d - np.array([3, 0]))
b = red(nrm(c.frames[1]), texel); ab, ba, _ = flows(a, b, texel, W, H); agree, tr, lo = confidence(a, ab, ba); conf = agree * tr ** 2 / (tr ** 2 + 4e-4 ** 2)
for y in range(110, 540, 32):
    print('%3d' % y, ' '.join('%4d,%3d(%.1f)' % (*(np.median(ab[y // 4:y // 4 + 8, x // 4:x // 4 + 8], (0, 1)) * 4), conf[y // 4:y // 4 + 8, x // 4:x // 4 + 8].mean()) for x in range(300, 700, 32)))
import numpy as np
S = red(nrm(c.sharp[2]), texel); ab, ba, _ = flows(S, b, texel, W, H); agree, tr, lo = confidence(S, ab, ba); conf = agree * tr ** 2 / (tr ** 2 + 4e-4 ** 2); print('from the sharp frame')
for y in range(110, 540, 32):
    print('%3d' % y, ' '.join('%4d,%3d(%.1f)' % (*(np.median(ab[y // 4:y // 4 + 8, x // 4:x // 4 + 8], (0, 1)) * 4), conf[y // 4:y // 4 + 8, x // 4:x // 4 + 8].mean()) for x in range(300, 700, 32)))
