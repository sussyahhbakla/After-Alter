import sys; sys.path.insert(0, "/home/user/tmp/deblur/lab/src")
from p7 import *; from wg2 import *
data = twelve(); print('%-14s' % '', ' '.join('%-14s' % d[0] for d in data)); print('%-14s' % 'smeared', ' '.join('%-14.4f' % np.sqrt(((d[1][2] - d[2][2]) ** 2).mean()) for d in data))
full(two(), 'lab', data); full(Lab2(), 'new', data); full(Lab2(), 'new, high', data, method=2)
