shader_type spatial;
render_mode unshaded, cull_back, skip_vertex_transform, shadows_disabled;
// The disks of a copies map that are thinner than a pixel, and so small beside how far off they are
// (copies_small.gdshaderinc): the outline alone, with the same corners as copies_disk.gdshader's
#include "res://copies_small.gdshaderinc"

varying vec3 facing;

void vertex() {
	vec3 axis = MODEL_MATRIX[1].xyz;
	// (how far out its faces go, and half how thick it is, which its round edge goes on by)
	float edge = MODEL_MATRIX[2].x;
	float thick = MODEL_MATRIX[2].y;
	// From the drone's camera: is it still a pixel wide?
	vec3 middle = MODEL_MATRIX[0].xyz - gone;
	float high = abs(dot(middle, axis));
	float past = straight_out(middle, axis).w - edge;
	float far = past > 0.0 ? length(vec2(past, high)) - thick : high - thick;
	// (all of its corners at one place: nothing)
	vec3 at = vec3(0.0);
	facing = vec3(0.0, 0.0, 1.0);
	if (far <= reach && edge + thick >= thin * far) {
		// The outline of the circle its round edge goes round, and half its thickness out from that as it's seen: from
		// beside it a line as thick as it is. (slant: how much of the way to the eye is along the axis)
		middle -= eye_from(INV_VIEW_MATRIX, EYE_OFFSET);
		axis = dot(middle, axis) > 0.0 ? -axis : axis;
		vec3 way = -middle / max(length(middle), TINY);
		vec3 out_way = straight_out(middle, axis).xyz;
		vec3 aside = cross(axis, out_way);
		float slant = dot(way, axis);
		vec3 up = normalize(axis - slant * way + TINY * axis);
		float turn = PI * VERTEX.x;
		vec2 round_way = vec2(cos(turn), sin(turn));
		vec2 seen = vec2(slant * round_way.y, -round_way.x);
		seen = dot(seen, seen) > TINY ? normalize(seen) : vec2(1.0, 0.0);
		facing = normalize(slant * edge * axis + thick * way);
		at = middle + edge * VERTEX.y * (round_way.x * out_way + round_way.y * aside);
		at += thick * (seen.x * aside + seen.y * up);
		at = mat3(VIEW_MATRIX) * (drawn_unit * at) + EYE_OFFSET;
	}
	CornerFog fog = fog_at(at, middle, true, INV_VIEW_MATRIX);
	tint_told = fog.over.tint;
	fog_told = fog.over.fog;
	is_told = fog.told;
	VERTEX = at;
	// (it's flat: as light as it is anywhere on it)
	own_color = er_look(light_of(INSTANCE_CUSTOM.xy), facing, mat4(1.0));
}

void fragment() {
	ErMaterialFog fog = ErMaterialFog(tint_told, fog_told);
	if (is_told < 0.5) {
		fog = er_material_fog(VERTEX, INV_VIEW_MATRIX);
	}
	// (for the screen's cavity: lines.gd)
	NORMAL = mat3(VIEW_MATRIX) * normalize(facing);
	ALBEDO = own_color * fog.tint;
	FOG = fog.fog;
	if (show != 0) {
		ALBEDO = er_shown(VERTEX);
		FOG = vec4(0.0);
	}
}
