shader_type spatial;
render_mode unshaded, depth_draw_always, cull_disabled, skip_vertex_transform, shadows_disabled;
// The pieces of a kind whose copies are cubes in a cube, FACTOR to a side (copies_cells.gdshaderinc). KEPT has a bit for
// each place there's one at, (x FACTOR + y) FACTOR + z; EMPTY one for each slab across x, y and z there's none in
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

bool er_kept(vec3 digit) {
	return ((KEPT >> int(dot(digit, vec3(F * F, F, 1.0)) + 0.5)) & 1) == 1;
}

// Which of three is the least, as a 1 there
vec3 er_least(vec3 t) {
	return t.x <= t.y && t.x <= t.z ? vec3(1.0, 0.0, 0.0) : t.y <= t.z ? vec3(0.0, 1.0, 0.0) : vec3(0.0, 0.0, 1.0);
}

void fragment() {
	// The ray: from where it comes in, by so many times as far as that is from the eye
	vec3 start = mix(enters, sign(enters) * 0.5, across);
	vec3 way = start - eye_in;
	vec3 toward = mix(vec3(-1.0), vec3(1.0), greaterThanEqual(way, vec3(0.0)));
	vec3 ahead = 0.5 + 0.5 * toward;
	// The faces it can meet, and what they are together along it
	mat3 lit = mat3(mix(lit_high[0], lit_low[0], ahead.x), mix(lit_high[1], lit_low[1], ahead.y), mix(lit_high[2], lit_low[2], ahead.z));
	vec3 mean_color = lit * (abs(way) / dot(abs(way), vec3(1.0))) * mean_shade;
	vec3 slope = 1.0 / (toward * max(abs(way), vec3(1.0e-12)));
	// The copy it's at: its side, and which of all of its size from the low corner; where the ray comes into it, across
	// which axis (a 1 there); and whose wall that is: its side and digit (31: the piece's own, or bigger)
	float side = 1.0;
	vec3 index = vec3(0.0);
	float far = 0.0;
	vec3 axis = across;
	float wall_side = 1.0;
	int wall = -1;
	// (the piece itself, then its copies)
	int own_face = int(dot(across, vec3(0.0, 2.0, 4.0)) + 0.5) + (dot(eye_in, across) > 0.0 ? 1 : 0);
	float away = dot(camera_in, camera_in);
	float whole_below = er_whole_below(F, FRAGCOORD.xy);
	bool whole = 1.0 < whole_below * away;
	bool left = false;
	side = 1.0 / F;
	index = mix(clamp(floor((start + 0.5) * F), vec3(0.0), vec3(F - 1.0)), (1.0 - ahead) * (F - 1.0), axis);
	for (int step_ = 0; step_ < STEPS && !whole && !left; step_++) {
		vec3 holder = floor((index + 0.5) / F);
		vec3 digit = index - F * holder;
		if (er_kept(digit)) {
			vec3 middle = (index + 0.5) * side - 0.5 - camera_in;
			away = dot(middle, middle);
			whole = side * side < whole_below * away;
			if (whole) {
				break;
			}
			// (in at the copy of its copies that the ray comes in at)
			side /= F;
			vec3 low = index * F;
			index = clamp(floor((start + far * way + 0.5) / side), low, low + F - 1.0);
			index = mix(index, low + (1.0 - ahead) * (F - 1.0), axis);
			continue;
		}
		// Nothing here: on to where the ray leaves this place, or the slabs through it that have nothing in them
		vec3 bare = vec3((ivec3(EMPTY) >> (ivec3(0, FACTOR, 2 * FACTOR) + ivec3(digit + 0.5))) & ivec3(1));
		vec3 ends = ((index + ahead) * side - 0.5 - start) * slope;
		bool within = false;
		if (bare.x + bare.y + bare.z > 0.0) {
			vec3 slabs = mix(vec3(-1.0), ends, bare);
			vec3 last = er_least(-slabs);
			vec3 next = index + toward * last;
			vec3 low = holder * F;
			ends = ((holder + ahead) * side * F - 0.5 - start) * slope;
			within = dot(slabs, last) < min(ends.x, min(ends.y, ends.z)) && abs(dot(next - low - 0.5 * (F - 1.0), last)) < 0.5 * F;
			if (within) {
				axis = last;
				far = max(far, dot(slabs, last));
				index = mix(clamp(floor((start + far * way + 0.5) / side), low, low + F - 1.0), next, last);
			} else {
				index = holder;
				side *= F;
			}
		}
		if (!within) {
			axis = er_least(ends);
			far = max(far, dot(ends, axis));
			// Over this place's side, and its holder's if it's at the end of that, and so on
			for (int up = 0; up < STEPS; up++) {
				if (side > 0.9) {
					left = true;
					break;
				}
				holder = floor((index + 0.5) / F);
				if (abs(dot(index - F * holder - ahead * (F - 1.0), axis)) > 0.5) {
					break;
				}
				index = holder;
				side *= F;
			}
			index += toward * axis;
		}
		digit = index - F * floor((index + 0.5) / F);
		wall = int(dot(digit, vec3(F * F, F, 1.0)) + 0.5);
		wall_side = side;
	}
	if (!whole) {
		discard;
	}
	vec3 at = EYE_OFFSET + (VERTEX - EYE_OFFSET) * (1.0 + far);
	ErMaterialFog fog = er_material_fog(at, INV_VIEW_MATRIX);
	vec3 shade = shades[wall < 0 ? er_wall(walls, own_face) : wall];
	ALBEDO = er_wall_color(lit * axis, shade, mean_color, wall_side, away) * fog.tint;
	FOG = fog.fog;
	ROUGHNESS = NO_LINES;
	ALPHA = 1.0;
	if (show != 0) {
		ALBEDO = er_shown(at);
		FOG = vec4(0.0);
	}
}
