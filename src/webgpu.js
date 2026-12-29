// Drawing with WebGPU. On iPhone and iPad this is Metal: Safari hands these
// commands and shaders to it. Browsers without WebGPU get webgl.js instead,
// which draws the same frame.

import { SPRITE_FLOATS, MAX_SPRITES, MAX_PLANE } from './frame.js';
import { PLANE_FLOATS } from './marks.js';

const CAM = `
struct Cam {
  view: vec2f,
  cam_xz: vec2f,
  pix: vec2f,
  anchor: vec2f,
  shake: vec2f,
  // x: zoom, y: seconds, for the moving light.
  zoom_time: vec2f,
}
@group(0) @binding(0) var<uniform> cam: Cam;
`;

const SKY = `
struct Sky {
  resolution: vec2f,
  time: f32,
  unused: f32,
  top: vec4f,
  bottom: vec4f,
  moon: vec4f,
  glow: vec4f,
  moon_center: vec2f,
  moon_radius: f32,
  grain: f32,
}
@group(0) @binding(0) var<uniform> sky: Sky;

struct VsOut {
  @builtin(position) pos: vec4f,
  @location(0) uv: vec2f,
}

@vertex
fn vs(@builtin(vertex_index) vi: u32) -> VsOut {
  // One triangle that covers the screen.
  let p = vec2f(select(-1.0, 3.0, vi == 1u), select(-1.0, 3.0, vi == 2u));
  return VsOut(vec4f(p, 0.0, 1.0), vec2f(p.x * 0.5 + 0.5, 0.5 - p.y * 0.5));
}

fn hash(p: vec2f) -> f32 {
  var q = fract(p.xyx * 0.1031);
  q = q + dot(q, q.yzx + vec3f(33.33));
  return fract((q.x + q.y) * q.z);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4f {
  let uv = in.uv;
  var col = mix(sky.top.rgb, sky.bottom.rgb, smoothstep(0.0, 0.9, uv.y));
  // The glow around the moon, measured in screen heights so it stays round.
  // The moon itself is a picture drawn over the sky.
  var m = uv - sky.moon_center;
  m.x = m.x * sky.resolution.x / max(sky.resolution.y, 1.0);
  let md = length(m);
  let rim = 1.0 - smoothstep(sky.moon_radius * 0.7, sky.moon_radius * 2.3, md);
  let haze = 1.0 - smoothstep(sky.moon_radius, sky.moon_radius * 6.0, md);
  col = col + sky.glow.rgb * (rim * rim * 0.45 + haze * haze * 0.12);
  if (uv.y < 0.52) {
    let grid = uv * vec2f(48.0, 86.0);
    let h = hash(floor(grid));
    if (h > 0.986) {
      let twinkle = 0.65 + 0.35 * sin(sky.time * (1.1 + h * 4.0) + h * 40.0);
      let star = 1.0 - smoothstep(0.0, 0.07 + h * 0.04, length(fract(grid) - vec2f(0.5)));
      col = col + vec3f(0.88, 0.92, 1.0) * twinkle * star;
    }
  }
  let g = hash(floor(uv * vec2f(180.0, 260.0) + vec2f(sky.time * 12.0, 0.0))) - 0.5;
  col = col + g * sky.grain;
  let q = (uv - vec2f(0.5, 0.42)) * vec2f(1.15, 1.02);
  col = col * mix(1.0, 0.84, smoothstep(0.72, 1.45, length(q)));
  return vec4f(col, 1.0);
}
`;

const SPRITE = `${CAM}
@group(1) @binding(0) var tex: texture_2d<f32>;
@group(1) @binding(1) var samp: sampler;

struct Inst {
  @location(0) box: vec4f, // center, size
  @location(1) uv: vec4f,
  @location(2) color: vec4f,
  @location(3) look: vec4f, // rotation, quiet or radius, mode
}

struct VsOut {
  @builtin(position) pos: vec4f,
  @location(0) uv: vec2f,
  @location(1) color: vec4f,
  @location(2) local: vec2f, // pixels from the middle
  @location(3) quiet_mode: vec2f,
  @location(4) size: vec2f,
}

@vertex
fn vs(@builtin(vertex_index) vi: u32, inst: Inst) -> VsOut {
  let q = vec2f(f32(vi & 1u), f32(vi >> 1u));
  let local = (q - 0.5) * inst.box.zw;
  let c = cos(inst.look.x);
  let s = sin(inst.look.x);
  let p = inst.box.xy + vec2f(c * local.x - s * local.y, s * local.x + c * local.y);
  let ndc = vec2f(p.x / cam.view.x * 2.0 - 1.0, 1.0 - p.y / cam.view.y * 2.0);
  return VsOut(vec4f(ndc, 0.0, 1.0), mix(inst.uv.xy, inst.uv.zw, q), inst.color, local, inst.look.yz, inst.box.zw);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4f {
  var pic = textureSample(tex, samp, in.uv);
  let mode = in.quiet_mode.y;
  if (mode > 1.5) {
    let radius = max(in.quiet_mode.x, 0.5);
    let d = length(max(abs(in.local) - in.size * 0.5 + radius, vec2f(0.0))) - radius;
    return vec4f(in.color.rgb, in.color.a * (1.0 - smoothstep(-0.6, 0.8, d)));
  }
  if (mode > 0.5) {
    let white = min(pic.r, min(pic.g, pic.b));
    let settled = pic.rgb * vec3f(0.32, 0.38, 0.44);
    pic = vec4f(mix(pic.rgb, settled, smoothstep(0.40, 0.68, white) * in.quiet_mode.x), pic.a);
  }
  return pic * in.color;
}
`;

