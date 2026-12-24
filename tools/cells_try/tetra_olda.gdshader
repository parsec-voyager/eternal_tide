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

void fragment() {
	// The ray in the copy it's at: from where it comes into the piece, by so many times as far as that is from the eye
	vec4 start = enters * (1.0 - across);
	vec4 way = start - eye_in;
	// (what the faces it can meet are together along it)
	vec4 weights = max(way, vec4(0.0));
	vec3 mean_color = (lit * weights).rgb / max(dot(weights, vec4(1.0)), TINY) * mean_shade;
	// The copy: its side, its middle from the camera, and the corners it and those that hold it are at, 2 bits each
	float side = 1.0;
	vec3 middle = -camera_in;
	int path = 0;
	int down = 0;
	float far = 0.0;
	// The face the ray came in by, and whose wall that is: its side and corner (-1: the piece's own, or bigger)
	int face = int(dot(across, vec4(0.0, 1.0, 2.0, 3.0)) + 0.5);
	float wall_side = 1.0;
	int wall = -1;
	int own_face = face;
	float away = dot(middle, middle);
	float whole_below = er_whole_below(2.0, FRAGCOORD.xy);
	bool whole = 1.0 < whole_below * away;
	bool left = false;
	// The copy it goes into next (-1: the one it's at the place of, or none: the middle, between them)
	int next = -1;
	bool between = false;
	for (int step_ = 0; step_ < STEPS && !whole; step_++) {
		if (next < 0 && !between) {
			vec4 at = start + far * way;
			next = at.x >= 0.5 ? 0 : at.y >= 0.5 ? 1 : at.z >= 0.5 ? 2 : at.w >= 0.5 ? 3 : -1;
		}
		between = false;
		if (next >= 0) {
			vec4 corner = er_corner_at(next);
			middle += (0.5 * side) * CORNERS[next].xyz;
			side *= 0.5;
			start = 2.0 * start - corner;
			way *= 2.0;
			path = (path << 2) | next;
			down += 1;
			next = -1;
			if (((KEPT >> (path & 3)) & 1) == 0) {
				// (nothing at this corner: through it to where the ray leaves it)
				vec4 ends = mix(vec4(1.0e30), -start / min(way, vec4(-TINY)), lessThan(way, vec4(0.0)));
				int out_by = er_least(ends);
				far = max(far, ends[out_by]);
				face = out_by;
			} else {
				away = dot(middle, middle);
				whole = side * side < whole_below * away;
				continue;
			}
		} else {
			// Across the middle: into the copy at a corner, by its face there, or out by one of the holder's
			vec4 ends = (mix(vec4(0.0), vec4(0.5), greaterThan(way, vec4(0.0))) - start)
				/ mix(min(way, vec4(-TINY)), max(way, vec4(TINY)), greaterThan(way, vec4(0.0)));
			face = er_least(ends);
			far = max(far, ends[face]);
			if (way[face] > 0.0) {
				next = face;
				wall = face;
				wall_side = 0.5 * side;
				continue;
			}
		}
		// Out by a face: of its holder too, and so on, but for the one across from the corner it's at
		for (int up = 0; up < STEPS; up++) {
			if (down == 0) {
				left = true;
				break;
			}
			int own = path & 3;
			start = 0.5 * (start + er_corner_at(own));
			way *= 0.5;
			side *= 2.0;
			middle -= (0.5 * side) * CORNERS[own].xyz;
			path >>= 2;
			down -= 1;
			if (own == face) {
				between = true;
				break;
			}
		}
		if (left) {
			break;
		}
	}
	if (!whole) {
		discard;
	}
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
