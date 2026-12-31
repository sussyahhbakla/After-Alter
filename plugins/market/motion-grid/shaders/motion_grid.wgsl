// The line nearest to `x` in a grid of 1, `blur` being how much of the grid a pixel covers.
// Where that is much, the lines run into each other: what is left is how much they cover.
fn line_at(x: f32, width: f32, blur: f32) -> f32 {
    let off = abs(fract(x + 0.5) - 0.5);
    let soft = max(blur, 1e-5);
    let line = clamp((width * 0.5 - off) / soft + 0.5, 0.0, 1.0) * min(1.0, width / soft);
    return mix(line, min(width, 1.0), smoothstep(0.25, 0.9, blur));
}

fn grid_glow(x: f32, blur: f32) -> f32 {
    let off = abs(fract(x + 0.5) - 0.5);
    return mix(exp(-off / 0.075), 0.15, smoothstep(0.2, 0.8, blur));
}

fn motion_grid(c: vec4<f32>, px: BaePixel) -> vec4<f32> {
    let ds = max(frame.downsample.x, 0.01);
    let size = vec2<f32>(frame.layer_bounds.max - frame.layer_bounds.min) / ds;
    let p = px.uv * size;
    let spacing = max(params.spacing, 1.0);
    var q = (p - 0.5 * size) / spacing;
    var pixel = vec2<f32>(1.0 / (spacing * ds));
    var width = vec2<f32>(params.width / spacing);
    var strength = 1.0;
    let run = frame.time * params.travel / spacing;
    let fade = params.fade / 100.0;
    if (params.mode == 2u) {
        let horizon = params.horizon / 100.0 * size.y;
        let below = p.y - horizon;
        if (below <= 0.5) {
            strength = 0.0;
        }
        let depth = size.y * 0.5 / max(below, 0.5);
        q = vec2<f32>((p.x - 0.5 * size.x) * depth / spacing, size.y * depth / spacing + run);
        // How much of the grid the next pixel is away, to the side and below.
        let steep = size.y * 0.5 / (max(below, 0.5) * max(below, 0.5));
        pixel = vec2<f32>(max(depth, abs(p.x - 0.5 * size.x) * steep), size.y * steep) / (spacing * ds);
        width = width * vec2<f32>(max(1.0, depth * 0.55), max(1.0, depth * 0.55));
        // Towards the horizon the lines run into each other: they fade before that.
        let far = clamp((depth - 0.8) / mix(60.0, 9.0, fade), 0.0, 1.0);
        strength = strength * pow(1.0 - far, 2.0);
    } else {
        q = q + vec2<f32>(0.0, -run);
        let far = length((px.uv - 0.5) * 2.0);
        strength = mix(1.0, smoothstep(1.15, 0.25, far), fade);
    }
    var on = max(line_at(q.x, width.x, pixel.x), line_at(q.y, width.y, pixel.y));
    let fine = f32(max(params.fine, 1));
    if (fine > 1.0) {
        let f = max(line_at(q.x * fine, width.x * fine * 0.5, pixel.x * fine), line_at(q.y * fine, width.y * fine * 0.5, pixel.y * fine));
        on = max(on, f * 0.4);
    }
    let halo = max(grid_glow(q.x, pixel.x), grid_glow(q.y, pixel.y)) * 0.5 * params.glow / 100.0;
    let light = params.line.rgb * (on + halo) * strength + vec3<f32>(on * on * 0.35 * params.glow / 100.0 * strength);
    if (params.over != 0u) {
        return vec4<f32>(clamp(c.rgb + (vec3<f32>(c.a) - c.rgb) * clamp(light, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(0.0), vec3<f32>(1.0)), c.a);
    }
    let alpha = clamp(max(light.r, max(light.g, light.b)), 0.0, 1.0);
    return vec4<f32>(clamp(light, vec3<f32>(0.0), vec3<f32>(alpha)), alpha) * c.a;
}
