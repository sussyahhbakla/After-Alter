"""A shot of 40 frames held by hand, bumped into at 12, 13 and 26, as a movie."""
import sys, subprocess; sys.path.insert(0, "/home/user/tmp/deblur/lab/src")
from scene import *
hand = lambda t: (1150 + 3.1 * t + 2.5 * math.sin(.7 * t), 760 + 1.2 * t + 2.2 * math.cos(.5 * t), .004 * math.sin(.4 * t), 1.)
c = Clip(n=40, bend=.1, path=hand, jolts={12: (26, 12, .01), 13: (-15, 9, 0), 26: (9, -5, 0)})
raw = np.clip(np.stack(c.frames) * 255 + .5, 0, 255).astype(np.uint8).tobytes()
subprocess.run(['ffmpeg', '-y', '-v', 'error', '-f', 'rawvideo', '-pix_fmt', 'rgb24', '-s', '960x540', '-r', '25', '-i', '-', '-c:v', 'libx264', '-crf', '14', '-pix_fmt', 'yuv420p', '/home/user/tmp/deblur/ui/shot.mp4'], input=raw, check=True)
np.savez_compressed('/home/user/tmp/deblur/ui/sharp.npz', s=np.array([(np.clip(c.sharp[k], 0, 1) * 255 + .5).astype(np.uint8) for k in (12, 13, 26)]))
