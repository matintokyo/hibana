struct Cam {
    view: vec2<f32>,
    cam_xz: vec2<f32>,
    pix: vec2<f32>,
    anchor: vec2<f32>,
    shake: vec2<f32>,
    // x: zoom, y: seconds, for the moving light.
    zoom_pad: vec2<f32>,
}

@group(0) @binding(0) var<uniform> cam: Cam;

struct VsIn {
    @location(0) xz: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) line: vec4<f32>,
}

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) line: vec4<f32>,
    @location(2) z: f32,
}

@vertex
fn vs(in: VsIn) -> VsOut {
    let zoom = cam.zoom_pad.x;
    let x = (in.xz.x - cam.cam_xz.x) * cam.pix.x * zoom + cam.anchor.x + cam.shake.x;
    let y = -(in.xz.y - cam.cam_xz.y) * cam.pix.y * zoom + cam.anchor.y + cam.shake.y;
    let ndc = vec2<f32>(x / cam.view.x * 2.0 - 1.0, 1.0 - y / cam.view.y * 2.0);
    var out: VsOut;
    out.pos = vec4<f32>(ndc, 0.0, 1.0);
    out.color = in.color;
    out.line = in.line;
    out.z = in.xz.y;
    return out;
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    if (in.line.w < 0.5) {
        return in.color;
    }
    // A pulse of light runs from the circle to the square, over and over.
    let head = fract(cam.zoom_pad.y * 0.85) * 1.5 - 0.25;
    let gap = (in.line.x - head) / 0.10;
    let pulse = exp(-gap * gap);
    var rgb = in.color.rgb * (0.62 + 0.75 * pulse) + vec3<f32>(0.25, 0.18, 0.10) * pulse;
    // Where the spark held, the line turns green.
    let held = step(in.line.y, in.z) * step(in.z, in.line.z);
    let green = vec3<f32>(0.42, 1.0, 0.58) * (0.85 + 0.35 * pulse);
    rgb = mix(rgb, green, held);
    return vec4<f32>(min(rgb, vec3<f32>(1.0)), in.color.a);
}
