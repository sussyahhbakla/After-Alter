import sys; sys.path.insert(0, "/home/user/tmp/deblur/lab/src")
from r15 import *
from r8 import centred
from made import *
def told(shape='t * t', kappa='0.3', within=True):
    r = [
 # the smear of what is inside only
 ('''        let at = q + m * ((f32(i) + 0.5) / f32(taps) - 0.5);
        if long { sum += small(part, at, size); } else { sum += small_sharp(part, at, size); }
    }
    return max(sum / f32(taps), vec4f(0.0));
''', '''        let at = q + m * ((f32(i) + 0.5) / f32(taps) - 0.5);
        if any(at < vec2f(0.0)) || any(at > vec2f(size)) { continue; }
        n += 1.0;
        if long { sum += small(part, at, size); } else { sum += small_sharp(part, at, size); }
    }
    if n == 0.0 { return max(small(part, q, size), vec4f(0.0)); }
    return max(sum / n, vec4f(0.0));
'''), ('''    var sum = vec4f(0.0);
    for (var i = 0; i < taps; i++) {
        let at = q + m''', '''    var sum = vec4f(0.0);
    var n = 0.0;
    for (var i = 0; i < taps; i++) {
        let at = q + m''')] if within else []
    r += [
 ('''    let whole = all(inside > 0.5 * abs(m));
''', '''    let beyond = (0.5 * abs(m) - inside) / max(abs(m), vec2f(1e-3));
    let t = saturate(1.0 - 2.0 * max(max(beyond.x, beyond.y), 0.0));
    let told = %s;
''' % shape),
 # packed for the lab: whole number of 1/64 and the rest
 ('''    textureStore(out, cell, vec4f(seen(sharp, gain), select(-there, there, whole)));
''', '''    textureStore(out, cell, vec4f(seen(sharp, gain), floor(told * 63.0 + 0.5) + 0.5 * there));
'''),
 ('''        let there = max(textureLoad(t0, cell, 0).a, 0.0);
''', '''        let both = textureLoad(t0, cell, 0).a;
        let there = floor(both) / 63.0 * 2.0 * fract(both);
'''),
 ('''    let there = abs(textureLoad(t0, cell, 0).a);
''', '''    let there = 2.0 * fract(textureLoad(t0, cell, 0).a);
'''),
 ('''            let w = abs(c.a) * exp(-r / 18.0);
''', '''            let is = 2.0 * fract(c.a);
            let w = is * exp(-r / 18.0);
'''),
 ('''            if c.a > 0.0 && max(abs(x), abs(y)) <= 4 {
''', '''            if max(abs(x), abs(y)) <= 4 {
'''),
 ('''                off += c.a * exp(-r / 4.5) * vec2f(dot(e, e), 1.0);
''', '''                let v = floor(c.a) / 63.0;
                off += is * exp(-r / 4.5) * vec2f(v * dot(e, e), mix(%s, 1.0, v));
''' % kappa)]
    return r
def with_(reps):
    keep = wg2.NEW; wg2.NEW = REPO; l = Lab2(reps=reps); wg2.NEW = keep; return l
def centres(labs, method=1):
    s = Made(); sh = s.shot((0, 0, 0), (0, 0, 0)); C = []
    for by, t in (((31, -17), .02), ((-9, 13), 0.), ((12, 25), 0.)):
        fr = [sh] * 5; fr[2] = s.shot(*way((0, 0, 0), by, t)); C.append(('made %s' % (by,), fr, sh, 16))
    for j, t in (((31, -17), .02), ((-9, 13), 0.), ((60, 0), 0.), ((8, 3), .01)):
        c = centred(j, t); C.append(('wall %s' % (j,), c.frames, c.sharp[2], 40))
    print('%-14s' % '', ' '.join('%-15s' % c[0] for c in C)); print('%-14s' % 'smeared', ' '.join('%.4f %.4f  ' % rimband(c[1][2], c[2], c[3]) for c in C))
    for n, l in labs: print('%-14s' % n, ' '.join('%.4f %.4f  ' % rimband(np.clip(l.clip(c[1], 2, reach=1, method=method)[..., :3], 0, 1), c[2], c[3]) for c in C), flush=True)
NAMES = ('big', 'mid', 'small', 'roll', 'soft', 'huge', 'flick', 'move', 'noisy', '3px', 'tight')
def twelves(labs, T, names=NAMES, method=1):
    D = {x[0]: x for x in T}; print('%-14s' % ('rim/inside, %d' % method), ' '.join('%-13s' % n for n in names)); print('%-14s' % 'smeared', ' '.join('%.4f/%.4f' % rimband(D[n][1][2], D[n][2][2], 40) for n in names))
    for t, l in labs: print('%-14s' % t, ' '.join('%.4f/%.4f' % rimband(np.clip(l.clip(D[n][1], 2, reach=1, method=method)[..., :3], 0, 1), D[n][2][2], 40) for n in names), flush=True)
if __name__ == '__main__':
    A = [('before', made_of('/home/user/tmp/deblur/lab/wgsl/new/old_rim.wgsl')), ('now', with_([])), ('t2 .3', with_(told())), ('t2 .1', with_(told(kappa='0.1'))), ('t2 1', with_(told(kappa='1.0'))), ('t .3', with_(told('t'))), ('t4 .3', with_(told('t * t * t * t')))]
    centres(A[1:]); T = twelve(); twelves(A, T); twelves(A, T, method=2)