const PLANE = `${CAM}
struct VsOut {
  @builtin(position) pos: vec4f,
  @location(0) color: vec4f,
  @location(1) line: vec4f,
  @location(2) z: f32,
}

@vertex
fn vs(@location(0) xz: vec2f, @location(1) color: vec4f, @location(2) line: vec4f) -> VsOut {
  let p = (xz - cam.cam_xz) * vec2f(1.0, -1.0) * cam.pix * cam.zoom_time.x + cam.anchor + cam.shake;
  let ndc = vec2f(p.x / cam.view.x * 2.0 - 1.0, 1.0 - p.y / cam.view.y * 2.0);
  return VsOut(vec4f(ndc, 0.0, 1.0), color, line, xz.y);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4f {
  if (in.line.w < 0.5) {
    return in.color;
  }
  // A pulse of light runs from the circle to the square, over and over.
  let head = fract(cam.zoom_time.y * 0.85) * 1.5 - 0.25;
  let gap = (in.line.x - head) / 0.10;
  let pulse = exp(-gap * gap);
  let ember = in.color.rgb * (0.62 + 0.75 * pulse) + vec3f(0.25, 0.18, 0.10) * pulse;
  // Where the spark held, the line turns green.
  let held = step(in.line.y, in.z) * step(in.z, in.line.z);
  let green = vec3f(0.42, 1.0, 0.58) * (0.85 + 0.35 * pulse);
  return vec4f(min(mix(ember, green, held), vec3f(1.0)), in.color.a);
}
`;

const OVER = { srcFactor: 'one', dstFactor: 'one-minus-src-alpha' };
const SOLID = { color: { srcFactor: 'src-alpha', dstFactor: 'one-minus-src-alpha' }, alpha: OVER };
const LIGHT = { color: { srcFactor: 'src-alpha', dstFactor: 'one' }, alpha: OVER };

const SPRITE_BYTES = SPRITE_FLOATS * 4;
const BATCH_BYTES = MAX_SPRITES * SPRITE_BYTES;

/** A renderer, or null where the browser has no WebGPU. */
export async function createWebGpu(canvas, art, onLost) {
  const adapter = await navigator.gpu?.requestAdapter({ powerPreference: 'high-performance' });
  if (!adapter) return null;
  const device = await adapter.requestDevice();
  // iOS can take the GPU away from a page in the background.
  device.lost.then(onLost);
  return new WebGpu(canvas, art, device);
}

class WebGpu {
  name = 'WebGPU';

  constructor(canvas, art, device) {
    this.device = device;
    this.context = canvas.getContext('webgpu');
    this.format = navigator.gpu.getPreferredCanvasFormat();
    this.context.configure({ device, format: this.format, alphaMode: 'opaque' });

    this.sky = this.pipeline(SKY, [], null);
    this.solid = this.pipeline(SPRITE, [spriteLayout], SOLID);
    this.light = this.pipeline(SPRITE, [spriteLayout], LIGHT);
    this.plane = this.pipeline(PLANE, [planeLayout], SOLID);

    const { UNIFORM, VERTEX, COPY_DST } = GPUBufferUsage;
    this.camBuf = device.createBuffer({ size: 48, usage: UNIFORM | COPY_DST });
    this.skyBuf = device.createBuffer({ size: 96, usage: UNIFORM | COPY_DST });
    this.spriteBuf = device.createBuffer({ size: 6 * BATCH_BYTES, usage: VERTEX | COPY_DST });
    this.planeBuf = device.createBuffer({ size: MAX_PLANE * PLANE_FLOATS * 4, usage: VERTEX | COPY_DST });

    const uniform = (pipeline, buffer) => device.createBindGroup({ layout: pipeline.getBindGroupLayout(0), entries: [{ binding: 0, resource: { buffer } }] });
    this.skyUniform = uniform(this.sky, this.skyBuf);
    this.planeUniform = uniform(this.plane, this.camBuf);
    const sampler = device.createSampler({ magFilter: 'linear', minFilter: 'linear' });
    const views = art.textures.map(t => this.texture(t).createView());
    // What each blend mode's pipeline needs bound: the camera, and one group for each texture.
    this.bound = new Map([this.solid, this.light].map(pipeline => [pipeline, {
      cam: uniform(pipeline, this.camBuf),
      textures: views.map(view => device.createBindGroup({
        layout: pipeline.getBindGroupLayout(1),
        entries: [{ binding: 0, resource: view }, { binding: 1, resource: sampler }],
      })),
    }]));
  }

