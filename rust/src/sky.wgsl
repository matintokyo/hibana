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

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash(i);
    let b = hash(i + vec2<f32>(1.0, 0.0));
    let c = hash(i + vec2<f32>(0.0, 1.0));
    let d = hash(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

fn fbm(p: vec2<f32>) -> f32 {
    return 0.5 * noise(p) + 0.3 * noise(p * 2.1 + vec2<f32>(5.2, 1.3)) + 0.2 * noise(p * 4.3 + vec2<f32>(1.7, 9.2));
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let uv = in.uv;
    let t = smoothstep(0.0, 0.9, uv.y);
    var col = mix(sky.top.rgb, sky.bottom.rgb, t);
    // Measure in screen heights, so the moon stays round on any screen.
    var m = uv - sky.moon_center;
    m.x = m.x * sky.resolution.x / max(sky.resolution.y, 1.0);
    let md = length(m);
    let halo = smoothstep(sky.moon_radius * 5.0, sky.moon_radius, md);
    col = col + sky.glow.rgb * halo * halo * 0.40;
    let disc = smoothstep(sky.moon_radius, sky.moon_radius * 0.94, md);
    if (disc > 0.0) {
        let p = m / sky.moon_radius;
        // Darker toward the rim, and darker seas across the face.
        let limb = sqrt(max(1.0 - dot(p, p), 0.0));
        let seas = fbm(p * 1.5 + vec2<f32>(3.1, 7.4));
        let pits = fbm(p * 6.0 + vec2<f32>(11.0, 2.0));
        var face = 0.80 + 0.20 * limb;
        face = face * (1.0 - 0.24 * smoothstep(0.38, 0.72, seas));
        face = face * (0.95 + 0.07 * pits);
        col = mix(col, sky.moon.rgb * face, disc * 0.97);
    }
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
