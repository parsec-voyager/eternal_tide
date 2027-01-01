shader_type spatial;
render_mode unshaded, cull_disabled, skip_vertex_transform, shadows_disabled;
// The boxes of a copies map (the engine's copies/block.rs), each side two triangles, and only those that face the eye.
//
// An instance's transform and custom data (batch.rs's block()): the ways straight out of two of its sides (the third's
// is across both), how far the batch's eye is above those three, and half as long as it is each way; its color; and
// which piece it's of. A mesh's corner is, along a side (0 to 1, both ways), and which: 0 to 2, of the two sides across
// each way the one the eye's above; or for a box the eye may be inside of 3 to 8, each there wherever the eye is.
#include "res://copies_small.gdshaderinc"

varying flat vec3 facing;

// Where a side goes on to, a share of the way along it: evenly as the eye sees it, which keeps a wall's corners by the eye
// near it, for float32's sake, and no farther than the view
vec3 along_side(vec3 from, vec3 to, vec3 share, float near) {
	from = max(from, -2.0 * reach);
	to = min(to, 2.0 * reach);
	vec3 first = asinh(from / near);
	vec3 between = near * sinh(mix(first, asinh(to / near), share));
	// (its ends are where they are, or its sides wouldn't meet)
	return mix(mix(between, to, greaterThanEqual(share, vec3(1.0))), from, lessThanEqual(share, vec3(0.0)));
}

void vertex() {
	mat3 ways = mat3(MODEL_MATRIX[0].xyz, MODEL_MATRIX[1].xyz, cross(MODEL_MATRIX[0].xyz, MODEL_MATRIX[1].xyz));
	vec3 whole = 2.0 * MODEL_MATRIX[3].xyz;
	// From the drone's camera: is it still a pixel wide? (Form::wide())
	vec3 above = MODEL_MATRIX[2].xyz + gone * ways;
	float far = length(max(max(above, -above - whole), 0.0));
	float longest = max(whole.x, max(whole.y, whole.z));
	float wide = max(min(whole.x, whole.y), min(max(whole.x, whole.y), whole.z));
	// (all of its corners at one place: nothing)
	vec3 at = vec3(0.0);
	vec3 middle = vec3(0.0);
	facing = vec3(0.0, 0.0, 1.0);
	if (far <= reach && min(wide, 0.5 * longest) >= thin * far) {
		// From the eye the picture's drawn from: where its two sides across each way are along that
		above += eye_from(INV_VIEW_MATRIX, EYE_OFFSET) * ways;
		vec3 to = -above;
		vec3 from = to - whole;
		int side = int(VERTEX.z + 0.5);
		int way = side < 3 ? side : (side - 3) / 2;
		bool first = side < 3 ? from[way] > 0.0 : (side - 3) % 2 > 0;
		// (between the two it sees neither from outside)
		if (side > 2 || from[way] > 0.0 || to[way] < 0.0) {
			float near = max(length(max(max(above, from), 0.0)), 1.0e-4 * reach / 50000.0);
			vec3 share = way == 0 ? vec3(0.0, VERTEX.xy) : way == 1 ? vec3(VERTEX.y, 0.0, VERTEX.x) : vec3(VERTEX.xy, 0.0);
			at = along_side(from, to, share, near);
			at[way] = first ? from[way] : to[way];
			facing = at[way] > 0.0 ? -ways[way] : ways[way];
			at = mat3(VIEW_MATRIX) * (drawn_unit * (ways * at)) + EYE_OFFSET;
			middle = ways * (to - 0.5 * whole);
		}
	}
	CornerFog fog = fog_at(at, middle, longest <= 2.0 * FEW * thin * far, INV_VIEW_MATRIX);
	tint_told = fog.over.tint;
	fog_told = fog.over.fog;
	is_told = fog.told;
	VERTEX = at;
	// (a side's flat: as light as it is anywhere on it)
	own_color = er_look(light_of(INSTANCE_CUSTOM.xy), facing, mat4(1.0));
}

void fragment() {
	ErMaterialFog fog = ErMaterialFog(tint_told, fog_told);
	if (is_told < 0.5) {
		fog = er_material_fog(VERTEX, INV_VIEW_MATRIX);
	}
	// (for the screen's cavity: lines.gd)
	NORMAL = mat3(VIEW_MATRIX) * facing;
	ALBEDO = own_color * fog.tint;
	FOG = fog.fog;
	if (show != 0) {
		ALBEDO = er_shown(VERTEX);
		FOG = vec4(0.0);
	}
}
