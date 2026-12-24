shader_type spatial;
render_mode unshaded, cull_back, skip_vertex_transform, shadows_disabled;
// The disks of a copies map but what the eye may be inside of (copies_inside.gdshader): the face the eye's above and
// what faces it of the round edge
#include "res://copies.gdshaderinc"

varying vec3 facing;
varying flat vec3 own_color;

void vertex() {
	Corner made = er_corner(VERTEX, MODEL_MATRIX, INSTANCE_CUSTOM, VIEW_MATRIX, INV_VIEW_MATRIX, PROJECTION_MATRIX,
		EYE_OFFSET, false);
	VERTEX = made.at;
	facing = made.facing;
	own_color = made.color;
}

void fragment() {
	ErMaterialFog fog = er_material_fog(VERTEX, INV_VIEW_MATRIX);
	vec3 normal = normalize(facing);
	// (for the screen's cavity: lines.gd)
	NORMAL = mat3(VIEW_MATRIX) * normal;
	ALBEDO = er_look(own_color, normal, mat4(1.0)) * fog.tint;
	FOG = fog.fog;
	if (show != 0) {
		ALBEDO = er_shown(VERTEX);
		FOG = vec4(0.0);
	}
}
