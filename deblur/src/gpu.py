"""Drives the repository's WGSL kernels on the software device, the way the Rust code does."""
import os, struct, math, time
os.environ.setdefault('VK_LOADER_DRIVERS_SELECT', '*lvp*')
import numpy as np, wgpu
ROOT = '/home/user/w/deblur/crates/bae-effects/src/'
def text(p): return open(p if p.startswith('/') else ROOT + p).read()
PRELUDE = ['shaders/channel_math.wgsl', 'shaders/stored.wgsl', 'shaders/image_grid.wgsl']

class Gpu:
    def __init__(self):
        a = wgpu.gpu.request_adapter_sync(power_preference='low-power')
        self.adapter = a
        self.dev = a.request_device_sync(required_limits={})
        self.cache = {}
        self.enc = None
    def tex(self, w, h, data=None, fmt='rgba16float'):
        t = self.dev.create_texture(size=(w, h, 1), format=fmt,
            usage=wgpu.TextureUsage.TEXTURE_BINDING | wgpu.TextureUsage.STORAGE_BINDING | wgpu.TextureUsage.COPY_DST | wgpu.TextureUsage.COPY_SRC)
        if data is not None:
            d = np.asarray(data, np.float16 if '16' in fmt else np.float32)
            if d.shape[2] == 3: d = np.concatenate([d, np.ones_like(d[..., :1])], 2)
            d = np.ascontiguousarray(d)
            self.dev.queue.write_texture({'texture': t}, d.tobytes(), {'bytes_per_row': d.shape[1] * d.itemsize * 4}, (w, h, 1))
        return t
    def read(self, t):
        self.flush()
        w, h, _ = t.size; half = '16' in t.format; px = 8 if half else 16
        row = (w * px + 255) // 256 * 256
        b = self.dev.create_buffer(size=row * h, usage=wgpu.BufferUsage.COPY_DST | wgpu.BufferUsage.MAP_READ)
        e = self.dev.create_command_encoder()
        e.copy_texture_to_buffer({'texture': t}, {'buffer': b, 'bytes_per_row': row}, (w, h, 1))
        self.dev.queue.submit([e.finish()])
        b.map_sync(wgpu.MapMode.READ)
        a = np.frombuffer(b.read_mapped(), np.uint8).reshape(h, row)[:, :w * px].copy()
        b.unmap()
        return a.view(np.float16 if half else np.float32).reshape(h, w, 4).astype(np.float32)
    def kernel(self, files, entry, inputs, usize, fmt='rgba16float'):
        key = (tuple(files), entry, inputs, usize, fmt)
        if key not in self.cache:
            src = '\n'.join(text(f) for f in PRELUDE + list(files)).replace('WORKING_FORMAT', fmt)
            mod = self.dev.create_shader_module(code=src)
            V = wgpu.ShaderStage.COMPUTE
            ent = [{'binding': 0, 'visibility': V, 'buffer': {'type': 'uniform', 'has_dynamic_offset': False, 'min_binding_size': usize}}]
            out = None
            for slot, kind in inputs:
                if kind == 't': ent.append({'binding': slot, 'visibility': V, 'texture': {'sample_type': 'unfilterable-float', 'view_dimension': '2d'}})
                else: ent.append({'binding': slot, 'visibility': V, 'storage_texture': {'access': 'write-only', 'format': fmt, 'view_dimension': '2d'}})
            bgl = self.dev.create_bind_group_layout(entries=ent)
            pl = self.dev.create_pipeline_layout(bind_group_layouts=[bgl])
            p = self.dev.create_compute_pipeline(layout=pl, compute={'module': mod, 'entry_point': entry})
            self.cache[key] = (p, bgl)
        return self.cache[key]
    def run(self, kernel, u, views, groups):
        p, bgl = kernel
        ub = self.dev.create_buffer_with_data(data=bytes(u), usage=wgpu.BufferUsage.UNIFORM)
        ent = [{'binding': 0, 'resource': {'buffer': ub, 'offset': 0, 'size': len(u)}}]
        for slot, t in views:
            ent.append({'binding': slot, 'resource': t.create_view()})
        bg = self.dev.create_bind_group(layout=bgl, entries=ent)
        if self.enc is None: self.enc = self.dev.create_command_encoder()
        ps = self.enc.begin_compute_pass(); ps.set_pipeline(p); ps.set_bind_group(0, bg)
        ps.dispatch_workgroups(*groups); ps.end()
    def flush(self):
        if self.enc is not None:
            self.dev.queue.submit([self.enc.finish()]); self.enc = None

