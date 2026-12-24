shader_type spatial;
render_mode unshaded, cull_disabled, skip_vertex_transform, shadows_disabled;
// The solids of a copies map the eye is in, or so near that the view starts past their wall: all of each, seen from
// inside too, less what of its balls is within its side
#include "res://copies.gdshaderinc"

// How far past the ring a ball goes on under the side, so that no gap shows
const float LAP = 0.02;

varying vec3 facing;
varying flat vec3 own_color;
varying float covered;

void vertex() {
	Corner made = er_corner(VERTEX, MODEL_MATRIX, INSTANCE_CUSTOM, VIEW_MATRIX, INV_VIEW_MATRIX, PROJECTION_MATRIX,
		EYE_OFFSET, true);
	VERTEX = made.at;
	facing = made.facing;
	own_color = made.color;
	covered = made.covered;
}

void fragment() {
	if (covered > LAP) {
		discard;
	}
	vec3 normal = normalize(facing);
	vec3 looking = (INV_VIEW_MATRIX * vec4(VERTEX, 0.0)).xyz;
	ErMaterialFog fog = er_material_fog(VERTEX, INV_VIEW_MATRIX);
	normal = dot(normal, looking) > 0.0 ? -normal : normal;
	// (for the screen's cavity: lines.gd)
	NORMAL = mat3(VIEW_MATRIX) * normal;
	ALBEDO = er_look(own_color, normal, mat4(1.0)) * fog.tint;
	FOG = fog.fog;
	if (show != 0) {
		ALBEDO = er_shown(VERTEX);
		FOG = vec4(0.0);
	}
}
