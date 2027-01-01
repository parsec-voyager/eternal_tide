// A solid fractal's edges smoothed: after its picture (march_low.gdshaderinc), one ray more where the picture has an edge,
// into a second picture that lies half a pixel further along and down, so that each of its pixels is the corner where four
// of the picture's meet. The view has the mean of the two (march_picture.gdshader, march_solid.gdshader): an edge's steps
// are half as big there, and crawl less as the view turns. Where the four are alike it's their mean, and no ray's marched.
//
// A GPU draws some 32 pixels (the M1) or 128 (a Quest 3) together, as long as the longest of them takes, and few such groups
// have no edge. So a corner's ray starts where the nearest of the four ended and has STEPS_HERE steps: with both, what it
// costs is some 0.4 to 0.5 of the picture's own marching; without, 0.8 to 0.9 (simulated). One still under way then, 1 in 15,
// leaves the corner the mean of the four. (Worse: the mean of those further off than it got; going on from the next of them.)
#define STEPS_HERE 12
#include "res://march_ray.gdshaderinc"
#include "res://march_eyes.gdshaderinc"
#include "res://march_blocks.gdshaderinc"
#if CURRENT_RENDERER == RENDERER_FORWARD_PLUS
#include "res://march_lined.gdshaderinc"
#endif

// The picture, how far its rays went (march_far.gdshaderinc), and whether its fourth number is the way a surface faces
// (march_low.gdshaderinc's)
uniform sampler2D picture : filter_nearest, repeat_disable;
uniform sampler2D went : filter_nearest, repeat_disable;
uniform bool lined = false;
// An edge: the four differ by more than this in one of the three colors, as the screen shows them (0 to 1)
const float EDGE = 16.0 / 255.0;

void vertex() {
	VERTEX = min(VERTEX, picture_used);
}

void fragment() {
	ivec2 each = ivec2(round(each_eye()));
	int eye = clamp(int(FRAGCOORD.x) / each.x, 0, picture_eyes - 1);
	ivec2 at = ivec2(FRAGCOORD.xy) - ivec2(eye * each.x, 0);
	vec2 across = 2.0 * (vec2(at) + 1.0) / vec2(each) - 1.0;
	vec3 along = normalize(picture_way(eye, vec2(across.x, -across.y)));
	float pixel = max(length(dFdx(along)), length(dFdy(along)));
	vec4 four[4];
	vec3 light = vec3(0.0);
	vec3 least = vec3(1.0e9);
	vec3 most = vec3(0.0);
	for (int i = 0; i < 4; i++) {
		four[i] = texelFetch(picture, min(at + ivec2(i & 1, i >> 1), each - 1) + ivec2(eye * each.x, 0), 0);
		light += 0.25 * four[i].rgb;
		least = min(least, four[i].rgb);
		most = max(most, four[i].rgb);
	}
	// (near enough the screen's curve)
	vec3 apart = sqrt(min(most, vec3(1.0))) - sqrt(min(least, vec3(1.0)));
	bool edge = max(apart.r, max(apart.g, apart.b)) > EDGE;
	vec3 normal = vec3(0.0);
	float far = 0.0;
	if (edge) {
		// (a pixel short of the nearest: between the four it may stand out a little further)
		float start = reach;
		for (int i = 0; i < 4; i++) {
			start = min(start, went_told(texelFetch(went, min(at + ivec2(i & 1, i >> 1), each - 1) + ivec2(eye * each.x, 0), 0).rgb));
		}
		vec3 from = eyes[4 * eye + 3].xyz;
		int steps;
		far = met_at(from, along, pixel, start * (1.0 - pixel), steps);
		edge = steps < STEPS_HERE;
		if (edge) {
			light = light_from(from, along, pixel, far, normal);
		}
	}
	// (a test's: 3 and 4 as march_low.gdshaderinc's, 5 where a ray was marched)
	COLOR = vec4(show == 3 ? along : show == 4 ? eyes[4 * eye + 3].xyz : show == 5 ? vec3(edge ? 1.0 : 0.0) : light, 1.0);
#if CURRENT_RENDERER == RENDERER_FORWARD_PLUS
	if (lined) {
		if (edge) {
			COLOR.a = way_kept(vec2(dot(normal, eyes[4 * eye].xyz), dot(normal, eyes[4 * eye + 1].xyz)), normal != vec3(0.0));
		} else {
			vec3 ways = vec3(0.0);
			int met = 0;
			for (int i = 0; i < 4; i++) {
				vec3 way;
				if (way_told(four[i].a, way)) {
					ways += way;
					met++;
				}
			}
			COLOR.a = way_kept(met > 0 ? normalize(ways).xy : vec2(0.0), met >= 2);
		}
	}
#endif
}