def groups(size, wg=(8, 8)): return ((size[0] + wg[0] - 1) // wg[0], (size[1] + wg[1] - 1) // wg[1], 1)

class U:
    def __init__(self, n): self.b = bytearray(n)
    def f(self, at, *v): struct.pack_into('<%df' % len(v), self.b, at, *v); return self
    def u(self, at, *v): struct.pack_into('<%dI' % len(v), self.b, at, *v); return self
    def i(self, at, *v): struct.pack_into('<%di' % len(v), self.b, at, *v); return self
    def img(self, at, t, origin=(0, 0), scale=1.0, alpha=0):
        self.f(at, origin[0], origin[1], scale).u(at + 12, alpha, t.size[0], t.size[1]); return self

FLOW = ['effects/temporal/flow_sampling.wgsl', '/home/user/tmp/deblur/lab/wgsl/flow.wgsl']
class Flow:
    """`flow::between` of flow.rs."""
    IN = tuple([(1, 't'), (2, 't'), (3, 't'), (4, 't'), (5, 's'), (6, 't'), (7, 't')])
    def __init__(self, g, files=FLOW, fmt='rgba16float'):
        self.g, self.files, self.fmt = g, files, fmt
        self.blank = g.tex(1, 1, np.zeros((1, 1, 4)), fmt)
    def call(self, entry, imgs, out, threads, size=(0, 0, 0, 0), data=(0, 0, 0, 0), flags=(0, 0, 0, 0), coarse=(0, 0, 0, 0), region=(0, 0, 0, 0), roi=(0, 0, 0, 0)):
        k = self.g.kernel(self.files, entry, self.IN, 224, self.fmt)
        u = U(224)
        for i in range(2):
            if imgs[i] is not None: u.img(32 * i, imgs[i])
        u.i(64, *region).i(80, *roi).u(96, *size).f(112, *data).u(128, *flags).u(144, *coarse)
        v = [(1 + i, t if t is not None else self.blank) for i, t in enumerate(imgs)] + [(5, out), (6, self.blank), (7, self.blank)]
        self.g.run(k, u.b, v, groups(threads))
    def between(self, pair, region, texel, wanted=None, wanted_origin=(0, 0), wanted_texel=1, block=6, iters=10, glob=.5, thr=.01, max_levels=6, gate_all=False, shift=0):
        g = self.g; size = pair.size[:2]; levels = [(pair, size)]
        while len(levels) < max_levels:
            prev, (pw, ph) = levels[-1]
            if min(pw, ph) < 32: break
            n = ((pw + 1) // 2, (ph + 1) // 2)
            t = g.tex(*n, fmt=self.fmt)
            self.call('luma_down', [prev, None, None, None], t, n, size=(*n, pw, ph)); levels.append((t, n))
        coarser = None
        for k in range(len(levels) - 1, -1, -1):
            luma, size = levels[k]; scale = texel * 2 ** k
            b = max(min(block, min(size)), 4)
            grid = tuple(max(0, n - b + (b // 2 - 1)) // (b // 2) + 1 for n in size)
            near = wanted if (gate_all or k <= 1) else None
            roi = (0, 0, 0, 0)
            if near is not None:
                roi = (region[0] - wanted_origin[0], region[1] - wanted_origin[1], wanted_texel, near.size[0] | near.size[1] << 16)
            if b >= 8: hits = (8, 0x11111111)
            else:
                s = 0
                for q in range(8): s += 1 << (4 * ((q * (b - 1) + 3) // 7))
                hits = (b, s)
            kw = dict(size=(*size, *grid), data=(scale, glob, thr, b), flags=(2, shift, iters, int(coarser is not None)),
                      coarse=(*(coarser[1] if coarser else (0, 0)), *hits), roi=roi, region=(k, 0, 0, 0))
            found = g.tex(grid[0] * 2, grid[1], fmt=self.fmt)
            self.call('search', [luma, coarser[0] if coarser else None, near, None], found, (grid[0] * 2, grid[1]), **kw)
            field = g.tex(size[0] * 2, size[1], fmt=self.fmt)
            self.call('densify', [luma, found, near, None], field, (size[0] * 2, size[1]), **kw)
            coarser = (field, size)
        return coarser
def unpack(a):
    b = np.round(a * 255).astype(np.int64)
    return np.stack([(b[..., 0] * 256 + b[..., 1]) / 64 - 512, (b[..., 2] * 256 + b[..., 3]) / 64 - 512], -1).astype(np.float32)
