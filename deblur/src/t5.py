import sys; sys.path.insert(0, "/home/user/tmp/deblur/lab/src"); from vary import *
data = have3(); head(data); rows(variant(), 'ramp 1-6', data)
rows(variant(("smoothstep(1.0, 6.0,", "smoothstep(1.0, 1.001,")), 'hard', data)
rows(variant(("smoothstep(1.0, 6.0,", "smoothstep(0.5, 4.0,")), 'ramp .5-4', data)
L = "let limit = 0.02 + 0.25 * contrast"
for a, b in ((8, 16), (6, 12), (4, 8)):
    v = variant((L, "let limit = 0.02 + 0.25 * contrast * (1.0 + 0.6 * saturate((length(smear_at((vec2f(cell) + 0.5) * f32(u.steps.x))) / f32(u.steps.x) - %d.0) / %d.0))" % (a, b))); rows(v, 'long %d %d' % (a, b), data)
