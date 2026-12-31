import sys; sys.path.insert(0, "/home/user/tmp/deblur/lab/src")
from r12 import *
import inspect
NEXT = '/home/user/tmp/deblur/lab/wgsl/new/next.wgsl'
def made_of(f, **k):
    keep = wg2.NEW; wg2.NEW = f; l = Lab2(**k); wg2.NEW = keep; return l
if __name__ == '__main__':
    LAB = [('F 4', Lab2(reps=feather('4.0'))), ('next', made_of(NEXT))]
    centres(LAB); T = twelve(); rows(LAB, T, ('big', 'roll', 'soft', 'huge', 'noisy', 'tight'))
