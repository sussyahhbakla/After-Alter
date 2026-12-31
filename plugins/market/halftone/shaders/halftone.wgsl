// Each pixel looks at the nine cells around it: a dot can be larger than its cell.

// Never past the edge of the picture: there is nothing there, and nothing is not dark or light.
fn inside(p: vec2<f32>) -> vec2<f32> {
    let r = bae_rect_input();
    return clamp(p, vec2<f32>(r.min) + 0.5, vec2<f32>(r.max) - 0.5);
}

fn turned(p: vec2<f32>, degrees: f32) -> vec2<f32> {
    let a = radians(degrees);
    return vec2<f32>(p.x * cos(a) + p.y * sin(a), p.y * cos(a) - p.x * sin(a));
}

fn contrasted(v: f32) -> f32 {
    let k = params.contrast / 100.0;
    let gain = select(1.0 + k, 1.0 / max(1.0 - k, 0.02), k > 0.0);
    return clamp((v + params.brightness / 100.0 - 0.5) * gain + 0.5, 0.0, 1.0);
}

// The colour of a cell: the mean of five places in it.
fn cell_color(center: vec2<f32>, size: f32) -> vec4<f32> {
    let d = size * 0.27;
    let sum = bae_sample_input(inside(center))
        + bae_sample_input(inside(center + vec2<f32>(d, d))) + bae_sample_input(inside(center + vec2<f32>(-d, d)))
        + bae_sample_input(inside(center + vec2<f32>(d, -d))) + bae_sample_input(inside(center + vec2<f32>(-d, -d)));
    return bae_unpremultiply(sum / 5.0);
}

// How much of the paper a dot leaves for `dark` of the cell (0 to 1), as a radius in cells.
fn radius(dark: f32) -> f32 {
    return sqrt(dark) * 0.76;
}

struct Dot { cover: f32, color: vec4<f32> }

// `channel`: 0 the luminance, 1 to 4 cyan, magenta, yellow, black.
fn dots(p: vec2<f32>, size: f32, degrees: f32, channel: i32) -> Dot {
    let g = turned(p, degrees) / size;
    let home = floor(g);
    var out = Dot(0.0, vec4<f32>(0.0));
    var best = 1e9;
    for (var y = -1; y <= 1; y = y + 1) {
        for (var x = -1; x <= 1; x = x + 1) {
            let cell = home + vec2<f32>(f32(x), f32(y)) + 0.5;
            let color = cell_color(turned(cell * size, -degrees), size);
            var dark = 1.0 - contrasted(bae_luma(vec4<f32>(color.rgb, 1.0)));
            if (channel > 0) {
                let cmy = 1.0 - clamp(color.rgb, vec3<f32>(0.0), vec3<f32>(1.0));
                let k = min(cmy.x, min(cmy.y, cmy.z));
                let rest = (cmy - k) / max(1.0 - k, 0.001);
                let all = vec4<f32>(rest, k);
                dark = clamp(all[channel - 1] * (1.0 + params.contrast / 200.0) - params.brightness / 200.0, 0.0, 1.0);
            }
            let r = radius(dark * color.a);
            let d = (length(g - cell) - r) * size;
            out.cover = max(out.cover, clamp(0.5 - d, 0.0, 1.0));
            if (d < best) {
                best = d;
                out.color = color;
            }
        }
    }
    return out;
}

@compute @workgroup_size(8, 8)
fn print(@builtin(global_invocation_id) id: vec3<u32>) {
    let pixel = bae_target_pixel(id);
    if (!bae_in_target(pixel)) {
        return;
    }
    let original = bae_load_input(pixel);
    let p = vec2<f32>(pixel) + 0.5;
    let size = max(bae_scale(params.size), 1.5);
    let paper = params.paper.rgb;
    var c = paper;
    if (params.style == 3u) {
        let ink = array<vec3<f32>, 4>(
            vec3<f32>(0.0, 0.62, 0.87), vec3<f32>(0.90, 0.05, 0.49),
            vec3<f32>(1.0, 0.92, 0.05), vec3<f32>(0.10, 0.10, 0.12));
        let turn = array<f32, 4>(15.0, 75.0, 0.0, 45.0);
        for (var i = 0; i < 4; i = i + 1) {
            let d = dots(p, size, params.angle - 45.0 + turn[i], i + 1);
            c = c * mix(vec3<f32>(1.0), ink[i], d.cover);
        }
    } else {
        let d = dots(p, size, params.angle, 0);
        c = mix(paper, select(params.ink.rgb, d.color.rgb, params.style == 2u), d.cover);
    }
    let printed = vec4<f32>(c, 1.0) * original.a;
    bae_store(pixel, mix(printed, original, params.blend / 100.0));
}
