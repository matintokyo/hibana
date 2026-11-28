shader_type canvas_item;

// Keeps the seal's light and dark, and paints them green once the hop is done.
void fragment() {
	vec4 tex = texture(TEXTURE, UV);
	float light = max(tex.r, max(tex.g, tex.b));
	tex.rgb = vec3(0.2, 0.95, 0.38) * light;
	COLOR = tex * COLOR;
}
