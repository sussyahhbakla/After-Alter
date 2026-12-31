import sys; sys.path.insert(0, "/home/user/tmp/deblur/lab/src")
from r11 import *
def feather(F): return share(.1) + [
('''        trust.y *= 1.0 - trust.x;
        trust *= state[0].x * min(u.look.y, 1.0);
    }
    var change = vec4f(0.0);
''', '''    }
    var change = vec4f(0.0);
    var left = 1.0;
'''),
('''        // (Beyond its edges `sharp_at` goes on with the last pixel.)
        let inside = min(source_at, vec2f(u.area.zw) - source_at);
        let weight = trust[source] * there * saturate(min(inside.x, inside.y) + 0.5);
        if weight <= 0.0 { continue; }
''', '''        let size = vec2f(u.area.zw);
        let inside = vec4f(source_at, size - source_at);
        let strip = clamp(vec4f(p, size - p) - inside, vec4f(0.0), vec4f(%s * f32(u.steps.x)));
        let near = saturate((inside + 0.5) / (strip + 1.0));
        let weight = left * trust[source] * there * min(min(near.x, near.y), min(near.z, near.w));
        if weight <= 0.0 { continue; }
        left -= weight;
''' % F),
('''        change += weight * (vec4f(brought, alpha) - finite(own));
''', '''        change += state[0].x * min(u.look.y, 1.0) * weight * (vec4f(brought, alpha) - finite(own));
''')]
def crop(a): return np.repeat(np.repeat(a, 2, 0), 2, 1)
if __name__ == '__main__':
    LAB = [('.1', Lab2(reps=share(.1)))] + [('F %g' % F, Lab2(reps=feather('%.1f' % F))) for F in (0, 1, 2, 4)]
    centres([LAB[0], LAB[3]])
    T = twelve(); rows(LAB, T, ('big', 'mid', 'small', 'roll', 'soft', 'huge')); rows(LAB, T, ('flick', 'move', 'noisy', '3px', '1.6px', 'tight'))
    c = Clip(n=4, path=lambda t: (1200., 760., 0., 1.), bend=0., jolts={2: (40, 10, 0)}); H, W = c.frames[0].shape[:2]
    ims = [c.frames[2]] + [np.clip(l.clip(c.frames, 2, reach=1)[..., :3], 0, 1) for _, l in LAB[1:]] + [c.sharp[2]]
    save('/home/user/tmp/deblur/lab/out/feather.png', np.concatenate([np.concatenate([crop(a[40:270, -150:]) for a in ims[:3]], 1), np.concatenate([crop(a[40:270, -150:]) for a in ims[3:]], 1)], 0))
