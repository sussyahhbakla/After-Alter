import sys; sys.path.insert(0, "/home/user/tmp/deblur/lab/src")
from p7 import *
data = [d for d in twelve() if d[0] in ('big', 'mid', 'roll', 'soft', 'huge', 'move', 'noisy', 'tight')]; print('%-14s' % '', ' '.join('%-14s' % d[0] for d in data))
for a, b in (('ssnn', 'nn'), ('sssnn', 'nn'), ('sssnnn', 'nnn'), ('snsnsn', 'nnn'), ('ssnsn', 'nn'), ('ssnnsn', 'nn'), ('sssnn', 'snn'), ('sssnnsnn', 'nnnn'), ('sn', 'n')): full(two(a, b), a + '/' + b, data)
for s in (8, 16): full(two('sssnn', 'nn', SKIP=s), 'sssnn skip %d' % s, data)
