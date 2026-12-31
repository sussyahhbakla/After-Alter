import sys; sys.path.insert(0, "/home/user/tmp/deblur/lab/src")
from stroke import *
import stroke
clips = make(['mid', 'small', 'roll', 'three', 'bent']); print('%-16s' % '', ' '.join('%-26s' % n for n in clips))
P2 = ('sssnnn', 'nnn')
OLD = '''    var sum = vec4f(0.0);
    for (var i = 0; i < TAPS; i++) {
        sum += small(part, q + m * ((f32(i) + 0.5) / f32(TAPS) - 0.5), size);
    }
    return sum / f32(TAPS);
}'''
NEW = OLD.replace('sum += small(part,', 'sum += small_sharp(part,') + '''
fn small_sharp(part: i32, q: vec2f, size: vec2i) -> vec4f {
    let s = q - 0.5;
    let i = vec2i(floor(s)) - 1;
    let wx = cubic(fract(s.x));
    let wy = cubic(fract(s.y));
    var sum = vec4f(0.0);
    for (var y = 0; y < 4; y++) {
        for (var x = 0; x < 4; x++) {
            let p = clamp(i + vec2i(x, y), vec2i(0), size - 1);
            sum += wx[x] * wy[y] * textureLoad(t0, p + vec2i(part * size.x, 0), 0);
        }
    }
    return max(sum, vec4f(0.0));
}'''
K = dict(SKIP=4, ODD=1.)
judge(Stroked('', '', reps=[(OLD, NEW)]), clips, 'cubic, none')
judge(Stroked(*P2, **K), clips, 'linear'); lab = Stroked(*P2, **K, reps=[(OLD, NEW)]); judge(lab, clips, 'cubic'); smears(lab, clips, 'cubic')
judge(Stroked('', '', reps=[(OLD, NEW)]), clips, 'high cubic, none', method=2)
judge(Stroked(*P2, **K), clips, 'high linear', method=2); judge(Stroked(*P2, **K, reps=[(OLD, NEW)]), clips, 'high cubic', method=2)
