shader_type spatial;
render_mode unshaded, cull_disabled, skip_vertex_transform, shadows_disabled;
// The bends of a copies map up to five pixels wide: a flat band from outline to outline that goes round as the bend does,
// two triangles a piece, as copies_line.gdshader has the cones. An instance's numbers are copies_bend.gdshader's. So thin
// a one is hundreds of times as far off as it's thick, and its circle's middle tells it as true as a float can (cut.rs's
// BOW).
#include "res://copies_small.gdshaderinc"

varying vec3 facing;
varying float across;
varying vec3 round_more;

// How far round the circle from the place it's told from the eye is, which is so far out from that, on along the line and
// along the axis (in the circle's radii), if the bend is there; or else its nearer end
float turn_nearest(vec3 by, vec2 ends) {
	float turn = atan(by.y, 1.0 + by.x);
	float past = turn - clamp(turn, ends.x, ends.y);
	// (the other way round may be nearer to it, or to its other end)
	float other = turn - sign(past) * TAU;
	float other_past = other - clamp(other, ends.x, ends.y);
	return abs(other_past) < abs(past) ? other - other_past : turn - past;
}

// That place of its middle line from the eye, by the same ways
vec3 place_at(vec3 by, float turn) {
	float half_sine = sine_of(0.5 * turn);
	return vec3(-2.0 * half_sine * half_sine, 2.0 * half_sine * cos(0.5 * turn), 0.0) - by;
}

void vertex() {
	vec3 out_way = MODEL_MATRIX[0].xyz;
	vec3 axis = MODEL_MATRIX[1].xyz;
	mat3 ways = mat3(out_way, cross(axis, out_way), axis);
	float circle = MODEL_MATRIX[2].x;
	float thick = MODEL_MATRIX[2].y;
	float lean = MODEL_MATRIX[2].z;
	float straight = sqrt(max(1.0 - lean * lean, 0.0));
	float over = (MODEL_MATRIX[3].x + lean * MODEL_MATRIX[3].y) / straight + thick * straight;
	vec3 by = vec3(over * cos(MODEL_MATRIX[3].z), MODEL_MATRIX[3].y - thick * lean, over * sin(MODEL_MATRIX[3].z));
	vec2 ends = INSTANCE_CUSTOM.xy;
	// From the drone's camera: is it still a pixel thick?
	vec3 now = by + gone * ways / circle;
	float turn = turn_nearest(now, ends);
	float far = (length(place_at(now, turn)) - thick - lean * turn) * circle;
	float most = max(thick + lean * ends.x, thick + lean * ends.y) * circle;
	// (all of its corners at one place: nothing)
	vec3 at = vec3(0.0);
	vec3 middle = vec3(0.0);
	bool by_sun = false;
	across = VERTEX.x;
	facing = vec3(0.0, 0.0, 1.0);
	round_more = vec3(0.0);
	if (far <= reach && 2.0 * most >= thin * far) {
		// From the eye the picture's drawn from, its pieces closer together by that, as copies_bend.gdshader has them
		by = now + eye_from(INV_VIEW_MATRIX, EYE_OFFSET) * ways / circle;
		float near = max(length(vec2(length(vec2(by.x, by.z)) - thick, by.y)), TINY);
		vec2 steps = ends / (near * (sqrt(1.0 + abs(ends) / near) + 1.0));
		float x = mix(steps.x, steps.y, VERTEX.y);
		turn = VERTEX.y <= 0.0 ? ends.x : VERTEX.y >= 1.0 ? ends.y : near * x * (2.0 + abs(x));
		vec3 here = place_at(by, turn);
		float off = max(length(here), TINY);
		vec3 along = vec3(-sin(turn), cos(turn), 0.0);
		vec3 aside = cross(along, here);
		float wide = length(aside);
		// (where it goes straight away from the eye, any way is across)
		aside = wide > 1.0e-4 * off ? aside / wide : vec3(0.0, 0.0, 1.0);
		float radius = thick + lean * turn;
		facing = VERTEX.x * (ways * aside);
		round_more = ways * cross(aside, along);
		round_more *= dot(round_more, ways * here) > 0.0 ? -1.0 : 1.0;
		// (as near as most of its round side is)
		at = (here + VERTEX.x * radius * aside) * (1.0 - 0.8 * radius / off);
		// (by the sun if its middle or an end is: the same for all of it, as a piece has that from its first corner)
		middle = ways * place_at(by, 0.5 * (ends.x + ends.y));
		by_sun = er_by_sun(middle) || er_by_sun(ways * place_at(by, ends.x)) || er_by_sun(ways * place_at(by, ends.y));
		at = mat3(VIEW_MATRIX) * (drawn_unit * circle * (ways * at)) + EYE_OFFSET;
	}
	CornerFog fog = fog_at(at, middle, !by_sun, INV_VIEW_MATRIX);
	tint_told = fog.over.tint;
	fog_told = fog.over.fog;
	is_told = fog.told;
	VERTEX = at;
	own_color = linear(INSTANCE_CUSTOM.z);
}

void fragment() {
	ErMaterialFog fog = ErMaterialFog(tint_told, fog_told);
	if (is_told < 0.5) {
		fog = er_material_fog(VERTEX, INV_VIEW_MATRIX);
	}
	vec3 normal = normalize(facing + sqrt(max(1.0 - across * across, 0.0)) * round_more);
	// (for the screen's cavity: lines.gd)
	NORMAL = mat3(VIEW_MATRIX) * normal;
	ALBEDO = er_look(own_color, normal, mat4(1.0)) * fog.tint;
	FOG = fog.fog;
	if (show != 0) {
		ALBEDO = er_shown(VERTEX);
		FOG = vec4(0.0);
	}
}
