import sys; sys.path.insert(0, "/home/user/tmp/deblur/lab/src")
from stroke import *
import stroke
OLD = '''    const TAPS: i32 = 16;
    var sum = vec4f(0.0);
    for (var i = 0; i < TAPS; i++) {
        sum += small(part, q + m * ((f32(i) + 0.5) / f32(TAPS) - 0.5), size);
    }
    return sum / f32(TAPS);
}'''
NEW = '''    const TAPS: i32 = 16;
    var sum = vec4f(0.0);
    if dot(m, m) < FAR * FAR {
        for (var i = 0; i < 8; i++) {
            sum += small_sharp(part, q + m * ((f32(i) + 0.5) / 8.0 - 0.5), size);
        }
        return max(sum / 8.0, vec4f(0.0));
    }
    for (var i = 0; i < TAPS; i++) {
        sum += small(part, q + m * ((f32(i) + 0.5) / f32(TAPS) - 0.5), size);
    }
    return sum / f32(TAPS);
}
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
    return sum;
}'''
K = dict(SKIP=4, ODD=1.)
def lab(first, second, far=8., **k): return Stroked(first, second, **{**K, **k}, reps=[(OLD, NEW.replace('FAR', repr(far)))] + k.get('more', []))
if __name__ == '__main__':
    clips = make(['big', 'mid', 'small', 'roll', 'three', 'noisy']); print('%-16s' % '', ' '.join('%-26s' % n for n in clips))
    judge(lab('sssnnn', 'nnn', 6.), clips, 'far 6'); judge(lab('sssnnn', 'nnn', 8.), clips, 'far 8'); judge(lab('sssnnn', 'nnn', 12.), clips, 'far 12'); judge(lab('sssnnn', 'nnn', 99.), clips, 'far 99')
    judge(lab('ssnn', 'nn'), clips, 'ssnn'); judge(lab('sssnn', 'nn'), clips, 'sssnn'); judge(lab('sssnnnn', 'nnnn'), clips, 'sssnnnn'); judge(lab('ssnnsnn', 'snn'), clips, 'ssnnsnn/snn')
    judge(lab('sssnnn', 'nnn'), clips, 'high', method=2); judge(lab('ssnn', 'nn'), clips, 'high ssnn', method=2)
