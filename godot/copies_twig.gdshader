shader_type spatial;
render_mode unshaded, cull_disabled, skip_vertex_transform, shadows_disabled;
// The rounded cones of a copies map that are small beside how far off they are (copies_small.gdshaderinc): what shows
// of each and no more: its side, and of the ball at an end what's between that and its outline. It's the number of its
// triangles that a headset has no time for in a tree, so there are only as many as the outline needs (cut.rs), and how
// a solid faces between its corners each pixel works out for the round it stands for.
//
// A mesh's corner is, across the cone (-1 to 1, outline to outline), and along the side (0 or 1), and 0; or a row of
// the balls' and a quarter for where it begins or three quarters for where it ends, and how many rows there are, those
// of the first end (INSTANCE_CUSTOM.z of them) before the second's. One between the outlines has a little more than
// that last: times how far round they are from the middle, squared, it's how much farther out than the round it goes,
// so that what's flat between the corners is as big as the round
#include "res://copies_small.gdshaderinc"

// Where a point of a flat triangle is from the middle of the round it stands for (the cone's as wide as it is there, or
// a ball), and how big that is; and the same for how both change on the way to the eye. All of it goes on evenly over
// the triangle, whichever way the eye looks along a pointed one: so each pixel finds the round itself
varying vec4 from_middle;
varying vec4 toward;

// The outline of a ball at a cone's end, as far as it isn't the side's
struct Outline {
	// From its middle to the eye; and straight out past that end, as the eye sees it
	vec3 way;
	vec3 beyond;
	// How far from its middle toward the eye the outline is, and how far out, of its radius
	float low;
	float high;
	// How far round it goes, from there to either side
	float most;
	// Its place straight out past the end
	vec3 end;
};

// middle is from the eye, past the way out at that end, ends how far that way the ball is the side's, of its radius
Outline outline_of(vec3 middle, float radius, vec3 past, float ends, vec3 aside) {
	Outline o;
	float long = max(length(middle), TINY);
	o.way = -middle / long;
	o.beyond = cross(aside, o.way);
	o.beyond = dot(o.beyond, past) < 0.0 ? -o.beyond : o.beyond;
	o.low = min(radius / long, 1.0);
	o.high = sqrt(1.0 - o.low * o.low);
	o.most = acos(clamp((ends - o.low * dot(o.way, past)) / max(o.high * dot(o.beyond, past), TINY), -1.0, 1.0));
	o.end = o.low * o.way + o.high * o.beyond;
	return o;
}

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
	// (all of its corners at one place: nothing)
	vec3 at = vec3(0.0);
	from_middle = vec4(0.0, 0.0, 1.0, 1.0);
	toward = vec4(0.0, 0.0, 1.0, 0.0);
	if (far <= reach && 2.0 * max(radii.x, radii.y) >= thin * far) {
		// From the eye the picture's drawn from
		from -= eye;
		to -= eye;
		// (the first ball holds the second: that's all there is of it)
		bool ball = along.x + along.y <= 0.0;
		to = ball ? from : to;
		radii.y = ball ? radii.x : radii.y;
		// The side: round it as far as it's seen, where a line from the eye touches it (all the way round for one that
		// looks at it from past its point)
		out_way = straight_out(from, axis);
		vec3 aside = cross(axis, out_way.xyz);
		float away = cosine * out_way.w - sine * dot(from, axis) - radii.x;
		float least = away <= 0.0 ? -1.0 : max(1.0 - away / max(cosine * out_way.w, TINY), -1.0);
		float most = acos(least);
		// Each ball's outline, from straight out past its end round to where the side's goes on from it
		Outline one = outline_of(from, radii.x, -axis, -sine, aside);
		Outline two = outline_of(to, radii.y, axis, sine, aside);
		float rows = floor(VERTEX.z);
		bool side = rows < 0.5;
		bool first = VERTEX.y < (side ? 0.5 : INSTANCE_CUSTOM.z);
		// (0 where the side begins, 1 at the outline)
		float row = round(VERTEX.y);
		float over = side ? 0.0
			: first ? 1.0 - row / INSTANCE_CUSTOM.z : (row - INSTANCE_CUSTOM.z) / (rows - INSTANCE_CUSTOM.z);
		float turn = most * VERTEX.x;
		vec3 round_way = cosine * (cos(turn) * out_way.xyz + sin(turn) * aside);
		vec3 way = round_way + sine * axis;
		vec3 more = most * most * round_way;
		float farther = 0.0;
		if (over > 0.0) {
			Outline own = first ? one : two;
			float past = own.most * VERTEX.x;
			vec3 outline = own.low * own.way + own.high * (cos(past) * own.beyond + sin(past) * aside);
			// (straight over the ball, or by its middle where that's more than a quarter of the way round it)
			float straight = dot(way, outline);
			float bend = 2.0 * over * (1.0 - over) * max(-straight, 0.0);
			way = normalize(mix(way, outline, over) + bend * own.way);
			more = mix(most * most, own.most * own.most, over) * way;
			// (between its rows too)
			float over_row = acos(clamp(straight, -1.0, 1.0)) / (first ? INSTANCE_CUSTOM.z : rows - INSTANCE_CUSTOM.z);
			farther = over < 1.0 ? over_row * over_row / 12.0 : 0.0;
		}
		float radius = first ? radii.x : radii.y;
		way += fract(VERTEX.z) * more + farther * way;
		at = (first ? from : to) + radius * way;
		from_middle = radius * vec4(way, 1.0) / max(radii.x, radii.y);
		// (a cone is narrower farther along its axis)
		float narrower = side ? sine / max(cosine, TINY) : 0.0;
		float along_axis = dot(at, axis);
		vec3 across = side ? at - (1.0 + narrower * narrower) * along_axis * axis : at;
		toward = -vec4(across, -narrower * along_axis / max(cosine, TINY)) / max(length(from), TINY);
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
	// How far on toward the eye the round is from the flat triangle; if it's nowhere on that way, where it's nearest
	const vec4 ROUND = vec4(1.0, 1.0, 1.0, -1.0);
	float left = -dot(ROUND * from_middle, from_middle);
	float deep = dot(ROUND * from_middle, toward);
	float steep = dot(ROUND * toward, toward);
	float there = deep * deep + steep * left;
	float on = there > 0.0 ? left / max(deep + sqrt(there), TINY) : -deep / steep;
	vec3 normal = normalize(from_middle.xyz + on * toward.xyz);
	// (for the screen's cavity: lines.gd)
	NORMAL = mat3(VIEW_MATRIX) * normal;
	ALBEDO = er_look(own_color, normal, mat4(1.0)) * fog.tint;
	FOG = fog.fog;
	if (show != 0) {
		ALBEDO = er_shown(VERTEX);
		FOG = vec4(0.0);
	}
}
