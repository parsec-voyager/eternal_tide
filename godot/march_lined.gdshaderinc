// What the smaller picture (march_low.gdshaderinc) holds beside each ray's light for the panel's Cavity and Outlines
// (lines.gd), which go by which way the surface in a pixel faces and, for the fog in front of it, how far off it is:
// neither can be had without marching its ray, and that's done once. The way it faces is the picture's fourth number,
// how far off it is the lowest 2 bits of each color's 11, which change the light by 0.3% at the most (the screen's own
// steps are bigger). On the screen's renderer only.

// The way's two numbers across the view in the steps of Godot's picture of the normals (0 to 255 for -1 to 1), but for
// those all but edge-on to the eye: COLUMNS from FROM on across, ROWS up. With one more for where nothing was met that's
// 61,201 kinds, told by a half number's patterns, of which 30,720 of each sign are neither near nothing nor past its end
const uint COLUMNS = 240u;
const uint FROM = 8u;
const uint ROWS = 255u;
const uint A_SIGN = 30720u;
const uint FIRST = 1024u;
// How far off: exp(-distance / the fog's), in so many steps
const float FAR = 63.0;
// (the least light with all of its 2 lowest bits)
const float DARKEST = 1.0e-4;

float way_kept(vec2 way, bool met) {
	vec2 at = round((0.5 + 0.5 * way) * 255.0) - vec2(float(FROM), 0.0);
	uvec2 kept = uvec2(clamp(at, vec2(0.0), vec2(float(COLUMNS), float(ROWS)) - 1.0));
	uint which = met ? 1u + kept.x + COLUMNS * kept.y : 0u;
	return unpackHalf2x16(FIRST + which % A_SIGN + (which / A_SIGN << 15u)).x;
}

// (false: nothing was met there)
bool way_told(float kept, out vec3 way) {
	uint half_ = packHalf2x16(vec2(kept, 0.0));
	uint which = (half_ & 0x7fffu) - FIRST + (half_ >> 15u) * A_SIGN;
	uvec2 at = uvec2(FROM + (which - 1u) % COLUMNS, (which - 1u) / COLUMNS);
	way.xy = which == 0u ? vec2(0.0) : 2.0 * vec2(at) / 255.0 - 1.0;
	way.z = sqrt(max(1.0 - dot(way.xy, way.xy), 0.0));
	return which != 0u;
}

vec3 light_kept(vec3 light, float far, float fog) {
	uint share = uint(round(exp(-far / fog) * FAR));
	for (int c = 0; c < 3; c++) {
		uint half_ = packHalf2x16(vec2(max(light[c], DARKEST), 0.0));
		light[c] = unpackHalf2x16((half_ & 0xfffcu) | (share >> uint(2 * c) & 3u)).x;
	}
	return light;
}

float far_told(vec3 light, float fog) {
	uint share = 0u;
	for (int c = 0; c < 3; c++) {
		share |= (packHalf2x16(vec2(light[c], 0.0)) & 3u) << uint(2 * c);
	}
	return -log(max(float(share), 0.5) / FAR) * fog;
}
