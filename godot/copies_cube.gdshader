shader_type spatial;
render_mode unshaded, cull_disabled, depth_draw_always, skip_vertex_transform, shadows_disabled;
// The pieces of a kind whose copies are cubes in a cube, FACTOR to a side (copies_cells.gdshaderinc). KEPT has a bit for
// each place there's one at, (x FACTOR + y) FACTOR + z; EMPTY one for each slab across x, y and z there's none in; and
// HOLES says there are others with none
//DEFINES
#ifndef FACTOR
#define FACTOR 3
#define KEPT 0x5140145
#define EMPTY 0x92
#endif
#include "res://copies_cells.gdshaderinc"

const float F = float(FACTOR);

// The eye and the drone's camera from the piece's middle, where the ray comes into it, and which face that's on
varying flat vec3 eye_in;
varying flat vec3 camera_in;
varying vec3 enters;
varying flat vec3 across;
varying flat vec2 walls;
// The faces across x, y and z as they're lit: those at the low ends, and at the high. (Which of two a ray meets goes by
// the ray: inside a piece that's beside the eye it's either, by the copy)
varying flat mat3 lit_low;
varying flat mat3 lit_high;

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
	across = vec3(equal(ivec3(face), ivec3(0, 1, 2)));
	enters = VERTEX * toward;
	walls = INSTANCE_CUSTOM.xy;
	if (dot(abs(eye_in), across) <= 0.5 || er_out_of_view(middle, size, eye, VIEW_MATRIX, PROJECTION_MATRIX, EYE_OFFSET)) {
		VERTEX = vec3(0.0);
	} else {
		VERTEX = mat3(VIEW_MATRIX) * (drawn_unit * (middle - eye + own * enters)) + EYE_OFFSET;
	}
	for (int k = 0; k < 3; k++) {
		lit_low[k] = er_look(face_colors[2 * k], -axes[k], mat4(1.0));
		lit_high[k] = er_look(face_colors[2 * k + 1], axes[k], mat4(1.0));
	}
}

// Which of three is the most, as a 1 there
vec3 er_most(vec3 t) {
	return t.x >= t.y && t.x >= t.z ? vec3(1.0, 0.0, 0.0) : t.y >= t.z ? vec3(0.0, 1.0, 0.0) : vec3(0.0, 0.0, 1.0);
}

// Of a place, by its digit along each axis: the axes across which its whole slab has nothing in it, as 1s
vec3 er_bare(vec3 digit) {
	return vec3((ivec3(EMPTY) >> (ivec3(0, FACTOR, 2 * FACTOR) + ivec3(digit))) & ivec3(1));
}

float er_number(vec3 digit) {
	return dot(digit, vec3(F * F, F, 1.0));
}

void fragment() {
	// The ray: from where it comes in, by so many times as far as that is from the eye; from is that from the low
	// corner, a hair on (OVER)
	vec3 start = mix(enters, sign(enters) * 0.5, across);
	vec3 way = start - eye_in;
	vec3 toward = mix(vec3(-1.0), vec3(1.0), greaterThanEqual(way, vec3(0.0)));
	vec3 ahead = 0.5 + 0.5 * toward;
	vec3 slope = 1.0 / max(abs(way), vec3(1.0e-12));
	vec3 from = start + 0.5 + OVER * toward;
	// How far along it is, that place, and across which axis it came there (a 1 there)
	float far = 0.0;
	vec3 at = from;
	vec3 axis = across;
	// How many levels of copies it's seen into there, and how far off that copy is, squared
	int levels = 0;
	float away = dot(camera_in, camera_in);
	float whole_below = er_whole_below(F, FRAGCOORD.xy);
	bool whole = 1.0 < whole_below * away;
	if (!whole) {
		int least = er_least_levels(whole_below, away, F);
		levels = least;
		// Where it's out of the copy that's seen into by more levels than that, and across which axis
		float until = NEVER;
		vec3 until_axis = across;
		for (int step_ = 0; step_ < STEPS; step_++) {
			at = from + far * way;
			if (any(greaterThan(abs(at - 0.5), vec3(0.5)))) {
				break;
			}
			// All the levels at once: how far it is along each axis to the end of the widest gap across it that this
			// is in (0: in none), and where in the last level's copy this is
			vec3 gaps = vec3(0.0);
			vec3 rest = at;
			float side = 1.0;
#ifdef HOLES
			float hole = 0.0;
			vec3 hole_axis = across;
#endif
			for (int level = 0; level < levels; level++) {
				rest *= F;
				vec3 digit = floor(rest);
				rest -= digit;
				side /= F;
				vec3 ends = abs(ahead - rest) * side + OVER;
				gaps = max(gaps, er_bare(digit) * ends);
#ifdef HOLES
				if (((KEPT >> int(er_number(digit) + 0.5)) & 1) == 0) {
					vec3 out_by = er_most(-ends * slope);
					float ends_at = dot(ends * slope, out_by);
					hole_axis = ends_at > hole ? out_by : hole_axis;
					hole = max(hole, ends_at);
				}
#endif
			}
			gaps *= slope;
			vec3 next_axis = er_most(gaps);
			float next = dot(gaps, next_axis);
#ifdef HOLES
			next_axis = hole > next ? hole_axis : next_axis;
			next = max(next, hole);
#endif
			if (next > 0.0) {
				far += next;
				axis = next_axis;
				if (far > until) {
					far = until;
					axis = until_axis;
					until = NEVER;
					levels = least;
				}
				continue;
			}
			// In no gap: in a copy, that's whole or seen into by a level more
			vec3 middle = at - (rest - 0.5) * side - 0.5 - camera_in;
			away = dot(middle, middle);
			whole = side * side < whole_below * away;
			if (whole) {
				break;
			}
			vec3 ends = (abs(ahead - rest) * side + OVER) * slope;
			until_axis = er_most(-ends);
			until = far + dot(ends, until_axis);
			levels++;
		}
	}
	if (!whole) {
		discard;
	}
	// Whose wall it met: that of the biggest copy that begins there, by its side and digit; or the piece's own
	int face = int(dot(axis, vec3(0.0, 2.0, 4.0)) + 0.5) + (dot(toward, axis) > 0.0 ? 0 : 1);
	int wall = er_wall(walls, face);
	float wall_side = 1.0;
	float first = dot(1.0 - ahead, axis) * (F - 1.0);
	float side = 1.0;
	for (int level = 0; level < levels; level++) {
		at *= F;
		vec3 digit = floor(at);
		at -= digit;
		side /= F;
		if (dot(digit, axis) != first) {
			wall = int(er_number(digit) + 0.5);
			wall_side = side;
		}
	}
	// The faces it can meet, and what they are together along it
	mat3 lit = mat3(mix(lit_high[0], lit_low[0], ahead.x), mix(lit_high[1], lit_low[1], ahead.y), mix(lit_high[2], lit_low[2], ahead.z));
	vec3 mean = lit * (abs(way) / dot(abs(way), vec3(1.0))) * mean_shade;
	vec3 seen = EYE_OFFSET + (VERTEX - EYE_OFFSET) * (1.0 + far);
	ErMaterialFog fog = er_material_fog(seen, INV_VIEW_MATRIX);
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
