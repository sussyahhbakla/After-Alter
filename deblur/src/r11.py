import sys; sys.path.insert(0, "/home/user/tmp/deblur/lab/src")
from r10 import *
def share(c, p=1): return [('''        let w = min(mine.z, other.w) / (odd * odd);
''', '''        let m = abs(smear_at((vec2f(cell) + 0.5) * step)) / step;
        let beyond = (0.5 * m - min(q, vec2f(size) - q)) / max(m, vec2f(1e-3));
        let whole = saturate(1.0 - max(max(beyond.x, beyond.y), 0.0) / %g);
        let w = %s * min(mine.z, other.w) / (odd * odd);
''' % (c, ' * '.join(['whole'] * p)))]
LAB = [('nudge', Lab2(reps=NUDGE)), ('.1', Lab2(reps=share(.1))), ('.2', Lab2(reps=share(.2))), ('.35', Lab2(reps=share(.35))), ('.5 sq', Lab2(reps=share(.5, 2)))]
if __name__ == '__main__':
    centres(LAB)
    T = twelve(); rows(LAB, T, ('big', 'roll', 'soft', 'huge', 'noisy', 'tight'))
