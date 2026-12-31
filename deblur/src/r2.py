import sys; sys.path.insert(0, "/home/user/tmp/deblur/lab/src")
from r1 import *
from scene import save
T = {x[0]: x for x in twelve()}; a, b = Lab2(), Lab2(reps=rim())
for n in ('big', 'roll'):
    _, fr, sh = T[n]; o = [np.clip(l.clip(fr, 2, reach=1)[..., :3], 0, 1) for l in (a, b)]
    save('/home/user/tmp/deblur/lab/out/rim_%s.png' % n, np.concatenate([np.concatenate([fr[2], o[0]], 1), np.concatenate([o[1], sh[2]], 1)], 0))
