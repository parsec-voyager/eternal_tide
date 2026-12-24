shader_type spatial;
render_mode unshaded, cull_disabled, depth_draw_always, skip_vertex_transform, shadows_disabled;
// The pieces of a kind whose copies are tetrahedra at a tetrahedron's corners, half as big (copies_cells.gdshaderinc):
// KEPT has a bit for each corner there's one at.
//
// A place in one is told by four numbers that come to 1, how much of it is each corner's: 0 on the face across from
// that, 1 at the corner. The copy at a corner is where that's over a half, so in twos the first digit of one of the
// four is 1 there and the others' are 0; in the copy at one of its own corners the second digits are so, and on. Where
// all four have a 0 is a gap, what a copy has in its middle between those at its corners.
//DEFINES
#ifndef KEPT
#define KEPT 15
#endif
#include "res://copies_cells.gdshaderinc"

// (Few varyings: copies_cube.gdshader)
varying flat vec4 eye_in;
varying flat vec3 camera_in;
varying vec4 enters;
// Whose shade each of its walls has (er_wall()), er_seen_into(), and the face with whether the piece is by the sun
// (er_face_told())
varying flat vec4 told;
// The fog at the face's corners (er_corner_fog())
varying vec3 tint_in;
varying vec3 tint_on;
varying vec4 fog_in;
varying vec4 fog_on;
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
	vec4 across = vec4(equal(ivec4(face), ivec4(0, 1, 2, 3)));
	enters = 0.25 + vec4(VERTEX, 0.0) * CORNERS;
	if (dot(eye_in, across) >= 0.0 || er_out_of_view(middle, size, eye, VIEW_MATRIX, PROJECTION_MATRIX, EYE_OFFSET)) {
		VERTEX = vec3(0.0);
	} else {
		VERTEX = mat3(VIEW_MATRIX) * (drawn_unit * (middle - eye + own * VERTEX)) + EYE_OFFSET;
	}
	ErCornerFog corner = er_corner_fog(VERTEX, 2.0 * OUT * size / length(middle - eye), EYE_OFFSET, INV_VIEW_MATRIX);
	tint_in = corner.tint;
	tint_on = corner.tint_on;
	fog_in = corner.fog;
	fog_on = corner.fog_on;
	told = vec4(INSTANCE_CUSTOM.xy, er_seen_into(length(camera_in), 2.0), er_face_told(face, middle - eye));
	for (int k = 0; k < 4; k++) {
		lit[k] = vec4(er_look(face_colors[k], axes * er_out(k), mat4(1.0)), 0.0);
	}
}

// Which of four is the least
int er_least(vec4 t) {
	int a = t.x <= t.y ? 0 : 1;
	int b = t.z <= t.w ? 2 : 3;
	return min(t.x, t.y) <= min(t.z, t.w) ? a : b;
}

void fragment() {
	// The ray: from where it comes into the piece, by so many times as far as that is from the eye; from is that, a
	// hair on (OVER)
	int told_face = int(told.w + 0.5);
	int face = told_face & 3;
	vec4 start = mix(enters, vec4(0.0), equal(ivec4(face), ivec4(0, 1, 2, 3)));
	vec4 way = start - eye_in;
	bvec4 on = greaterThan(way, vec4(0.0));
	vec4 slope = 1.0 / max(abs(way), vec4(1.0e-12));
	vec4 from = start + mix(vec4(-OVER), vec4(OVER), on);
	// How far along it is (face: the one it came there by), and whose wall that is: its side and corner
	float far = 0.0;
	int wall = er_wall(told.xy, face);
	float wall_side = 1.0;
	// How far off the copy it's in is, squared
	float away = dot(camera_in, camera_in);
	float share = er_share(FRAGCOORD.xy);
	float whole_below = er_whole_below(2.0, share);
	bool whole = 1.0 < whole_below * away;
	if (!whole) {
		// How many copies fit along a side at the last level it's seen into there
		int least = 1 << er_least_levels(told.z, share);
		int many = least;
		// Where it's out of the copy that's seen into by more levels than that, and by which face
		float until = NEVER;
		int until_face = face;
		for (int step_ = 0; step_ < STEPS; step_++) {
			vec4 at = from + far * way;
			if (min(min(at.x, at.y), min(at.z, at.w)) < 0.0) {
				break;
			}
			// All the levels at once, a digit each: the first at which none of the four has a 1
			ivec4 places = ivec4(at * float(many));
			int gap = ~(places.x | places.y | places.z | places.w) & (many - 1);
			bool through = gap != 0;
#if KEPT != 15
			// (or where the one that has it is a corner there's nothing at, if that's sooner: out of that copy)
			ivec4 bare = places * ((ivec4(~KEPT) >> ivec4(0, 1, 2, 3)) & ivec4(1));
			int nothing = (bare.x | bare.y | bare.z | bare.w) & (many - 1);
			through = through && gap > nothing;
			gap = max(gap, nothing);
#endif
			int digit = gap == 0 ? 0 : findMSB(gap);
			float side = float(1 << digit) / float(many);
			vec4 low = vec4(places >> digit) * side;
			if (gap == 0) {
				// In a copy, that's whole or seen into by a level more
				vec3 middle = -camera_in;
				for (int k = 0; k < 4; k++) {
					middle += low[k] * CORNERS[k].xyz;
				}
				away = dot(middle, middle);
				whole = side * side < whole_below * away;
				if (whole) {
					break;
				}
			}
			// Out of it by a face; or if it's a gap, into the copy at a corner by its face there
			vec4 ends = mix(at - low, through ? low + side - at : vec4(NEVER), on);
			ends = (ends + OVER) * slope;
			int out_by = er_least(ends);
			float next = far + ends[out_by];
			if (gap == 0) {
				until = next;
				until_face = out_by;
				many *= 2;
				continue;
			}
			far = min(next, until);
			face = next > until ? until_face : out_by;
			if (next > until) {
				until = NEVER;
				many = least;
			} else if (on[face]) {
				wall = face;
				wall_side = side;
			}
		}
	}
	if (!whole) {
		discard;
	}
	// (what the faces it can meet are together along it)
	vec4 weights = max(way, vec4(0.0));
	vec3 mean = (lit * weights).rgb / max(dot(weights, vec4(1.0)), TINY) * mean_shade;
	vec3 seen = EYE_OFFSET + (VERTEX - EYE_OFFSET) * (1.0 + far);
	ErMaterialFog fog = ErMaterialFog(tint_in + far * tint_on, fog_in + far * fog_on);
	if (told_face >= BY_SUN_TOLD) {
		fog = er_material_fog(seen, INV_VIEW_MATRIX);
	}
	ALBEDO = er_wall_color(lit[face].rgb, shades[wall], mean, wall_side, away) * fog.tint;
	FOG = fog.fog;
	ROUGHNESS = NO_LINES;
	if (show != 0) {
		ALBEDO = er_shown(seen);
		FOG = vec4(0.0);
	}
#ifdef DRAWN_ONCE
	ALPHA = 1.0;
#endif
}
