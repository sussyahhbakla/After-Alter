from scene import *
def smear(l, m, taps=25):
    H, W = l.shape; v, u = np.mgrid[0:H, 0:W].astype(np.float32); s = 0
    for e in np.linspace(-.5, .5, taps):
        s = s + sample(l[..., None], u + m[0] * e, v + m[1] * e)[..., 0]
    return s / taps
