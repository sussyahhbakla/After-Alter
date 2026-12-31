import sys; sys.path.insert(0, "/home/user/tmp/deblur/lab/src")
from r17 import *
def lean(l): return [('''    let both = c.xyz * mix(1.0, c.w, hollow) + 0.25 * hollow * o.xyz;
''', '''    c += vec4f(%g * measured(k, vec2i(s, WHOLE)).xyz, 0.0);
    o += vec4f(%g * measured(k, vec2i(s + 3, WHOLE)).xyz, 0.0);
    let both = c.xyz * mix(1.0, c.w, hollow) + 0.25 * hollow * o.xyz;
''' % (l, l))]
if __name__ == '__main__':
    A = [('now', with_([]))] + [('lean %g' % l, with_(lean(l))) for l in (.03, .1, .2, .4, 1.)]
    centres(A); T = twelve(); twelves(A, T); twelves(A, T, method=2)
