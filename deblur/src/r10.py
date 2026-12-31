import sys; sys.path.insert(0, "/home/user/tmp/deblur/lab/src")
from r9 import *
AGREE = [('''    if any(q < vec2f(0.5)) || any(q > vec2f(size) - 0.5) { sure = 0.0; }
''', '''    let m = smear_at((vec2f(cell) + 0.5) * f32(u.steps.y)) / f32(u.steps.y);
    let reach = max(vec2f(0.5), 0.5 * abs(m));
    if any(q < reach) || any(q > vec2f(size) - reach) { sure = 0.0; }
''')]
NUDGE = [('''        if any(q < vec2f(1.5)) || any(q > vec2f(size) - 1.5) { continue; }
        let mine = textureLoad(t0, cell, 0);
''', '''        let reach = 0.5 * abs(smear_at((vec2f(cell) + 0.5) * step)) / step + 1.5;
        if any(q < reach) || any(q > vec2f(size) - reach) { continue; }
        let mine = textureLoad(t0, cell, 0);
''')]
LAB = [('now', Lab2()), ('agree', Lab2(reps=AGREE)), ('nudge', Lab2(reps=NUDGE)), ('both', Lab2(reps=AGREE + NUDGE))]
def rimband(a, sh, b):
    f = (a - sh) ** 2; g = f[b:-b, b:-b]; return float(np.sqrt((f.sum() - g.sum()) / (f.size - g.size))), float(np.sqrt(g.mean()))
def centres(labs):
    s = Made(); sh = s.shot((0, 0, 0), (0, 0, 0)); C = []
    for by, t in (((31, -17), .02), ((-9, 13), 0.), ((12, 25), 0.)):
        fr = [sh] * 5; fr[2] = s.shot(*way((0, 0, 0), by, t)); C.append(('made %s' % (by,), fr, sh, 16))
    for j, t in (((31, -17), .02), ((-9, 13), 0.), ((60, 0), 0.), ((8, 3), .01)):
        c = centred(j, t); C.append(('wall %s' % (j,), c.frames, c.sharp[2], 40))
    print('%-14s' % '', ' '.join('%-22s' % c[0] for c in C)); print('%-14s' % 'smeared', ' '.join('%.4f %.4f         ' % rimband(c[1][2], c[2], c[3]) for c in C))
    for n, l in labs: print('%-14s' % n, ' '.join('%.4f %.4f         ' % rimband(np.clip(l.clip(c[1], 2, reach=1)[..., :3], 0, 1), c[2], c[3]) for c in C))
if __name__ == '__main__':
    centres(LAB)
    T = twelve(); rows(LAB, T, ('big', 'mid', 'small', 'roll', 'soft', 'huge')); rows(LAB, T, ('flick', 'move', 'noisy', '3px', '1.6px', 'tight'))
