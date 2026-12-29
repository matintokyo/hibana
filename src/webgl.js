// Drawing with WebGL2, for browsers without WebGPU. It draws the same frame
// as webgpu.js with the same shaders, written in GLSL.

import { SPRITE_FLOATS, MAX_SPRITES } from './frame.js';
import { PLANE_FLOATS } from './marks.js';

const HEAD = `#version 300 es
precision highp float;
`;

const SKY_VS = `${HEAD}
out vec2 uv;
void main() {
  // One triangle that covers the screen.
  vec2 p = vec2(gl_VertexID == 1 ? 3. : -1., gl_VertexID == 2 ? 3. : -1.);
  uv = vec2(p.x * .5 + .5, .5 - p.y * .5);
  gl_Position = vec4(p, 0., 1.);
}`;

// sky[] is the Sky struct in webgpu.js, four numbers at a time.
const SKY_FS = `${HEAD}
uniform vec4 sky[6];
in vec2 uv;
out vec4 o;
float hash(vec2 p) {
  vec3 q = fract(p.xyx * .1031);
  q += dot(q, q.yzx + 33.33);
  return fract((q.x + q.y) * q.z);
}
void main() {
  vec2 resolution = sky[0].xy;
  float time = sky[0].z, moonRadius = sky[5].z, grain = sky[5].w;
  vec3 col = mix(sky[1].rgb, sky[2].rgb, smoothstep(0., .9, uv.y));
  vec2 m = uv - sky[5].xy;
  m.x *= resolution.x / max(resolution.y, 1.);
  float md = length(m);
  float rim = 1. - smoothstep(moonRadius * .7, moonRadius * 2.3, md);
  float haze = 1. - smoothstep(moonRadius, moonRadius * 6., md);
  col += sky[4].rgb * (rim * rim * .45 + haze * haze * .12);
  if (uv.y < .52) {
    vec2 grid = uv * vec2(48., 86.);
    float h = hash(floor(grid));
    if (h > .986) {
      float twinkle = .65 + .35 * sin(time * (1.1 + h * 4.) + h * 40.);
      float star = 1. - smoothstep(0., .07 + h * .04, length(fract(grid) - .5));
      col += vec3(.88, .92, 1.) * twinkle * star;
    }
  }
  col += (hash(floor(uv * vec2(180., 260.) + vec2(time * 12., 0.))) - .5) * grain;
  vec2 q = (uv - vec2(.5, .42)) * vec2(1.15, 1.02);
  o = vec4(col * mix(1., .84, smoothstep(.72, 1.45, length(q))), 1.);
}`;

// cam[] is the Cam struct in webgpu.js, two numbers at a time.
const SPRITE_VS = `${HEAD}
layout(location=0) in vec4 box;
layout(location=1) in vec4 rect;
layout(location=2) in vec4 tint;
layout(location=3) in vec4 look;
uniform vec2 cam[6];
out vec2 uv;
out vec4 color;
out vec2 local;
out vec2 quietMode;
out vec2 size;
void main() {
  vec2 q = vec2(gl_VertexID & 1, gl_VertexID >> 1);
  local = (q - .5) * box.zw;
  float c = cos(look.x), s = sin(look.x);
  vec2 p = box.xy + vec2(c * local.x - s * local.y, s * local.x + c * local.y);
  gl_Position = vec4(p.x / cam[0].x * 2. - 1., 1. - p.y / cam[0].y * 2., 0., 1.);
  uv = mix(rect.xy, rect.zw, q);
  color = tint;
  quietMode = look.yz;
  size = box.zw;
}`;

const SPRITE_FS = `${HEAD}
uniform sampler2D tex;
in vec2 uv;
in vec4 color;
in vec2 local;
in vec2 quietMode;
in vec2 size;
out vec4 o;
void main() {
  vec4 pic = texture(tex, uv);
  if (quietMode.y > 1.5) {
    float radius = max(quietMode.x, .5);
    float d = length(max(abs(local) - size * .5 + radius, vec2(0.))) - radius;
    o = vec4(color.rgb, color.a * (1. - smoothstep(-.6, .8, d)));
    return;
  }
  if (quietMode.y > .5) {
    float white = min(pic.r, min(pic.g, pic.b));
    pic.rgb = mix(pic.rgb, pic.rgb * vec3(.32, .38, .44), smoothstep(.40, .68, white) * quietMode.x);
  }
  o = pic * color;
}`;

const PLANE_VS = `${HEAD}
layout(location=0) in vec2 xz;
layout(location=1) in vec4 tint;
layout(location=2) in vec4 mark;
uniform vec2 cam[6];
out vec4 color;
out vec4 line;
out float z;
void main() {
  vec2 p = (xz - cam[1]) * vec2(1., -1.) * cam[2] * cam[5].x + cam[3] + cam[4];
  gl_Position = vec4(p.x / cam[0].x * 2. - 1., 1. - p.y / cam[0].y * 2., 0., 1.);
  color = tint;
  line = mark;
  z = xz.y;
}`;

const PLANE_FS = `${HEAD}
uniform vec2 cam[6];
in vec4 color;
in vec4 line;
in float z;
out vec4 o;
void main() {
  o = color;
  if (line.w < .5) return;
  float gap = (line.x - (fract(cam[5].y * .85) * 1.5 - .25)) / .10;
  float pulse = exp(-gap * gap);
  vec3 ember = color.rgb * (.62 + .75 * pulse) + vec3(.25, .18, .10) * pulse;
  float held = step(line.y, z) * step(z, line.z);
  vec3 green = vec3(.42, 1., .58) * (.85 + .35 * pulse);
  o.rgb = min(mix(ember, green, held), 1.);
}`;

