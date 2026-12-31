import sys; sys.path.insert(0, "/home/user/tmp/deblur/lab/src")
from p7 import *; from wg2 import *
from scene import load
d = {x[0]: x for x in twelve()}; brick = np.repeat((load('brick.png', (960, 960))[:540]), 1, 0); grass = load('grass.png', (960, 960))[:540]; hub = load('hubble_deep_field.jpg', (960, 838))[:540]
NOG = ('        let w = smoothstep(0.5, 0.8, alike);', '        let w = 1.0;')
cases = []
for a in ('big', 'mid', 'roll', 'tight'):
    fr, sh = d[a][1], d[a][2]
    for n, o in (('soft', d['soft'][1][1]), ('brick', brick), ('grass', grass), ('hubble', hub)):
        for side in (0, 1): f = list(fr); f[1 if side == 0 else 3] = np.asarray(o, np.float32)[..., :3]; cases.append((a + '/' + n + '/' + str(side), f, sh))
rows = {}
for tag, L_ in (('none', Lab2(strokes=0, nudges=0)), ('no guard', Lab2(reps=[NOG])), ('new', Lab2())):
    for n, fr, sh in cases:
        i = {}; o = np.clip(L_.clip(fr, 2, reach=1, info=i)[..., :3], 0, 1); s = score(fr[2], o, sh[2]); rows.setdefault(n, [np.sqrt(((fr[2] - sh[2]) ** 2).mean()), i['state'][0].round(2).tolist()]).append('%.4f %.1f' % (s[2], s[0]))
for n, r in rows.items(): print('%-16s' % n, 'smeared %.4f' % r[0], 'amount, frames', r[1], ' none | no guard | new:', ' | '.join(r[2:]))
