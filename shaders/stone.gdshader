shader_type canvas_item;

// 1 quiets the white highlight on a hold-line stone. 0 leaves ordinary stones alone.
uniform float quiet : hint_range(0.0, 1.0) = 0.0;

void fragment() {
	vec4 tex = texture(TEXTURE, UV);
	float white = min(tex.r, min(tex.g, tex.b));
	float hot = smoothstep(0.40, 0.68, white);
	vec3 settled = tex.rgb * vec3(0.32, 0.38, 0.44);
	tex.rgb = mix(tex.rgb, settled, hot * quiet);
	COLOR = tex * COLOR;
}
