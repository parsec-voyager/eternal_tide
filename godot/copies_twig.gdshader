shader_type spatial;
render_mode unshaded, cull_disabled, skip_vertex_transform, shadows_disabled;
// The rounded cones of a copies map that are small beside how far off they are (copies_small.gdshaderinc): the same half
// of each that copies.gdshader draws, with the same corners
#include "res://copies_small.gdshaderinc"

void vertex() {
	vec3 eye = eye_from(INV_VIEW_MATRIX, EYE_OFFSET);
	vec3 axis = MODEL_MATRIX[2].xyz;
	vec2 radii = MODEL_MATRIX[3].xy;
	// (how much narrower a unit of the side is, and longer a unit of the axis)
	float sine = MODEL_MATRIX[3].z;
	float cosine = sqrt(max(1.0 - sine * sine, 0.0));
	// From the drone's camera: is it still a pixel thick?
	vec3 from = MODEL_MATRIX[0].xyz - gone;
	vec3 to = MODEL_MATRIX[1].xyz - gone;
	vec4 out_way = straight_out(from, axis);
	vec3 down = cosine * axis - sine * out_way.xyz;
	vec2 along = vec2(-dot(from, down), dot(to, down));
	float far = along.x < 0.0 ? length(from) - radii.x : along.y < 0.0 ? length(to) - radii.y
		: cosine * out_way.w - sine * dot(from, axis) - radii.x;
	bool ball = along.x + along.y <= 0.0;
	// (all of its corners at one place: nothing)
	vec3 at = vec3(0.0);
	facing = vec3(0.0, 0.0, 1.0);
	if (far <= reach && 2.0 * max(radii.x, radii.y) >= thin * far && !(ball && (VERTEX.z < 1.0 || VERTEX.z > 3.5))) {
		// From the eye the picture's drawn from
		from -= eye;
		to -= eye;
		if (VERTEX.z < 1.0) {
			// The side: round it as far as it's seen, where a line from the eye touches it (all the way round for one that
			// looks at it from past its point)
			out_way = straight_out(from, axis);
			float away = cosine * out_way.w - sine * dot(from, axis) - radii.x;
			float most = away <= 0.0 ? PI : acos(max(1.0 - away / max(cosine * out_way.w, TINY), -1.0));
			float turn = most * VERTEX.x;
			facing = cosine * (cos(turn) * out_way.xyz + sin(turn) * cross(axis, out_way.xyz)) + sine * axis;
			at = VERTEX.y < 0.5 ? from + radii.x * facing : to + radii.y * facing;
		} else {
			// A ball at an end: from the middle of what's seen of it out to its outline
			bool first = VERTEX.z < 3.5;
			vec3 middle = first ? from : to;
			float radius = first ? radii.x : radii.y;
			float long = max(length(middle), TINY);
			vec3 way = -middle / long;
			float side = way.z >= 0.0 ? 1.0 : -1.0;
			float a = -1.0 / (side + way.z);
			float b = way.x * way.y * a;
			vec3 right = vec3(1.0 + side * way.x * way.x * a, side * b, -side * way.x);
			vec3 up = vec3(b, side + way.y * way.y * a, -way.y);
			float turn = acos(min(radius / long, 1.0)) * (VERTEX.z - (first ? 2.0 : 4.0));
			facing = cos(turn) * way + sin(turn) * (VERTEX.x * right + VERTEX.y * up);
			at = middle + radius * facing;
		}
		at = mat3(VIEW_MATRIX) * (drawn_unit * at) + EYE_OFFSET;
	}
	CornerFog fog = fog_at(at, from, max(radii.x, radii.y) < FEW * thin * far, INV_VIEW_MATRIX);
	tint_told = fog.over.tint;
	fog_told = fog.over.fog;
	is_told = fog.told;
	VERTEX = at;
	own_color = light_of(INSTANCE_CUSTOM.xy);
}

void fragment() {
	ErMaterialFog fog = ErMaterialFog(tint_told, fog_told);
	if (is_told < 0.5) {
		fog = er_material_fog(VERTEX, INV_VIEW_MATRIX);
	}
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
