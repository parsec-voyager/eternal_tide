shader_type spatial;
render_mode unshaded, depth_draw_always, cull_disabled, skip_vertex_transform, shadows_disabled;
// The pieces of a kind whose copies are tetrahedra at a tetrahedron's corners, half as big (copies_cells.gdshaderinc):
// KEPT has a bit for each corner there's one at.
//
// A place in one is told by four numbers that come to 1, how much of it is each corner's: 0 on the face across from
// that, 1 at the corner. The copy at a corner is where that's over a half, and its own four are twice as much, less 1
// for that corner's; so going into a copy and out again is exact.
//DEFINES
#ifndef KEPT
#define KEPT 15
#endif
#include "res://copies_cells.gdshaderinc"

varying flat vec4 eye_in;
varying flat vec3 camera_in;
varying vec4 enters;
varying flat vec4 across;
varying flat vec2 walls;
// The faces as they're lit
varying flat mat4 lit;

// The corners, each as far from the middle as a unit cube's, and so the ways across from them as long
const mat4 CORNERS = mat4(vec4(-0.5, -0.5, -0.5, 0.0), vec4(0.5, 0.5, -0.5, 0.0), vec4(0.5, -0.5, 0.5, 0.0), vec4(-0.5, 0.5, 0.5, 0.0));

vec3 er_out(int face) {
	return -CORNERS[face].xyz * 1.1547005383792515;
}

void vertex() {
	// (each face's three corners in turn)
	mat3 own = mat3(MODEL_MATRIX);
	float size = length(own[0]);
	vec3 eye = er_eye(INV_VIEW_MATRIX, EYE_OFFSET);
	vec3 middle = MODEL_MATRIX[3].xyz - gone;
	mat3 axes = mat3(own[0] / size, own[1] / size, own[2] / size);
	eye_in = 0.25 + vec4(((eye - middle) * axes) / size, 0.0) * CORNERS;
	camera_in = (-middle * axes) / size;
	int face = VERTEX_ID / 3;
	across = vec4(equal(ivec4(face), ivec4(0, 1, 2, 3)));
	enters = 0.25 + vec4(VERTEX, 0.0) * CORNERS;
	walls = INSTANCE_CUSTOM.xy;
	if (dot(eye_in, across) >= 0.0 || er_out_of_view(middle, size, eye, VIEW_MATRIX, PROJECTION_MATRIX, EYE_OFFSET)) {
		VERTEX = vec3(0.0);
	} else {
		VERTEX = mat3(VIEW_MATRIX) * (drawn_unit * (middle - eye + own * VERTEX)) + EYE_OFFSET;
	}
	for (int k = 0; k < 4; k++) {
		lit[k] = vec4(er_look(face_colors[k], axes * er_out(k), mat4(1.0)), 0.0);
	}
}

vec4 er_corner_at(int k) {
	return vec4(equal(ivec4(k), ivec4(0, 1, 2, 3)));
}

// Which of four is the least
int er_least(vec4 t) {
	int a = t.x <= t.y ? 0 : 1;
	int b = t.z <= t.w ? 2 : 3;
	return min(t.x, t.y) <= min(t.z, t.w) ? a : b;
}

// How far on the ray is taken to be of where it's told, so that where it comes to a face it's past that
const float OVER = 1.0e-5;

void fragment() {
	vec4 start = enters * (1.0 - across);
	vec4 way = start - eye_in;
	vec4 weights = max(way, vec4(0.0));
	bvec4 on = greaterThan(way, vec4(0.0));
	vec4 slope = 1.0 / max(abs(way), vec4(1.0e-12));
	vec4 from = start + mix(vec4(-OVER), vec4(OVER), on);
	int face = int(dot(across, vec4(0.0, 1.0, 2.0, 3.0)) + 0.5);
	int own_face = face;
	int wall = -1;
	float wall_side = 1.0;
	float far = 0.0;
	float away = dot(camera_in, camera_in);
	float whole_below = er_whole_below(2.0, FRAGCOORD.xy);
	bool whole = 1.0 < whole_below * away;
	if (!whole) {
		float farthest = sqrt(away) + OUT;
		int least = max(int(floor(-0.5 * log2(whole_below * farthest * farthest) - 1.0e-3)) + 1, 1);
		int many = 1 << least;
		float until = 1.0e30;
		int until_face = face;
		for (int step_ = 0; step_ < STEPS; step_++) {
			vec4 at = from + far * way;
			if (min(min(at.x, at.y), min(at.z, at.w)) < 0.0) {
				break;
			}
			float side = 1.0 / float(many);
			ivec4 places = ivec4(at * float(many));
			int none = ~(places.x | places.y | places.z | places.w) & (many - 1);
			if (none == 0) {
				vec4 low = vec4(places) * side;
				vec3 middle = mat3(CORNERS[0].xyz, CORNERS[1].xyz, CORNERS[2].xyz) * low.xyz + CORNERS[3].xyz * low.w - camera_in;
				away = dot(middle, middle);
				if (side * side < whole_below * away) {
					whole = true;
					break;
				}
				vec4 ends = mix((at - low + OVER) * slope, vec4(1.0e30), on);
				until_face = er_least(ends);
				until = far + ends[until_face];
				many *= 2;
				continue;
			}
			int bit = findMSB(none);
			side *= float(1 << bit);
			vec4 low = vec4(places >> bit) * side;
			vec4 ends = (mix(at - low, low + side - at, on) + OVER) * slope;
			face = er_least(ends);
			far += ends[face];
			if (far > until) {
				far = until;
				face = until_face;
				until = 1.0e30;
				many = 1 << least;
			} else if (on[face]) {
				wall = face;
				wall_side = side;
			}
		}
	}
	if (!whole) {
		discard;
	}
	vec3 mean_color = (lit * weights).rgb / max(dot(weights, vec4(1.0)), TINY) * mean_shade;
	vec3 at = EYE_OFFSET + (VERTEX - EYE_OFFSET) * (1.0 + far);
	ErMaterialFog fog = er_material_fog(at, INV_VIEW_MATRIX);
	vec3 shade = shades[wall < 0 ? er_wall(walls, own_face) : wall];
	ALBEDO = er_wall_color(lit[face].rgb, shade, mean_color, wall_side, away) * fog.tint;
	FOG = fog.fog;
	ROUGHNESS = NO_LINES;
	ALPHA = 1.0;
	if (show != 0) {
		ALBEDO = er_shown(at);
		FOG = vec4(0.0);
	}
}
