import sys, subprocess, os; sys.path.insert(0, "/home/user/tmp/deblur/lab/src")
from wg2 import *; from scene import Clip
O = '/home/user/tmp/deblur/vid/'; W, H, N = 960, 540, 14
def coded(frames, *args):
    raw = np.clip(np.stack(frames) * 255 + .5, 0, 255).astype(np.uint8).tobytes(); f = O + 'x.mkv'
    subprocess.run(['ffmpeg', '-y', '-v', 'error', '-f', 'rawvideo', '-pix_fmt', 'rgb24', '-s', '%dx%d' % (W, H), '-r', '25', '-i', '-', *args, f], input=raw, check=True); size = os.path.getsize(f)
    out = subprocess.run(['ffmpeg', '-v', 'error', '-i', f, '-f', 'rawvideo', '-pix_fmt', 'rgb24', '-'], capture_output=True, check=True).stdout; return list((np.frombuffer(out, np.uint8).reshape(-1, H, W, 3) / 255.).astype(np.float32)), size * 8 * 25 / len(frames) / 1e6
def amounts(lab, fr, **kw):
    r = []
    for k in range(len(fr)): i = {}; o = lab.clip(fr, k, reach=2, info=i, **kw); r.append(float(i['state'][0][0]))
    return r
if __name__ == '__main__':
    lab = Lab2(strokes=0, nudges=0)
    slow = lambda t: (1200 + 2.3 * t + 1.7 * math.sin(1.3 * t), 760 + 1.1 * t + 1.9 * math.cos(.9 * t), 0., 1.)
    clips = dict(pan=Clip(n=N, bend=0.).frames, slow=Clip(n=N, bend=0., path=slow).frames, still=Clip(n=N, bend=0., path=lambda t: (1200., 760., 0., 1.)).frames, noisy=Clip(n=N, bend=0., path=slow, noise=.03).frames)
    for n, fr in clips.items():
        for tag, a in (('crf 18', ('-c:v', 'libx264', '-crf', '18')), ('crf 28', ('-c:v', 'libx264', '-crf', '28')), ('crf 36', ('-c:v', 'libx264', '-crf', '36')), ('hevc 30', ('-c:v', 'libx265', '-x265-params', 'log-level=error', '-crf', '30')), ('mpeg2 4M', ('-c:v', 'mpeg2video', '-b:v', '4M', '-bf', '2')), ('mpeg4 1.5M', ('-c:v', 'mpeg4', '-b:v', '1.5M', '-bf', '2'))):
            c, rate = coded(fr, *a)
            for s in (.5, 1.): print('%-6s %-10s %5.1f Mbit/s, sensitivity %.1f:' % (n, tag, rate, s), ' '.join('%.2f' % x if x else '   .' for x in amounts(lab, c, sens=s)), flush=True)
