struct Cam {
    view: vec2<f32>,
    cam_xz: vec2<f32>,
    pix: vec2<f32>,
    anchor: vec2<f32>,
    shake: vec2<f32>,
    zoom_pad: vec2<f32>,
}

@group(0) @binding(0) var<uniform> cam: Cam;

struct VsIn {
    @location(0) xz: vec2<f32>,
    @location(1) color: vec4<f32>,
}

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) color: vec4<f32>,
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
    return out;
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    return in.color;
}
