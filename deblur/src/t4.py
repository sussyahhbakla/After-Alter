import sys; sys.path.insert(0, "/home/user/tmp/deblur/lab/src"); from vary import *
data = have3(); head(data)
R = "f32((u.steps.x * u.steps.x * u.steps.x * u.steps.x) / (u.steps.y * u.steps.y * u.steps.y * u.steps.y))"
S = ("    steep /= total;\n", "    steep *= %s / total;\n" % R)
for e in ('4e-8', '1e-8', '1e-9'):
    v = variant(S, ("1.6e-7", e)); rows(v, 'std eps ' + e, data); rows(v, 'high eps ' + e, data, method=2)
v = variant(S, ("dot(off, off) / (u.fit.z * u.fit.z)", "dot(off, off) / (u.fit.z * u.fit.z)")); 
# a better order: this frame's own fit starts from the wide one
rows(v, 'high lam 2x', data, method=2, lam=4.)
