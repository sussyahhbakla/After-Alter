import sys; sys.path.insert(0, "/home/user/tmp/deblur/lab/src")
from r0 import *
def rim(told='whole > 0.0', near='smoothstep(0.0, 0.5, min(inside.x, inside.y))', far='1.0', window=4, pixel=True):
    r = [
 ('''    let inside = min(q, vec2f(size) - q);
    let edge = clamp(0.5 * length(m), 0.5, 4.0);
    var there = smoothstep(0.75, 0.75 + edge, min(inside.x, inside.y));
''', '''    let inside = min(q, vec2f(size) - q);
    let within = inside - 0.5 * abs(m);
    let whole = min(within.x, within.y);
    var there = %s;
''' % near),
 ('''    textureStore(out, cell, vec4f(seen(sharp, gain), there));
''', '''    textureStore(out, cell, vec4f(seen(sharp, gain), select(-there, there, %s)));
''' % told),
 ('''        let there = textureLoad(t0, cell, 0).a;
        let d = textureLoad(t0, cell + vec2i(u.grid.x, 0), 0);
''', '''        let there = max(textureLoad(t0, cell, 0).a, 0.0);
        let d = textureLoad(t0, cell + vec2i(u.grid.x, 0), 0);
'''),
 ('''    let there = textureLoad(t0, cell, 0).a;
    if there <= 0.0 {''', '''    let there = abs(textureLoad(t0, cell, 0).a);
    if there <= 0.0 {'''),
 ('''            let w = c.a * exp(-r / 18.0);
            mean += w * vec4f(c.rgb, 1.0);''', '''            let w = abs(c.a) * exp(-r / 18.0);
            mean += w * vec4f(c.rgb, 1.0);'''),
 ('''            if max(abs(x), abs(y)) <= 4 {''', '''            if c.a > 0.0 && max(abs(x), abs(y)) <= %d {''' % window),
 ('''    let wrong = sqrt(off.x / off.y / 1.5) * state[1].w;
''', '''    let wrong = sqrt(off.x / max(off.y, 1e-30) / 1.5) * state[1].w;
'''),
 ('''    let trust = region.a * (1.0 - smoothstep(limit, 2.0 * limit, wrong));
''', '''    let trust = region.a * select(1.0 - smoothstep(limit, 2.0 * limit, wrong), %s, off.y <= 0.0);
''' % far)]
    if pixel: r += [('''        let there = mix(smoothstep(0.25, 0.75, c.a / max(own.a, 1e-3)), 1.0, state[0].w);
        let weight = trust[source] * there;
''', '''        let there = mix(smoothstep(0.25, 0.75, c.a / max(own.a, 1e-3)), 1.0, state[0].w);
        let room = min(source_at, vec2f(u.area.zw) - source_at);
        let weight = trust[source] * there * saturate(min(room.x, room.y));
''')]
    return r
if __name__ == '__main__':
    T = twelve(); A = [('now', Lab2()), ('rim 4', Lab2(reps=rim())), ('rim 6', Lab2(reps=rim(window=6))), ('rim 6, far 0', Lab2(reps=rim(window=6, far='0.0'))), ('half told', Lab2(reps=rim(window=6, told='min((inside - 0.25 * abs(m)).x, (inside - 0.25 * abs(m)).y) > 0.0')))]
    rows(A, T, ('big', 'mid', 'small', 'roll', 'soft', 'huge')); rows(A, T, ('flick', 'move', 'noisy', '3px', '1.6px', 'tight'))
