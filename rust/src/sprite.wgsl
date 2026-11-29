struct Cam {
    view: vec2<f32>,
    cam_xz: vec2<f32>,
    pix: vec2<f32>,
    anchor: vec2<f32>,
    shake: vec2<f32>,
    zoom_pad: vec2<f32>,
}

@group(0) @binding(0) var<uniform> cam: Cam;
@group(1) @binding(0) var tex: texture_2d<f32>;
@group(1) @binding(1) var samp: sampler;

struct Inst {
    @location(0) center: vec2<f32>,
    @location(1) size: vec2<f32>,
    @location(2) uv: vec4<f32>,
    @location(3) color: vec4<f32>,
    @location(4) rot_quiet_mode_pad: vec4<f32>,
}

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) local: vec2<f32>,
    @location(3) quiet_mode: vec2<f32>,
    @location(4) size: vec2<f32>,
}

fn to_ndc(p: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(p.x / cam.view.x * 2.0 - 1.0, 1.0 - p.y / cam.view.y * 2.0);
}

@vertex
fn vs(@builtin(vertex_index) vi: u32, inst: Inst) -> VsOut {
    var quad = array<vec2<f32>, 6>(
        vec2<f32>(-0.5, -0.5),
        vec2<f32>(0.5, -0.5),
        vec2<f32>(0.5, 0.5),
        vec2<f32>(-0.5, -0.5),
        vec2<f32>(0.5, 0.5),
        vec2<f32>(-0.5, 0.5),
    );
    let q = quad[vi];
    let rot = inst.rot_quiet_mode_pad.x;
    let c = cos(rot);
    let s = sin(rot);
    let local = vec2<f32>(q.x * inst.size.x, q.y * inst.size.y);
    let rotated = vec2<f32>(c * local.x - s * local.y, s * local.x + c * local.y);
    var out: VsOut;
    out.pos = vec4<f32>(to_ndc(inst.center + rotated), 0.0, 1.0);
    let uv01 = q + vec2<f32>(0.5);
    out.uv = mix(inst.uv.xy, inst.uv.zw, uv01);
    out.color = inst.color;
    out.local = uv01;
    out.quiet_mode = inst.rot_quiet_mode_pad.yz;
    out.size = inst.size;
    return out;
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    // Sample on every pixel. WebGL cannot sample inside a non-uniform branch.
    var sample = textureSample(tex, samp, in.uv);
    let mode = in.quiet_mode.y;
    if (mode > 1.5) {
        let radius = max(in.quiet_mode.x, 0.5);
        let half = in.size * 0.5;
        let q = abs(in.local - vec2<f32>(0.5)) * in.size;
        let box = max(q - (half - vec2<f32>(radius)), vec2<f32>(0.0));
        let d = length(box) - radius;
        let a = 1.0 - smoothstep(-0.6, 0.8, d);
        return vec4<f32>(in.color.rgb, in.color.a * a);
    }
    if (mode > 0.5) {
        let white = min(sample.r, min(sample.g, sample.b));
        let hot = smoothstep(0.40, 0.68, white);
        let settled = sample.rgb * vec3<f32>(0.32, 0.38, 0.44);
        sample = vec4<f32>(mix(sample.rgb, settled, hot * in.quiet_mode.x), sample.a);
    }
    return sample * in.color;
}
