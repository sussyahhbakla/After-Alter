import sys; sys.path.insert(0, "/home/user/tmp/deblur/lab/src")
from codec import *
def rms24(a, b): return np.sqrt(((a - b) ** 2)[24:-24, 24:-24].mean())
if __name__ == '__main__':
    lab = Lab2(); old = Lab2(strokes=0, nudges=0)
    for n, j in (('big', (30, 14, .0)), ('mid', (16, -9, 0)), ('small', (7, 4, 0)), ('roll', (6, 3, .05))):
        c = Clip(n=9, bend=0., jolts={4: j})
        for tag, a in (('none', None), ('crf 18', ('-c:v', 'libx264', '-crf', '18')), ('crf 28', ('-c:v', 'libx264', '-crf', '28')), ('crf 35', ('-c:v', 'libx264', '-crf', '35')), ('mpeg2 6M', ('-c:v', 'mpeg2video', '-b:v', '6M', '-bf', '2'))):
            fr = c.frames if a is None else coded(c.frames, *a)[0]; am = amounts(lab, fr); o = np.clip(lab.clip(fr, 4, reach=2)[..., :3], 0, 1); p = np.clip(old.clip(fr, 4, reach=2)[..., :3], 0, 1); t = c.sharp[4]
            print('%-6s %-8s' % (n, tag), 'frames taken:', [k for k, x in enumerate(am) if x], ' %.4f -> %.4f (1/%.1f)' % (rms24(fr[4], t), rms24(o, t), rms24(fr[4], t) / rms24(o, t)), ' without the finer fit %.4f' % rms24(p, t), ' a sharp frame of the clip is off by %.4f' % rms24(fr[3], c.sharp[3]), flush=True)
