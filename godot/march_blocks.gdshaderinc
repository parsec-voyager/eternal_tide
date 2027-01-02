// The blocks of pixels that a solid fractal's picture has a first pass for (march_first.gdshaderinc draws it,
// march_low.gdshaderinc starts from it), each eye's beside the last. After march_eyes.gdshaderinc.

// Pixels across and down a block. Over 63 views on dives (24 December 2026, simulated) the bulb's rays had 0.51, 0.50, 0.54,
// 0.59 and 0.64 of the work with blocks of 2, 3, 4, 6 and 8, the first pass's own in it.
const int BLOCK = 4;

// An eye's part of the picture, in pixels
vec2 each_eye() {
	return picture_used / vec2(float(picture_eyes), 1.0);
}

ivec2 blocks_each() {
	return (ivec2(round(each_eye())) + BLOCK - 1) / BLOCK;
}

// How far a block's rays are clear, as the first pass's picture keeps it: a headset's has 10 bits a color, so two of
// them hold how many times 2 it's under the reach, DOUBLINGS at most (a step of theirs is 1 in 40,000 of it; a hair less
// is kept, never more)
const float DOUBLINGS = 40.0;

vec2 clear_kept(float far) {
	float at = 1023.0 * clamp(1.0 + log2(max(far, TINY) / reach) / DOUBLINGS, 0.0, 1.0);
	return vec2(floor(at) / 1023.0, floor(1023.0 * fract(at)) / 1023.0);
}

// How far a ray went, in the same way but to a float's last digits, as its picture keeps it (march_far.gdshaderinc)
vec3 went_kept(float far) {
	if (far >= reach) {
		return vec3(1.0);
	}
	float at = 1023.0 * clamp(1.0 + log2(max(far, TINY) / reach) / DOUBLINGS, 0.0, 0.9999);
	float next = 1023.0 * fract(at);
	return vec3(floor(at), floor(next), round(1023.0 * fract(next))) / 1023.0;
}

float went_told(vec3 kept) {
	vec3 digits = round(1023.0 * kept);
	return digits.x >= 1023.0 ? reach : reach * exp2(DOUBLINGS * ((digits.x + (digits.y + digits.z / 1023.0) / 1023.0) / 1023.0 - 1.0));
}

float clear_told(vec2 kept) {
	float at = (round(1023.0 * kept.x) + kept.y) / 1023.0;
	// (1: nothing's in reach at all)
	return at <= 0.0 ? 0.0 : at >= 1.0 ? reach : reach * exp2(DOUBLINGS * (at - 1.0)) * (1.0 - 1.0 / 4096.0);
}
