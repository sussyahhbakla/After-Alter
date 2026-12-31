import sys; sys.path.insert(0, "/home/user/tmp/deblur/lab/src")
from r1 import *
import q3
def half(r): return [(a, b.replace('saturate(min(room.x, room.y))', 'saturate(min(room.x, room.y) + 0.5)')) for a, b in r]
LIGHTS = [('''            let q = (p + motion(source, 1, p / field_size())) / f32(u.steps.x);
            let a = textureLoad(t0, cell, 0);
            let b = small(1 + source, q, size);
            mine = trust * a;
            theirs = trust * vec4f(b.rgb * a.a / max(b.a, 1e-3), 0.0);
''', '''            let q = (p + motion(source, 1, p / field_size())) / f32(u.steps.x);
            let a = textureLoad(t0, cell, 0);
            let b = small(1 + source, q, size);
            let whole = all(min(q, vec2f(size) - q) > 0.5 * abs(smear_at(p)) / f32(u.steps.x));
            let w = select(0.01, 1.0, whole) * trust;
            mine = w * a;
            theirs = w * vec4f(b.rgb * a.a / max(b.a, 1e-3), 0.0);
''')]
if __name__ == '__main__':
    T = twelve(); A = [('now', Lab2()), ('rim', Lab2(reps=rim())), ('rim +.5', Lab2(reps=half(rim()))), ('and lights', Lab2(reps=half(rim()) + LIGHTS))]
    rows(A, T, ('big', 'mid', 'small', 'roll', 'soft', 'huge')); rows(A, T, ('flick', 'move', 'noisy', '3px', '1.6px', 'tight')); F = q3.foreign()
    for i in range(0, len(F), 6): rows(A[:1] + A[2:], F[i:i + 6])
