struct Sky {
    resolution: vec2<f32>,
    time: f32,
    pad0: f32,
    top: vec4<f32>,
    bottom: vec4<f32>,
    moon: vec4<f32>,
    glow: vec4<f32>,
    moon_center: vec2<f32>,
    moon_radius: f32,
    grain: f32,
}

@group(0) @binding(0) var<uniform> sky: Sky;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex
fn vs(@builtin(vertex_index) vi: u32) -> VsOut {
    var positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );
    var uvs = array<vec2<f32>, 3>(
        vec2<f32>(0.0, 1.0),
        vec2<f32>(2.0, 1.0),
        vec2<f32>(0.0, -1.0),
    );
    var out: VsOut;
    out.pos = vec4<f32>(positions[vi], 0.0, 1.0);
    out.uv = uvs[vi];
    return out;
}

fn hash(p: vec2<f32>) -> f32 {
    var q = fract(vec3<f32>(p.x, p.y, p.x) * 0.1031);
    q = q + dot(q, q.yzx + vec3<f32>(33.33));
    return fract((q.x + q.y) * q.z);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let uv = in.uv;
    let t = smoothstep(0.0, 0.9, uv.y);
    var col = mix(sky.top.rgb, sky.bottom.rgb, t);
    // The glow around the moon, measured in screen heights so it stays round.
    // The moon itself is a picture drawn over the sky.
    var m = uv - sky.moon_center;
    m.x = m.x * sky.resolution.x / max(sky.resolution.y, 1.0);
    let md = length(m);
    let rim = smoothstep(sky.moon_radius * 1.8, sky.moon_radius * 0.95, md);
    let haze = smoothstep(sky.moon_radius * 6.0, sky.moon_radius, md);
    col = col + sky.glow.rgb * (rim * rim * 0.45 + haze * haze * 0.12);
    if (uv.y < 0.52) {
        let grid = uv * vec2<f32>(48.0, 86.0);
        let cell = floor(grid);
        let h = hash(cell);
        if (h > 0.986) {
            let f = fract(grid) - vec2<f32>(0.5);
            let tw = 0.65 + 0.35 * sin(sky.time * (1.1 + h * 4.0) + h * 40.0);
            let star = smoothstep(0.07 + h * 0.04, 0.0, length(f));
            col = col + vec3<f32>(0.88, 0.92, 1.0) * tw * star;
        }
    }
    let g = hash(floor(uv * vec2<f32>(180.0, 260.0) + vec2<f32>(sky.time * 12.0, 0.0))) - 0.5;
    col = col + g * sky.grain;
    let q = (uv - vec2<f32>(0.5, 0.42)) * vec2<f32>(1.15, 1.02);
    let vig = smoothstep(0.72, 1.45, length(q));
    col = col * mix(1.0, 0.84, vig);
    return vec4<f32>(col, 1.0);
}
