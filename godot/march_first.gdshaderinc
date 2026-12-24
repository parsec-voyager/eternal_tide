// A first, coarse pass before a solid fractal's picture (march_low.gdshaderinc, march_low.rs): a ray for every BLOCK by
// BLOCK pixels of it, marched as far as the fractal is clear of all of theirs, which start from there. Far from a wall
// those pixels' rays would all take the same steps. (Cone marching, as it's called; written from the idea alone.)
#include "res://march_eyes.gdshaderinc"
#include "res://march_blocks.gdshaderinc"

// A block's ray ends where its next step would clear less than this share of how far its pixels are from it: beside a
// wall theirs do better
const float GAINED = 0.25;

void vertex() {
	VERTEX = min(VERTEX, vec2(blocks_each() * ivec2(picture_eyes, 1)));
}

// The way a place in an eye's part of the picture looks, in pixels from its corner
vec3 pixel_way(int eye, vec2 at) {
	at = at / each_eye() * 2.0 - 1.0;
	return normalize(picture_way(eye, vec2(at.x, -at.y)));
}

// How far from a place the fractal is clear of every ray whose way is within wide of along's (both a unit long)
float cleared(vec3 from, vec3 along, float wide) {
	float far = 0.0;
	float sure = 0.0;
	float clear_before = 0.0;
	float went = 0.0;
	for (int steps = 0; steps < MOST_STEPS; steps++) {
		// (such a ray is at most this far from this one's point, so what's clear about that is clear about the ray's but
		// for as much)
		float around = wide * far;
		float clear = step_from(from + far * along, around) - around;
		if (went > clear_before && clear + clear_before < went) {
			far = sure;
			went = 0.0;
			clear_before = 0.0;
			continue;
		}
		sure = far + max(clear, 0.0);
		if (clear <= GAINED * around || sure > reach) {
			break;
		}
		went = RELAX * clear;
		clear_before = clear;
		far += went;
	}
	return sure;
}

void fragment() {
	ivec2 block = ivec2(FRAGCOORD.xy);
	int across = blocks_each().x;
	int eye = clamp(block.x / across, 0, picture_eyes - 1);
	block.x -= eye * across;
	vec2 corner = vec2(BLOCK * block);
	vec3 along = pixel_way(eye, corner + 0.5 * float(BLOCK));
	float wide = 0.0;
	for (int i = 0; i < 4; i++) {
		vec2 at = corner + 0.5 + float(BLOCK - 1) * vec2(float(i & 1), float(i >> 1));
		wide = max(wide, length(pixel_way(eye, at) - along));
	}
	COLOR = vec4(clear_kept(cleared(eyes[4 * eye + 3].xyz, along, wide)), 0.0, 1.0);
}
