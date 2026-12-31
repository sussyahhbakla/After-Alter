import sys; sys.path.insert(0, "/home/user/tmp/deblur/lab/src")
from stroke import *
import stroke
clips = make(); print('%-16s' % '', ' '.join('%-26s' % n for n in clips))
def g(lo, hi): stroke.MORE = BASE.replace('m = (m + d) * step;', 'd *= smoothstep(%s, %s, length(m)); m = (m + d) * step;' % (lo, hi))
BASE = stroke.MORE
P2 = ('sssnnn', 'nnn')
judge(Stroked(*P2), clips, 'as before')
g('1.0', '3.0'); judge(Stroked(*P2), clips, 'gate 1..3')
g('2.0', '4.0'); judge(Stroked(*P2), clips, 'gate 2..4'); stroke.MORE = BASE
judge(Stroked(*P2, SKIP=4), clips, 'skip 4')
judge(Stroked(*P2, OFF=.08), clips, 'off .08'); judge(Stroked(*P2, OFF=.3), clips, 'off .3')
judge(Stroked('snsnsn', 'nnn'), clips, 'snsnsn'); judge(Stroked('snnsnnsnn', 'nnnn'), clips, 'snnsnnsnn')
judge(Stroked(*P2, WINDOW=1.5), clips, 'window 1.5'); judge(Stroked(*P2, WINDOW=2.5), clips, 'window 2.5'); judge(Stroked(*P2, WINDOW=.7), clips, 'window .7')
judge(Stroked(*P2, ODD=1.), clips, 'odd 1'); judge(Stroked(*P2, ODD=4.), clips, 'odd 4')
judge(Stroked(*P2, CALM=.7), clips, 'calm .7'); judge(Stroked(*P2, CALM=1.5), clips, 'calm 1.5')
judge(Stroked('', ''), clips, 'high none', method=2); judge(Stroked(*P2), clips, 'high', method=2)
