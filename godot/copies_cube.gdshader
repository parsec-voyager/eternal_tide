shader_type spatial;
render_mode unshaded, cull_disabled, depth_draw_always, skip_vertex_transform, shadows_disabled;
// The pieces of a kind whose copies are cubes in a cube, FACTOR to a side (copies_cells.gdshaderinc).
//
// A piece is seen into by up to LEVELS levels of copies, so along an axis it's CELLS cells of the last level's size.
// Most of what's missing is whole slabs across an axis. So UP has a number for each axis and level: the cells along that
// axis, a bit each, whose slab isn't in a gap of that level's or a bigger one's; and DOWN has them counted from the high
// end, for a ray that goes down the axis. Both have a last bit past the end, where the piece is left. The end of the
// widest gap a ray is in along an axis is then the next bit that's there, whatever level's gap that is.
//
// KEPT has a bit for each place there's a copy at, (x FACTOR + y) FACTOR + z; and HOLES says that some of the others are
// in none of the missing slabs
//DEFINES
#ifndef FACTOR
#define FACTOR 3
#define LEVELS 3
#define CELLS 27
#define UP { uvec3(0xfffffffu), uvec3(0xffc01ffu), uvec3(0xf1c01c7u), uvec3(0xd140145u) }
#define DOWN UP
#define KEPT 0x5140145
#endif
#include "res://copies_cells.gdshaderinc"

const float F = float(FACTOR);
const float ALONG = float(CELLS);
const uvec3 THERE_UP[LEVELS + 1] = UP;
const uvec3 THERE_DOWN[LEVELS + 1] = DOWN;
// How many copies of a level fit along a side
const float MANY[5] = { 1.0, F, F * F, F * F * F, F * F * F * F };

// (Few varyings: the headset takes 28 and a Mac 31, however small each is, and 15 of them are Godot's own)
// The eye and the drone's camera from the piece's middle, and where the ray comes into it
varying flat vec3 eye_in;
varying flat vec3 camera_in;
varying vec3 enters;
// Whose shade each of its walls has (er_wall()), er_seen_into(), and the face with whether the piece is by the sun
// (er_face_told())
varying flat vec4 told;
// The fog at the face's corners (er_corner_fog())
varying vec3 tint_in;
varying vec3 tint_on;
varying vec4 fog_in;
varying vec4 fog_on;
// The faces across x, y and z as they're lit: those at the low ends, and at the high. (Which of two a ray meets goes by
// the ray: inside a piece that's beside the eye it's either, by the copy.) Two colors in one (er_two_colors())
varying flat uvec3 lit_x;
varying flat uvec3 lit_y;
varying flat uvec3 lit_z;

void vertex() {
	// (three faces of four corners each: those of the three that face the eye, made at the high ends)
	mat3 own = mat3(MODEL_MATRIX);
	float size = length(own[0]);
	vec3 eye = er_eye(INV_VIEW_MATRIX, EYE_OFFSET);
	vec3 middle = MODEL_MATRIX[3].xyz - gone;
	mat3 axes = mat3(own[0] / size, own[1] / size, own[2] / size);
	eye_in = ((eye - middle) * axes) / size;
	camera_in = (-middle * axes) / size;
	vec3 toward = mix(vec3(-1.0), vec3(1.0), greaterThanEqual(eye_in, vec3(0.0)));
	int face = VERTEX_ID / 4;
	vec3 across = vec3(equal(ivec3(face), ivec3(0, 1, 2)));
	enters = VERTEX * toward;
	if (dot(abs(eye_in), across) <= 0.5 || er_out_of_view(middle, size, eye, VIEW_MATRIX, PROJECTION_MATRIX, EYE_OFFSET)) {
		VERTEX = vec3(0.0);
	} else {
		VERTEX = mat3(VIEW_MATRIX) * (drawn_unit * (middle - eye + own * enters)) + EYE_OFFSET;
	}
	ErCornerFog corner = er_corner_fog(VERTEX, 2.0 * OUT * size / length(middle - eye), EYE_OFFSET, INV_VIEW_MATRIX);
	tint_in = corner.tint;
	tint_on = corner.tint_on;
	fog_in = corner.fog;
	fog_on = corner.fog_on;
	told = vec4(INSTANCE_CUSTOM.xy, er_seen_into(length(camera_in), F), er_face_told(face, middle - eye));
	lit_x = er_two_colors(er_look(face_colors[0], -axes[0], mat4(1.0)), er_look(face_colors[1], axes[0], mat4(1.0)));
	lit_y = er_two_colors(er_look(face_colors[2], -axes[1], mat4(1.0)), er_look(face_colors[3], axes[1], mat4(1.0)));
	lit_z = er_two_colors(er_look(face_colors[4], -axes[2], mat4(1.0)), er_look(face_colors[5], axes[2], mat4(1.0)));
}

// Which of three is the most, as a 1 there
vec3 er_most(vec3 t) {
	return t.x >= t.y && t.x >= t.z ? vec3(1.0, 0.0, 0.0) : t.y >= t.z ? vec3(0.0, 1.0, 0.0) : vec3(0.0, 0.0, 1.0);
}

// The cells along each axis that aren't in a gap, for a ray that goes up those axes
uvec3 er_there(int level, bvec3 up) {
	uvec3 high = THERE_UP[level];
	uvec3 low = THERE_DOWN[level];
	return uvec3(up.x ? high.x : low.x, up.y ? high.y : low.y, up.z ? high.z : low.z);
}