  pipeline(code, buffers, blend) {
    const module = this.device.createShaderModule({ code });
    return this.device.createRenderPipeline({
      layout: 'auto',
      vertex: { module, entryPoint: 'vs', buffers },
      primitive: { topology: buffers[0] === spriteLayout ? 'triangle-strip' : 'triangle-list' },
      fragment: { module, entryPoint: 'fs', targets: [{ format: this.format, ...(blend && { blend }) }] },
    });
  }

  texture({ w, h, parts }) {
    const { TEXTURE_BINDING, COPY_DST, RENDER_ATTACHMENT } = GPUTextureUsage;
    const texture = this.device.createTexture({ size: [w, h], format: 'rgba8unorm-srgb', usage: TEXTURE_BINDING | COPY_DST | RENDER_ATTACHMENT });
    for (const { source, x, y } of parts) {
      const { queue } = this.device, to = { texture, origin: [x, y] };
      if (source.data) queue.writeTexture(to, source.data, { bytesPerRow: source.w * 4 }, [source.w, source.h]);
      else queue.copyExternalImageToTexture({ source }, { ...to, premultipliedAlpha: false }, [source.width, source.height]);
    }
    return texture;
  }

  /** The canvas follows its own size, so there is nothing to do. */
  resize() {}

  render(frame) {
    const { queue } = this.device;
    queue.writeBuffer(this.camBuf, 0, frame.cam);
    queue.writeBuffer(this.skyBuf, 0, frame.sky);
    if (frame.planeCount) queue.writeBuffer(this.planeBuf, 0, frame.plane, 0, frame.planeCount * PLANE_FLOATS);
    frame.batches.forEach((batch, i) => {
      if (batch.count) queue.writeBuffer(this.spriteBuf, i * BATCH_BYTES, batch.data, 0, batch.count * SPRITE_FLOATS);
    });

    const encoder = this.device.createCommandEncoder();
    const pass = encoder.beginRenderPass({
      colorAttachments: [{ view: this.context.getCurrentTexture().createView(), loadOp: 'clear', storeOp: 'store', clearValue: [0, 0, 0, 1] }],
    });
    pass.setPipeline(this.sky);
    pass.setBindGroup(0, this.skyUniform);
    pass.draw(3);
    frame.batches.forEach((batch, i) => {
      if (i === 2 && frame.planeCount) { // over the back layer
        pass.setPipeline(this.plane);
        pass.setBindGroup(0, this.planeUniform);
        pass.setVertexBuffer(0, this.planeBuf);
        pass.draw(frame.planeCount);
      }
      if (!batch.count) return;
      const pipeline = batch.add ? this.light : this.solid;
      const { cam, textures } = this.bound.get(pipeline);
      pass.setPipeline(pipeline);
      pass.setBindGroup(0, cam);
      pass.setVertexBuffer(0, this.spriteBuf, i * BATCH_BYTES);
      for (const run of batch.runs) {
        pass.setBindGroup(1, textures[run.tex]);
        pass.draw(4, run.count, 0, run.first);
      }
    });
    pass.end();
    queue.submit([encoder.finish()]);
  }
}

const attributes = formats => {
  let offset = 0;
  return formats.map((format, shaderLocation) => {
    const at = { format, offset, shaderLocation };
    offset += Number(format.at(-1)) * 4;
    return at;
  });
};
const spriteLayout = { arrayStride: SPRITE_BYTES, stepMode: 'instance', attributes: attributes(['float32x4', 'float32x4', 'float32x4', 'float32x4']) };
const planeLayout = { arrayStride: PLANE_FLOATS * 4, attributes: attributes(['float32x2', 'float32x4', 'float32x4']) };
