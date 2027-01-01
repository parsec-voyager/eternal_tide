shader_type spatial;
render_mode unshaded, cull_disabled, depth_draw_always, fog_disabled, shadows_disabled;
// A solid fractal's picture laid over the screen's view as march_picture.gdshader does, but as a solid thing's: with
// the way each pixel's surface faces, how far off it is and that it's all one piece, in Godot's pictures of the normals
// and the depth, where the panel's Cavity and Outlines (lines.gd) find them as they do any other map's.
#include "res://march_axes.gdshaderinc"
#include "res://march_eyes.gdshaderinc"
#include "res://march_lined.gdshaderinc"
#include "res://fog.gdshaderinc"

uniform sampler2D picture : filter_linear, repeat_disable;
// The corners between its pixels, where it has them (march_corners.gdshaderinc): the view has the mean of the two
uniform sampler2D corners : filter_linear, repeat_disable;
uniform bool smoothed = false;
// Any one of the numbers a piece may have (the engine's numbered())
const float PIECE = 64.0 / 127.0;

// The way a pixel looks (the map's axes, and the view's)
varying vec3 way;
varying vec3 ray;

void vertex() {
	POSITION = vec4(VERTEX.xy, 1.0e-7, 1.0);
	way = corner_way(VERTEX.xy, INV_PROJECTION_MATRIX, INV_VIEW_MATRIX, vec3(0.0));
	vec4 corner = INV_PROJECTION_MATRIX * vec4(VERTEX.xy, 1.0, 1.0);
	ray = corner.xyz / corner.w;
	if (!pictured(INV_PROJECTION_MATRIX, INV_VIEW_MATRIX, vec3(0.0), 0)) {
		POSITION = vec4(2.0, 2.0, 2.0, 1.0);
	}
}

// The ways the surfaces face in the four pixels about a place in one of the two, each by its share (their sum), and in the
// fourth number the share that met anything
vec4 ways_about(sampler2D kept, vec2 at) {
	ivec2 corner = ivec2(floor(at - 0.5));
	vec2 share = fract(at - 0.5);
	vec4 sum = vec4(0.0);
	for (int i = 0; i < 4; i++) {
		ivec2 one = ivec2(i & 1, i >> 1);
		vec3 way_;
		if (way_told(texelFetch(kept, clamp(corner + one, ivec2(0), ivec2(picture_used) - 1), 0).a, way_)) {
			vec2 by = mix(1.0 - share, share, vec2(one));
			sum += by.x * by.y * vec4(way_, 1.0);
		}
	}
	return sum;
}

void fragment() {
	vec2 place = (0.5 + vec2(0.5, -0.5) * in_picture(0, way).xy) * picture_used;
	vec2 at = clamp(place, vec2(0.5), picture_used - 0.5);
	ALBEDO = textureLod(picture, at / vec2(textureSize(picture, 0)), 0.0).rgb;
	vec4 kept = texelFetch(picture, ivec2(at), 0);
	bool met;
	if (smoothed) {
		vec2 beside = clamp(place - 0.5, vec2(0.5), picture_used - 0.5);
		ALBEDO = 0.5 * (ALBEDO + textureLod(corners, beside / vec2(textureSize(corners, 0)), 0.0).rgb);
		// (the lines go by how the way turns from one pixel to the next: in steps they'd crawl as the edges did)
		vec4 ways = ways_about(picture, at) + ways_about(corners, beside);
		met = ways.w >= 1.0;
		NORMAL = met ? normalize(ways.xyz) : vec3(0.0, 0.0, 1.0);
	} else {
		met = way_told(kept.a, NORMAL);
	}
	ROUGHNESS = met ? PIECE : 0.0;
	DEPTH = FRAGCOORD.z;
	if (met && er_fog_in_materials && er_fog_distance > 0.0) {
		vec4 there = PROJECTION_MATRIX * vec4(normalize(ray) * far_told(kept.rgb, er_fog_distance), 1.0);
		DEPTH = clamp(there.z / there.w, FRAGCOORD.z, 1.0);
	}
}
