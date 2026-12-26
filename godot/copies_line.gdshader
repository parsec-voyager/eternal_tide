shader_type spatial;
render_mode unshaded, cull_disabled, skip_vertex_transform, shadows_disabled;
// The cones of a copies map up to three pixels wide (copies_small.gdshaderinc), most of all that's drawn: from outline
// to outline in two triangles, without their ends' balls, or in one that's as big, if the second end is next to
// nothing. How much rounder it is between the two, each pixel adds
//
// A mesh's corner is, across the cone (-1 to 1, outline to outline), and along it (0 or 1), and 1 if it comes to a
// point
#include "res://copies_small.gdshaderinc"

varying vec3 facing;
// How far across it, and of how much there: it all grows narrower toward the point, so that what a pixel works out from
// its corners is so many times what it's to be (never 0: a pixel's middle may be past the point)
varying vec2 across;
const float NARROWEST = 0.25;
// How the middle of what's seen faces, less what halfway between the two outlines is
varying flat vec3 round_more;

void vertex() {
	vec3 eye = eye_from(INV_VIEW_MATRIX, EYE_OFFSET);
	vec3 axis = MODEL_MATRIX[2].xyz;
	vec2 radii = MODEL_MATRIX[3].xy;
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
	// (all of its corners at one place: nothing. One whose first ball holds its second has no side)
	vec3 at = vec3(0.0);
	bool first = VERTEX.y < 0.5;
	bool point = VERTEX.z > 0.5;
	across = vec2(VERTEX.x, first || !point ? 1.0 : NARROWEST);
	facing = vec3(0.0, 0.0, 1.0);
	round_more = vec3(0.0);
	if (far <= reach && 2.0 * max(radii.x, radii.y) >= thin * far && along.x + along.y > 0.0) {
		// From the eye the picture's drawn from: as copies_twig.gdshader has the side
		from -= eye;
		to -= eye;
		out_way = straight_out(from, axis);
		float away = cosine * out_way.w - sine * dot(from, axis) - radii.x;
		float least = away <= 0.0 ? -1.0 : max(1.0 - away / max(cosine * out_way.w, TINY), -1.0);
		vec3 middle = cosine * least * out_way.xyz + sine * axis;
		vec3 aside = cosine * sqrt(max(1.0 - least * least, 0.0)) * cross(axis, out_way.xyz);
		facing = across.y * middle + across.x * aside;
		round_more = cosine * (1.0 - least) * out_way.xyz;
		float radius = first ? radii.x : radii.y;
		at = (first ? from : to) + radius * middle + (first && point ? radii.x + radii.y : radius) * VERTEX.x * aside;
		// (as near as its round side is, halfway: what's in front of what stays so)
		at *= 1.0 - 0.5 * radius / max(length(at), TINY);
		at = mat3(VIEW_MATRIX) * (drawn_unit * at) + EYE_OFFSET;
	}
	CornerFog fog = fog_at(at, from, true, INV_VIEW_MATRIX);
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
	vec3 normal = normalize(facing + (across.y - abs(across.x)) * round_more);
	// (for the screen's cavity: lines.gd)
	NORMAL = mat3(VIEW_MATRIX) * normal;
	ALBEDO = er_look(own_color, normal, mat4(1.0)) * fog.tint;
	FOG = fog.fog;
	if (show != 0) {
		ALBEDO = er_shown(VERTEX);
		FOG = vec4(0.0);
	}
}
