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
	if (enters.x < 10.0) { discard; }
	ALBEDO = vec3(1.0);
	ALPHA = 1.0;
}
