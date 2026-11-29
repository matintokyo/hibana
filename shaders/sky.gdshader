shader_type canvas_item;

uniform vec4 sky_top : source_color = vec4(0.04, 0.063, 0.133, 1.0);
uniform vec4 sky_bottom : source_color = vec4(0.024, 0.027, 0.047, 1.0);
uniform vec4 moon_color : source_color = vec4(0.96, 0.93, 0.89, 1.0);
uniform vec4 glow_color : source_color = vec4(0.47, 0.59, 0.84, 1.0);
uniform vec2 moon_center = vec2(0.86, 0.075);
uniform float moon_radius = 0.020;
uniform float grain_amt = 0.008;

float hash(vec2 p) {
	vec3 q = fract(vec3(p.xyx) * 0.1031);
	q += dot(q, q.yzx + 33.33);
	return fract((q.x + q.y) * q.z);
}

void fragment() {
	vec2 uv = UV;
	float t = smoothstep(0.0, 0.9, uv.y);
	vec3 col = mix(sky_top.rgb, sky_bottom.rgb, t);
	// UV is 0–1 on both axes, so a disc drawn in UV is an oval on a
	// tall window. Scale X into the same pixel space as Y.
	vec2 m = uv - moon_center;
	m.x *= SCREEN_PIXEL_SIZE.y / SCREEN_PIXEL_SIZE.x;
	float md = length(m);
	float halo = smoothstep(moon_radius * 8.0, moon_radius, md);
	col += glow_color.rgb * halo * 0.50;
	float disc = smoothstep(moon_radius, moon_radius * 0.72, md);
	col = mix(col, moon_color.rgb, disc * 0.95);
	if (uv.y < 0.52) {
		vec2 grid = uv * vec2(48.0, 86.0);
		vec2 cell = floor(grid);
		float h = hash(cell);
		if (h > 0.986) {
			vec2 f = fract(grid) - vec2(0.5);
			float tw = 0.65 + 0.35 * sin(TIME * (1.1 + h * 4.0) + h * 40.0);
			float star = smoothstep(0.07 + h * 0.04, 0.0, length(f));
			col += vec3(0.88, 0.92, 1.0) * tw * star;
		}
	}
	float g = hash(floor(uv * vec2(180.0, 260.0) + vec2(TIME * 12.0, 0.0))) - 0.5;
	col += g * grain_amt;
	vec2 q = (uv - vec2(0.5, 0.42)) * vec2(1.15, 1.02);
	float vig = smoothstep(0.72, 1.45, length(q));
	col *= mix(1.0, 0.84, vig);
	COLOR = vec4(col, 1.0);
}