// Which place in the copy that holds it a copy is at that's one of so many along the piece's side: its digit
int er_place(vec3 at, vec3 toward, float many) {
	vec3 index = floor(((at - 0.5) * toward + 0.5) * many);
	vec3 digit = index - F * floor((index + 0.5) / F);
	return int(dot(digit, vec3(F * F, F, 1.0)) + 0.5);
}

void fragment() {
	// The ray: from where it comes in, by so many times as far as that is from the eye. From here on each axis is taken
	// the way the ray goes along it, from the end it comes from (0) to the other (1)
	int told_face = int(told.w + 0.5);
	vec3 across = vec3(equal(ivec3(told_face & 3), ivec3(0, 1, 2)));
	vec3 start = mix(enters, sign(enters) * 0.5, across);
	vec3 way = start - eye_in;
	bvec3 up = greaterThanEqual(way, vec3(0.0));
	vec3 toward = mix(vec3(-1.0), vec3(1.0), up);
	vec3 speed = max(abs(way), vec3(1.0e-12));
	vec3 slope = 1.0 / speed;
	vec3 from = start * toward + 0.5;
	vec3 camera = camera_in * toward + 0.5;
	// How far along it is, that place (a hair on: OVER), and across which axis it came there (a 1 there)
	float far = 0.0;
	vec3 at = from + OVER;
	vec3 axis = across;
	// How far off the copy it's in is, squared
	float away = dot(camera_in, camera_in);
	float share = er_share(FRAGCOORD.xy);
	float whole_below = er_whole_below(F, share);
	bool whole = 1.0 < whole_below * away;
	if (!whole) {
		// How many levels of copies it's seen into there
		int least = min(er_least_levels(told.z, share), LEVELS);
		int level = least;
		uvec3 there = er_there(level, up);
		// Where it's out of the copy that's seen into by more levels than that, and across which axis
		float until = NEVER;
		vec3 until_axis = across;
		for (int step_ = 0; step_ < STEPS; step_++) {
			at = from + OVER + far * speed;
			if (max(at.x, max(at.y, at.z)) >= 1.0) {
				break;
			}
			uvec3 cell = uvec3(at * ALONG);
			uvec3 gaps = findLSB(there >> cell);
			bool through = (gaps.x | gaps.y | gaps.z) != 0u;
			vec3 out_by = axis;
			float next = far;
			if (through) {
				// In gaps: on to the end of the last of them
				vec3 ends = mix((vec3(cell + gaps) / ALONG - from) * slope, vec3(0.0), equal(gaps, uvec3(0u)));
				out_by = er_most(ends);
				next = max(far, dot(ends, out_by));
			}
#ifdef HOLES
			// (or in a place there's nothing at, though there is in its slabs: out of the biggest such)
			for (int k = 1; k <= level && !through; k++) {
				if (((KEPT >> er_place(at, toward, MANY[k])) & 1) == 0) {
					vec3 ends = ((floor(at * MANY[k]) + 1.0) / MANY[k] - from) * slope;
					out_by = er_most(-ends);
					next = max(far, dot(ends, out_by));
					through = true;
				}
			}
#endif
			if (through) {
				far = next;
				axis = out_by;
				if (far > until) {
					far = until;
					axis = until_axis;
					until = NEVER;
					level = least;
					there = er_there(level, up);
				}
				continue;
			}
			// In a copy, that's whole or seen into by a level more
			float many = MANY[level];
			vec3 low = floor(at * many);
			vec3 middle = (low + 0.5) / many - camera;
			away = dot(middle, middle);
			whole = level == LEVELS || 1.0 < whole_below * away * many * many;
			if (whole) {
				break;
			}
			vec3 ends = ((low + 1.0) / many - from) * slope;
			until_axis = er_most(-ends);
			until = dot(ends, until_axis);
			level++;
			there = er_there(level, up);
		}
	}
	if (!whole) {
		discard;
	}
	// Whose wall it met: that of the biggest copy that begins there, by its side and digit; or the piece's own
	float begins = floor(dot(at, axis) * ALONG);
	int wall_level = LEVELS;
	bool on = true;
	for (int k = 0; k < LEVELS; k++) {
		begins /= F;
		on = on && fract(begins + 0.01) < 0.1;
		wall_level -= on ? 1 : 0;
	}
	int face = int(dot(axis, vec3(0.0, 2.0, 4.0)) + 0.5) + (dot(toward, axis) > 0.0 ? 0 : 1);
	int wall = er_wall(told.xy, face);
	float wall_side = 1.0;
	if (wall_level > 0) {
		wall = er_place(at, toward, MANY[wall_level]);
		wall_side = 1.0 / MANY[wall_level];
	}
	// The faces it can meet, and what they are together along it
	mat3 lit = mat3(er_color_of(lit_x, up.x), er_color_of(lit_y, up.y), er_color_of(lit_z, up.z));
	vec3 mean = lit * (speed / dot(speed, vec3(1.0))) * mean_shade;
	vec3 seen = EYE_OFFSET + (VERTEX - EYE_OFFSET) * (1.0 + far);
	ErMaterialFog fog = ErMaterialFog(tint_in + far * tint_on, fog_in + far * fog_on);
	if (told_face >= BY_SUN_TOLD) {
		fog = er_material_fog(seen, INV_VIEW_MATRIX);
	}
	ALBEDO = er_wall_color(lit * axis, shades[wall], mean, wall_side, away) * fog.tint;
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
