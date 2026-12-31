// Which cell a pixel is in, where its middle is and how far the nearest edge.

// Never past the edge of the picture: there is nothing there, and nothing is not dark or light.
fn inside(p: vec2<f32>) -> vec2<f32> {
    let r = bae_rect_input();
    return clamp(p, vec2<f32>(r.min) + 0.5, vec2<f32>(r.max) - 0.5);
}

struct Cell { middle: vec2<f32>, edge: f32, up: f32 }

fn hexagon(p: vec2<f32>, corner: f32) -> Cell {
    // Two grids of rectangles, their middles are those of the hexagons.
    let s = vec2<f32>(1.7320508, 3.0) * corner;
    let a = (floor(p / s) + 0.5) * s;
    let b = floor(p / s + 0.5) * s;
    let da = p - a;
    let db = p - b;
    let middle = select(b, a, dot(da, da) < dot(db, db));
    let d = abs(p - middle);
    let edge = corner * 0.8660254 - max(d.x, d.x * 0.5 + d.y * 0.8660254);
    return Cell(middle, edge, (p.y - middle.y) / (corner * 1.7320508));
}

fn triangle(p: vec2<f32>, size: f32) -> Cell {
    let h = size * 0.8660254;
    let q = vec2<f32>(p.x / size - p.y / (h * 2.0), p.y / h);
    let base = floor(q);
    let f = q - base;
    let upper = f.x + f.y > 1.0;
    let mid = base + select(vec2<f32>(1.0 / 3.0), vec2<f32>(2.0 / 3.0), upper);
    let middle = vec2<f32>((mid.x + mid.y * 0.5) * size, mid.y * h);
    let sum = f.x + f.y;
    let near = select(min(min(f.x, f.y), 1.0 - sum), min(min(1.0 - f.x, 1.0 - f.y), sum - 1.0), upper);
    return Cell(middle, near * h, (p.y - middle.y) / size);
}

fn diamond(p: vec2<f32>, size: f32) -> Cell {
    let q = vec2<f32>(p.x + p.y, p.y - p.x) / size;
    let base = floor(q);
    let f = q - base;
    let mid = (base + 0.5) * size;
    let near = min(min(f.x, f.y), min(1.0 - f.x, 1.0 - f.y));
    return Cell(vec2<f32>(mid.x - mid.y, mid.x + mid.y) * 0.5, near * size * 0.7071068, (p.y - (mid.x + mid.y) * 0.5) / size);
}

@compute @workgroup_size(8, 8)
fn cells(@builtin(global_invocation_id) id: vec3<u32>) {
    let pixel = bae_target_pixel(id);
    if (!bae_in_target(pixel)) {
        return;
    }
    let p = vec2<f32>(pixel) + 0.5;
    let size = max(bae_scale(params.size), 2.0);
    var cell: Cell;
    switch (params.shape) {
        case 1u: { cell = hexagon(p, size * 0.5774); }
        case 2u: { cell = triangle(p, size); }
        default: { cell = diamond(p, size); }
    }
    let original = bae_load_input(pixel);
    var sum = vec4<f32>(0.0);
    for (var i = 0; i < 9; i = i + 1) {
        let o = vec2<f32>(f32(i % 3) - 1.0, f32(i / 3) - 1.0) * size * 0.2;
        sum = sum + bae_sample_input(inside(cell.middle + o));
    }
    var c = sum / 9.0;
    let gap = bae_scale(params.gap) * 0.5;
    let light = (1.0 - smoothstep(gap, gap + size * 0.10, cell.edge)) * params.edge / 100.0;
    let shade = clamp(-cell.up * 2.2, -1.0, 1.0) * light;
    c = vec4<f32>(clamp(c.rgb + shade * 0.5 * c.a, vec3<f32>(0.0), vec3<f32>(c.a)), c.a);
    let seam = select(1.0, clamp(cell.edge - gap + 0.5, 0.0, 1.0), params.gap > 0.0);
    let out = mix(vec4<f32>(params.behind.rgb, 1.0) * params.behind.a * c.a, c, seam);
    bae_store(pixel, mix(out, original, params.blend / 100.0));
}
