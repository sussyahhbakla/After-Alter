import sys; sys.path.insert(0, "/home/user/tmp/deblur/lab/src")
from p7 import *; from wg2 import *; from scene import load
def corr(sigma=2., lo=.5, hi=.8):
    return [
 ('''    textureStore(out, right, vec4f(here - other, there));''', '''    textureStore(out, right, vec4f(here - other, fx_luma(here)));'''),
 ('''    var c = vec4f(0.0);
    if go && all(cell < u.grid.xy) {
        c = textureLoad(t0, cell + vec2i(u.grid.x, 0), 0);
        c = vec4f(c.rgb * c.a, c.a);
    }
    parts[0][i] = c;
    workgroupBarrier();
    if go && i == 0u { state[field(i32(u.flags.y), at) + LOW] = summed(0u); }''', '''    var c = vec4f(0.0);
    var d = vec4f(0.0);
    var e = vec4f(0.0);
    if go && all(cell < u.grid.xy) {
        c = textureLoad(t0, cell + vec2i(u.grid.x, 0), 0);
        let there = textureLoad(t0, cell, 0).a;
        let x = c.a;
        let y = c.a - fx_luma(c.rgb);
        c = there * vec4f(c.rgb, 1.0);
        d = there * vec4f(x, y, x * x, y * y);
        e = vec4f(there * x * y, 0.0, 0.0, 0.0);
    }
    parts[0][i] = c;
    parts[1][i] = d;
    parts[2][i] = e;
    workgroupBarrier();
    if go && i < 3u { state[field(i32(u.flags.y), at) + select(LOW, i32(i) - 1, i > 0u)] = summed(i); }'''),
 ('''    state[field(source, at) + EVEN] = vec4f(c.rgb / max(c.a, 1e-3), 0.0);''', '''    let n = max(around(source, at, LOW, %r).a, 1e-3);
    let d = around(source, at, 0, %r);
    let e = around(source, at, 1, %r);
    let each = max(d.zw - d.xy * d.xy / n, vec2f(1e-7 * n));
    let alike = (e.x - d.x * d.y / n) / sqrt(each.x * each.y);
    state[field(source, at) + EVEN] = vec4f(c.rgb / max(c.a, 1e-3), smoothstep(%r, %r, alike));''' % (sigma, sigma, sigma, lo, hi)),
 ('''    let low = between_fields(i32(u.flags.y), EVEN, (vec2f(cell) + 0.5) / 8.0).rgb;''', '''    let region = between_fields(i32(u.flags.y), EVEN, (vec2f(cell) + 0.5) / 8.0);
    let low = region.rgb;'''),
 ('''                off += d.a * exp(-r / 4.5) * vec2f(dot(e, e), 1.0);''', '''                off += c.a * exp(-r / 4.5) * vec2f(dot(e, e), 1.0);'''),
 ('''    let trust = 1.0 - smoothstep(limit, 2.0 * limit, wrong);''', '''    let trust = region.w * (1.0 - smoothstep(limit, 2.0 * limit, wrong));''')]
def foreign():
    d = {x[0]: x for x in twelve()}; brick = load('brick.png', (960, 960))[:540]; grass = load('grass.png', (960, 960))[:540]; hub = load('hubble_deep_field.jpg', (960, 838))[:540]; cases = []
    for a in ('big', 'mid', 'roll', 'tight'):
        fr, sh = d[a][1], d[a][2]
        for n, o in (('soft', d['soft'][1][1]), ('brick', brick), ('grass', grass), ('hubble', hub)): f = list(fr); f[1] = np.asarray(o, np.float32)[..., :3]; cases.append((a + '/' + n, f, sh))
    return cases
if __name__ == '__main__':
    F = foreign(); T = twelve(); rows = [('new', Lab2())] + [('corr %g %g %g' % c, Lab2(reps=corr(*c))) for c in ((2., .5, .8), (2., .7, .9), (3., .5, .8), (1., .5, .8))]
    for data in (T, F):
        print('%-14s' % '', ' '.join('%-12s' % d[0] for d in data))
        for tag, L_ in rows:
            r = []
            for n, fr, sh in data: i = {}; o = np.clip(L_.clip(fr, 2, reach=1, info=i)[..., :3], 0, 1); s = score(fr[2], o, sh[2]); f = i['fits']; r.append('%.4f %4.1f ' % (s[2], s[0]))
            print('%-14s' % tag, ' '.join('%-12s' % x for x in r), flush=True)
