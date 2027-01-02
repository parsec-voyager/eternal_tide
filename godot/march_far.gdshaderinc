// How far each pixel's ray of a solid fractal's picture goes, in a picture of its own, for a fractal whose edges are smoothed:
// the light there is the next pass's (march_low.gdshaderinc), and the rays between four pixels start from how far theirs went
// (march_corners.gdshaderinc). Three of a headset's 10 bits a color hold it; beside the light there's no room for it.
#include "res://march_ray.gdshaderinc"
#include "res://march_eyes.gdshaderinc"
#include "res://march_blocks.gdshaderinc"

// The first pass's: how far each block of pixels has nothing of the fractal
uniform sampler2D first : filter_nearest, repeat_disable;

void vertex() {
	VERTEX = min(VERTEX, picture_used);
}

void fragment() {
	// (as march_low.gdshaderinc has them)
	vec2 across = FRAGCOORD.xy / picture_used * vec2(float(picture_eyes), 1.0);
	int eye = clamp(int(across.x), 0, picture_eyes - 1);
	vec3 along = normalize(picture_way(eye, vec2(2.0 * (across.x - float(eye)) - 1.0, 1.0 - 2.0 * across.y)));
	float pixel = max(length(dFdx(along)), length(dFdy(along)));
	ivec2 block = ivec2(FRAGCOORD.xy - vec2(float(eye) * each_eye().x, 0.0)) / BLOCK;
	float start = clear_told(texelFetch(first, block + ivec2(eye * blocks_each().x, 0), 0).rg);
	int steps;
	float far = met_at(eyes[4 * eye + 3].xyz, along, pixel, start, steps);
	COLOR = vec4(show == 1 ? shown(far, steps) : went_kept(far), 1.0);
}
