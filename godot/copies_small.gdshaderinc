// What of a copies map is no bigger than how far off it is, or hardly (cut.rs's LARGE): nearly all of a tree in view.
// There its ends' middles tell a solid as true as a float can, where one right beside the eye needs
// copies.gdshaderinc's own numbers. A corner costs a headset a tenth of the steps so, and a view has a million.
//
// An instance's transform and custom data (the engine's copies/shown.rs, laid out by crates/godot/src/copies/batch.rs):
// where its middle is from the batch's eye, or its two ends' are, then its axis, then its measures; its color; and
// which piece it's of.
#include "res://copies.gdshaderinc"

varying flat vec3 own_color;
// The fog (fog.gdshaderinc) over a solid a few pixels wide, worked out at its corners and not at each pixel, which was
// more than half of a pixel's work: over so small a one that's right to within a color's 256 steps, but not by the sun,
// whose glow is narrower. There, and over a bigger one, each pixel works out its own (is_told 0)
varying vec3 tint_told;
varying vec4 fog_told;
varying flat float is_told;
// Up to how many pixels a cone's radius is for that: its length is tens of times as much
const float FEW = 3.0;

// A color as light, packed in two numbers of 24 bits: red and green to a 65,536th, blue half in each
vec3 light_of(vec2 told) {
	uvec2 bits = uvec2(told);
	return vec3(vec2(bits >> 8u), float((bits.x & 255u) << 8u | (bits.y & 255u))) / 65535.0;
}

// The eye the picture's drawn from, from the drone's camera, in the batch's units
vec3 eye_from(mat4 inv_view, vec3 eye_offset) {
	return ((inv_view * vec4(eye_offset, 1.0)).xyz - drawn_from) / drawn_unit;
}

// Straight out from an axis toward the eye, a point of it being at from the eye, and how far that is
vec4 straight_out(vec3 at, vec3 axis) {
	vec3 out_way = dot(at, axis) * axis - at;
	float far = length(out_way);
	return vec4(out_way / max(far, TINY), far);
}

// How wide a box of so many units each way counts for (Form::wide(), its BRANCH), and how wide it is
vec2 box_wide(vec3 whole) {
	float longest = max(whole.x, max(whole.y, whole.z));
	float wide = max(min(whole.x, whole.y), min(max(whole.x, whole.y), whole.z));
	return vec2(min(wide, sqrt(wide * longest / 6.0)), wide);
}

struct CornerFog {
	ErMaterialFog over;
	float told;
};

// at is where the corner is in the view, from_eye the solid's middle or an end's, few whether it's a few pixels wide
CornerFog fog_at(vec3 at, vec3 from_eye, bool few, mat4 inv_view) {
	CornerFog fog = CornerFog(ErMaterialFog(vec3(1.0), vec4(0.0)), 0.0);
	if (few && !er_by_sun(from_eye)) {
		fog.over = er_material_fog(at, inv_view);
		fog.told = 1.0;
	}
	return fog;
}
