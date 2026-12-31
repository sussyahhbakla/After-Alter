import sys; sys.path.insert(0, "/home/user/tmp/deblur/lab/src")
from q3 import *; from scene import save
T = {x[0]: x for x in twelve()}; out = []
for tag, L_ in (('none', Lab2(strokes=0, nudges=0)), ('s1 .5 .8', Lab2(reps=corr(1., .5, .8))), ('s1 .8 .95', Lab2(reps=corr(1., .8, .95))), ('s2 .8 .95', Lab2(reps=corr(2., .8, .95)))):
    r = []
    for n in ('move', 'tight', 'soft', 'noisy', 'huge'):
        _, fr, sh = T[n]; i = {}; o = np.clip(L_.clip(fr, 2, reach=1, info=i)[..., :3], 0, 1); s = score(fr[2], o, sh[2]); r.append('%s %.4f %.1f/%.0f' % (n, s[2], s[0], s[1]))
        if n == 'move' and tag != 's1 .8 .95':
            a = np.abs(fr[2] - sh[2]).mean(-1); b = np.abs(o - sh[2]).mean(-1); w = np.clip((b - a) * 4, 0, 1); g = np.clip((a - b) * 4, 0, 1); f = i['fits']; t = f[..., 0] + (1 - f[..., 0]) * f[..., 1]; t = np.repeat(np.repeat(t, 4, 0), 4, 1)[:540, :960]; out.append(np.concatenate([o, np.stack([w, g, t * .3], -1)], 1))
    print(tag, ' | '.join(r), flush=True)
_, fr, sh = T['move']; out.append(np.concatenate([fr[2], sh[2]], 1)); save('/home/user/tmp/deblur/lab/out/move.png', np.concatenate(out, 0)[::2, ::2])
