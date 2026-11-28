shader_type canvas_item;

uniform vec4 sky_top : source_color = vec4(0.04, 0.063, 0.133, 1.0);
uniform vec4 sky_bottom : source_color = vec4(0.024, 0.027, 0.047, 1.0);
uniform vec4 moon_color : source_color = vec4(0.96, 0.93, 0.89, 1.0);
uniform vec4 glow_color : source_color = vec4(0.47, 0.59, 0.84, 1.0);
uniform vec2 moon_center = vec2(0.86, 0.075);
uniform float moon_radius = 0.020;
uniform float grain_amt = 0.012;
uniform sampler2D grain;

float hash(vec2 p) {
	return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453);
}

void fragment() {
	vec2 uv = UV;
	float t = smoothstep(0.0, 0.9, uv.y);
	vec3 col = mix(sky_top.rgb, sky_bottom.rgb, t);
	vec2 m = uv - moon_center;
	m.x *= 0.9;
	float md = length(m);
	float halo = smoothstep(moon_radius * 8.0, moon_radius, md);
	col += glow_color.rgb * halo * 0.50;
	float disc = smoothstep(moon_radius, moon_radius * 0.72, md);
	col = mix(col, moon_color.rgb, disc * 0.95);
	vec2 grid = uv * vec2(48.0, 86.0);
	vec2 cell = floor(grid);
	vec2 f = fract(grid) - vec2(0.5);
	float h = hash(cell);
	if (h > 0.986 && uv.y < 0.52) {
		float tw = 0.65 + 0.35 * sin(TIME * (1.1 + h * 4.0) + h * 40.0);
		float star = smoothstep(0.07 + h * 0.04, 0.0, length(f));
		col += vec3(0.88, 0.92, 1.0) * tw * star;
	}
	float g = texture(grain, uv * vec2(2.4, 3.6) + vec2(TIME * 0.006, 0.0)).r - 0.5;
	col += g * grain_amt;
	vec2 q = (uv - vec2(0.5, 0.42)) * vec2(1.15, 1.02);
	float vig = smoothstep(0.42, 1.28, length(q));
	col *= mix(1.0, 0.42, vig);
	COLOR = vec4(col, 1.0);
}
