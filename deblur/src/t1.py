import sys; sys.path.insert(0, "/home/user/tmp/deblur/lab/src")
from wg import *; from v3 import have3
lab = Lab(); data = have3(); print('%-14s' % 'smeared', ' '.join('%13.4f' % np.sqrt(((d[1][2] - d[2][2]) ** 2).mean()) for d in data))
table(lab, [('standard', {}), ('high', dict(method=2))], data)
for n, fr, sh in data: i = {}; lab.clip(fr, 2, reach=1, info=i); print(n, 'amount, frames, hollow', i['state'][0].round(3), 'gains mean stretch', i['state'][1].round(3))
for n, fr, sh in data[:4]: i = {}; o = lab.clip(fr, 1, reach=1, info=i); print(n, 'sharp frame: amount', i['state'][0].round(3), 'changed', np.abs(o[..., :3] - fr[1].astype(np.float16)).max())
