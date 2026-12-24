shader_type spatial;
render_mode unshaded, depth_draw_always, cull_disabled, skip_vertex_transform, shadows_disabled;
//DEFINES
#ifndef FACTOR
#define FACTOR 3
#define KEPT 0x5140145
#define EMPTY 0x92
#endif
#include "res://copies_cells.gdshaderinc"

const float F = float(FACTOR);

varying flat vec3 eye_in;
varying flat vec3 camera_in;
varying vec3 enters;
varying flat vec3 across;
varying flat vec2 walls;
varying flat mat3 lit_low;
varying flat mat3 lit_high;

void vertex() {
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

vec3 er_most(vec3 t) {
	return t.x >= t.y && t.x >= t.z ? vec3(1.0, 0.0, 0.0) : t.y >= t.z ? vec3(0.0, 1.0, 0.0) : vec3(0.0, 0.0, 1.0);
}

const float OVER = 1.0e-5;
const int DEEPEST = 8;

void fragment() {
	vec3 start = mix(enters, sign(enters) * 0.5, across);
	vec3 way = start - eye_in;
	vec3 toward = mix(vec3(-1.0), vec3(1.0), greaterThanEqual(way, vec3(0.0)));
	vec3 ahead = 0.5 + 0.5 * toward;
	vec3 slope = 1.0 / max(abs(way), vec3(1.0e-12));
	vec3 from = start + 0.5 + OVER * toward;
	float whole_below = er_whole_below(F, FRAGCOORD.xy);
	float away = dot(camera_in, camera_in);
	bool whole = 1.0 < whole_below * away;
	int least = 0;
	float far = 0.0;
	vec3 axis = across;
	vec3 at = from;
	int levels = 0;
	if (!whole) {
		float farthest = sqrt(away) + OUT;
		least = max(int(floor(-0.5 * log(whole_below * farthest * farthest) / log(F) - 1.0e-3)) + 1, 1);
		levels = least;
		float until = 1.0e30;
		vec3 until_axis = across;
		for (int step_ = 0; step_ < STEPS; step_++) {
			at = from + far * way;
			if (any(greaterThan(abs(at - 0.5), vec3(0.5)))) {
				break;
			}
			vec3 rest = at;
			float side = 1.0;
			vec3 clear = vec3(0.0);
			for (int level = 0; level < levels; level++) {
				rest *= F;
				vec3 digit = floor(rest);
				rest -= digit;
				side /= F;
				vec3 bare = 1.0 - abs(digit - 1.0);
				clear = max(clear, bare * (abs(ahead - rest) * side + OVER));
			}
			if (clear.x + clear.y + clear.z == 0.0) {
				vec3 middle = at - (rest - 0.5) * side - 0.5 - camera_in;
				away = dot(middle, middle);
				if (side * side < whole_below * away) {
					whole = true;
					break;
				}
				vec3 ends = (abs(ahead - rest) * side + OVER) * slope;
				until_axis = er_most(-ends);
				until = far + dot(ends, until_axis);
				levels++;
				continue;
			}
			clear *= slope;
			axis = er_most(clear);
			far += dot(clear, axis);
			if (far > until) {
				far = until;
				axis = until_axis;
				until = 1.0e30;
				levels = least;
			}
		}
	}
	if (!whole) {
		discard;
	}
	// whose wall
	float wall_side = 1.0;
	int wall = -1;
	vec3 rest = at;
	float side = 1.0;
	float first = dot(1.0 - ahead, axis) * (F - 1.0);
	for (int level = 0; level < levels; level++) {
		rest *= F;
		vec3 digit = floor(rest);
		rest -= digit;
		side /= F;
		if (dot(digit, axis) != first) {
			wall = int(dot(digit, vec3(F * F, F, 1.0)) + 0.5);
			wall_side = side;
		}
	}
	int face = int(dot(axis, vec3(0.0, 2.0, 4.0)) + 0.5) + (dot(toward, axis) > 0.0 ? 0 : 1);
	mat3 lit = mat3(mix(lit_high[0], lit_low[0], ahead.x), mix(lit_high[1], lit_low[1], ahead.y), mix(lit_high[2], lit_low[2], ahead.z));
	vec3 mean_color = lit * (abs(way) / dot(abs(way), vec3(1.0))) * mean_shade;
	vec3 seen = EYE_OFFSET + (VERTEX - EYE_OFFSET) * (1.0 + far);
	ErMaterialFog fog = er_material_fog(seen, INV_VIEW_MATRIX);
	vec3 shade = shades[wall < 0 ? er_wall(walls, face) : wall];
	ALBEDO = er_wall_color(lit * axis, shade, mean_color, wall_side, away) * fog.tint;
	FOG = fog.fog;
	ROUGHNESS = NO_LINES;
	ALPHA = 1.0;
	if (show != 0) {
		ALBEDO = er_shown(seen);
		FOG = vec4(0.0);
	}
}
