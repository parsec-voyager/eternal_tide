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

void fragment() {
	vec2 at = clamp((0.5 + vec2(0.5, -0.5) * in_picture(0, way).xy) * picture_used, vec2(0.5), picture_used - 0.5);
	ALBEDO = textureLod(picture, at / vec2(textureSize(picture, 0)), 0.0).rgb;
	vec4 kept = texelFetch(picture, ivec2(at), 0);
	bool met = way_told(kept.a, NORMAL);
	ROUGHNESS = met ? PIECE : 0.0;
	DEPTH = FRAGCOORD.z;
	if (met && er_fog_in_materials && er_fog_distance > 0.0) {
		vec4 there = PROJECTION_MATRIX * vec4(normalize(ray) * far_told(kept.rgb, er_fog_distance), 1.0);
		DEPTH = clamp(there.z / there.w, FRAGCOORD.z, 1.0);
	}
}
