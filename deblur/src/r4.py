import sys; sys.path.insert(0, "/home/user/tmp/deblur/lab/src")
from r3 import *
from scene import save
T = {x[0]: x for x in twelve()}; a, b = Lab2(), Lab2(reps=half(rim())); up = lambda x: np.repeat(np.repeat(x, 3, 0), 3, 1)
out = []
for n in ('big', 'roll'):
    _, fr, sh = T[n]; o = [np.clip(l.clip(fr, 2, reach=1)[..., :3], 0, 1) for l in (a, b)]
    out.append(np.concatenate([up(x[:180, -200:]) for x in (o[0], o[1], sh[2])], 1))
save('/home/user/tmp/deblur/lab/out/rimc.png', np.concatenate(out, 0))