/** A renderer, or null where the browser has no WebGL2. */
export function createWebGl(canvas, art, onLost) {
  const gl = canvas.getContext('webgl2', { alpha: false, antialias: false, powerPreference: 'high-performance' });
  return gl && new WebGl(gl, art, onLost);
}

class WebGl {
  name = 'WebGL2';

  constructor(gl, art, onLost) {
    this.gl = gl;
    gl.canvas.addEventListener('webglcontextlost', event => {
      event.preventDefault(); // asks for it back
      gl.canvas.addEventListener('webglcontextrestored', onLost, { once: true });
    }, { once: true });

    this.sky = this.program(SKY_VS, SKY_FS, 'sky');
    this.sprite = this.program(SPRITE_VS, SPRITE_FS, 'cam');
    this.plane = this.program(PLANE_VS, PLANE_FS, 'cam');
    this.skyArray = gl.createVertexArray();
    this.sprites = this.array([4, 4, 4, 4], 1);
    gl.bufferData(gl.ARRAY_BUFFER, 6 * MAX_SPRITES * SPRITE_FLOATS * 4, gl.DYNAMIC_DRAW);
    this.marks = this.array([2, 4, 4], 0);
    this.textures = art.textures.map(t => this.texture(t));
    gl.enable(gl.BLEND);
  }

  program(vs, fs, uniform) {
    const { gl } = this, program = gl.createProgram();
    for (const [type, code] of [[gl.VERTEX_SHADER, vs], [gl.FRAGMENT_SHADER, fs]]) {
      const shader = gl.createShader(type);
      gl.shaderSource(shader, code);
      gl.compileShader(shader);
      gl.attachShader(program, shader);
      if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS) && !gl.isContextLost()) throw new Error(gl.getShaderInfoLog(shader));
    }
    gl.linkProgram(program);
    return { program, uniform: gl.getUniformLocation(program, uniform) };
  }

  /** A buffer, and how its numbers are split between the shader's inputs. */
  array(sizes, divisor) {
    const { gl } = this;
    const array = { vao: gl.createVertexArray(), buffer: gl.createBuffer(), sizes, stride: sizes.reduce((a, b) => a + b) * 4 };
    gl.bindVertexArray(array.vao);
    gl.bindBuffer(gl.ARRAY_BUFFER, array.buffer);
    sizes.forEach((_, i) => {
      gl.enableVertexAttribArray(i);
      gl.vertexAttribDivisor(i, divisor);
    });
    this.start(array, 0);
    return array;
  }

  /** Points the shader's inputs at the vertex or sprite numbered `first`. */
  start({ sizes, stride }, first) {
    let offset = first * stride;
    sizes.forEach((size, i) => {
      this.gl.vertexAttribPointer(i, size, this.gl.FLOAT, false, stride, offset);
      offset += size * 4;
    });
  }

  texture({ w, h, parts }) {
    const { gl } = this, texture = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, texture);
    gl.pixelStorei(gl.UNPACK_COLORSPACE_CONVERSION_WEBGL, gl.NONE);
    gl.texStorage2D(gl.TEXTURE_2D, 1, gl.SRGB8_ALPHA8, w, h);
    for (const { source, x, y } of parts) {
      if (source.data) gl.texSubImage2D(gl.TEXTURE_2D, 0, x, y, source.w, source.h, gl.RGBA, gl.UNSIGNED_BYTE, source.data);
      else gl.texSubImage2D(gl.TEXTURE_2D, 0, x, y, gl.RGBA, gl.UNSIGNED_BYTE, source);
    }
    for (const k of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER]) gl.texParameteri(gl.TEXTURE_2D, k, gl.LINEAR);
    for (const k of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T]) gl.texParameteri(gl.TEXTURE_2D, k, gl.CLAMP_TO_EDGE);
    return texture;
  }

  resize(w, h) { this.gl.viewport(0, 0, w, h); }

  blend(add) {
    const { gl } = this;
    gl.blendFuncSeparate(gl.SRC_ALPHA, add ? gl.ONE : gl.ONE_MINUS_SRC_ALPHA, gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
  }

  render(frame) {
    const { gl } = this;
    this.blend(false);
    gl.useProgram(this.sky.program);
    gl.uniform4fv(this.sky.uniform, frame.sky);
    gl.bindVertexArray(this.skyArray);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    frame.batches.forEach((batch, i) => {
      if (i === 2 && frame.planeCount) this.drawMarks(frame); // over the back layer
      if (batch.count) this.drawSprites(frame, batch, i * MAX_SPRITES);
    });
  }

  drawMarks(frame) {
    const { gl } = this;
    this.blend(false);
    gl.useProgram(this.plane.program);
    gl.uniform2fv(this.plane.uniform, frame.cam);
    gl.bindVertexArray(this.marks.vao);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.marks.buffer);
    gl.bufferData(gl.ARRAY_BUFFER, frame.plane.subarray(0, frame.planeCount * PLANE_FLOATS), gl.DYNAMIC_DRAW);
    gl.drawArrays(gl.TRIANGLES, 0, frame.planeCount);
  }

  drawSprites(frame, batch, base) {
    const { gl } = this;
    this.blend(batch.add);
    gl.useProgram(this.sprite.program);
    gl.uniform2fv(this.sprite.uniform, frame.cam);
    gl.bindVertexArray(this.sprites.vao);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.sprites.buffer);
    gl.bufferSubData(gl.ARRAY_BUFFER, base * this.sprites.stride, batch.data, 0, batch.count * SPRITE_FLOATS);
    for (const run of batch.runs) {
      gl.bindTexture(gl.TEXTURE_2D, this.textures[run.tex]);
      this.start(this.sprites, base + run.first);
      gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, run.count);
    }
  }
}
