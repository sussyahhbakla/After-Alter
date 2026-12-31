"""What each pass costs on a sharp and on a smeared frame of 1920 x 1080."""
import sys, time, collections; sys.path.insert(0, "/home/user/tmp/deblur/lab/src")
from wg2 import *; from scene import Clip
T = collections.OrderedDict()
def wait(g): g.flush(); g.dev.queue.on_submitted_work_done_sync()
class Timed(Lab2):
    def run(s, entry, u, images, n, fmt=None, state=None):
        wait(s.g); t = time.perf_counter(); r = Lab.run(s, entry, u, images, n, fmt, state); wait(s.g); a = T.setdefault(entry, [0, 0.]); a[0] += 1; a[1] += time.perf_counter() - t; return r
def patch(g):
    old = g.run
    def run(kernel, u, views, groups):
        wait(g); t = time.perf_counter(); old(kernel, u, views, groups); wait(g); a = T.setdefault('flow', [0, 0.]); a[0] += 1; a[1] += time.perf_counter() - t
    g.run = run
def main(reps=()):
    lab = Timed(reps); patch(lab.g)
    c = Clip(n=5, bend=0., W=1920, H=1080, jolts={3: (32, -18, 0)}, steps=12, path=lambda t: (1200 + 5 * t, 760 + 3 * t, 0, 1.))
    for k in (1, 3):
        for r in range(2): T.clear(); t = time.perf_counter(); lab.clip(c.frames, k, reach=2); total = time.perf_counter() - t
        print('frame', k, 'smeared' if k == 3 else 'sharp', 'all passes %.0f ms' % (1e3 * sum(x[1] for x in T.values())), '|', ', '.join('%s%s %.1f' % (n, ' x%d' % x[0] if x[0] > 1 else '', 1e3 * x[1]) for n, x in sorted(T.items(), key=lambda q: -q[1][1])), flush=True)
if __name__ == '__main__': main()
