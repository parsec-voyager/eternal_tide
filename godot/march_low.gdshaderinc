// The solid fractals' vertex() and fragment() into a picture of fewer pixels than the view's (march_low.rs), which
// march_picture.gdshader lays over the view: each eye's beside the last, its rays the engine's.
#include "res://march_ray.gdshaderinc"
#include "res://march_eyes.gdshaderinc"
#include "res://march_blocks.gdshaderinc"
#if CURRENT_RENDERER == RENDERER_FORWARD_PLUS
#include "res://march_lined.gdshaderinc"
#endif

// The panel's Cavity or Outlines is on: what they go by is kept beside the light
uniform bool lined = false;
#ifdef WENT
// How far each pixel's ray goes, where a pass of its own has found that (march_far.gdshaderinc)
uniform sampler2D went : filter_nearest, repeat_disable;
#else
// The first pass's: how far each block of pixels has nothing of the fractal
uniform sampler2D first : filter_nearest, repeat_disable;
#endif

void vertex() {
	// (what it's drawn on is far bigger: kept to the pixels that are used)
	VERTEX = min(VERTEX, picture_used);
}

void fragment() {
	vec2 across = FRAGCOORD.xy / picture_used * vec2(float(picture_eyes), 1.0);
	int eye = clamp(int(across.x), 0, picture_eyes - 1);
	vec3 along = normalize(picture_way(eye, vec2(2.0 * (across.x - float(eye)) - 1.0, 1.0 - 2.0 * across.y)));
	// (an eye's picture is an even number of pixels across, so no two pixels measured by each other are two eyes')
	float pixel = max(length(dFdx(along)), length(dFdy(along)));
	vec3 from = eyes[4 * eye + 3].xyz;
	vec3 normal;
#ifdef WENT
	vec3 kept = texelFetch(went, ivec2(FRAGCOORD.xy), 0).rgb;
	float far = went_told(kept);
	vec3 light = light_from(from, along, pixel, far, normal);
	light = show == 1 ? kept : show == 2 ? shown(far, 0) : light;
#else
	ivec2 block = ivec2(FRAGCOORD.xy - vec2(float(eye) * each_eye().x, 0.0)) / BLOCK;
	float start = clear_told(texelFetch(first, block + ivec2(eye * blocks_each().x, 0), 0).rg);
	float far;
	vec3 light = marched(from, along, pixel, start, far, normal);
#endif
	COLOR = vec4(show == 3 ? along : show == 4 ? from : light, 1.0);
#if CURRENT_RENDERER == RENDERER_FORWARD_PLUS
	if (lined) {
		// (a test's numbers have no lines)
		bool met = show == 0 && normal != vec3(0.0);
		COLOR.a = way_kept(vec2(dot(normal, eyes[4 * eye].xyz), dot(normal, eyes[4 * eye + 1].xyz)), met);
		if (met && er_fog_in_materials && er_fog_distance > 0.0) {
			COLOR.rgb = light_kept(COLOR.rgb, far, er_fog_distance);
		}
	}
#endif
}
