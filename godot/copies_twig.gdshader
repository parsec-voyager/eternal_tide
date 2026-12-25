shader_type spatial;
render_mode unshaded, cull_disabled, skip_vertex_transform, shadows_disabled;
// The rounded cones of a copies map that are small beside how far off they are (copies_small.gdshaderinc): what shows of
// each and no more: its side, and of the ball at an end what's between that and its outline. A tree has a million
// triangles in view, and it's their number that a headset has no time for. Whichever way a cone leans, its two balls show
// no more than one ball's half between them: so they share the rows of a mesh by how much shows of each.
//
// A mesh's corner is, across the cone (-1 to 1, outline to outline), and along the side (0 or 1), and 0; or a row of the
// balls' and a quarter for where it begins or three quarters for where it ends, and how many rows there are
#include "res://copies_small.gdshaderinc"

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
	facing = vec3(0.0, 0.0, 1.0);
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
		float most = away <= 0.0 ? PI : acos(max(1.0 - away / max(cosine * out_way.w, TINY), -1.0));
		vec3 straight = cosine * out_way.xyz + sine * axis;
		// Each ball's outline, from straight out past its end round to where the side's goes on from it
		Outline one = outline_of(from, radii.x, -axis, -sine, aside);
		Outline two = outline_of(to, radii.y, axis, sine, aside);
		vec2 shows = sqrt(radii) * acos(clamp(vec2(dot(straight, one.end), dot(straight, two.end)), -1.0, 1.0));
		float first_rows = round(VERTEX.z * shows.x / max(shows.x + shows.y, TINY));
		bool side = VERTEX.z < 0.5;
		bool first = side ? VERTEX.y < 0.5 : VERTEX.y < first_rows;
		// (0 where the side begins, 1 at the outline)
		float row = round(VERTEX.y);
		float over = side ? 0.0 : first ? 1.0 - row / first_rows : (row - first_rows) / (VERTEX.z - first_rows);
		float turn = most * VERTEX.x;
		facing = cosine * (cos(turn) * out_way.xyz + sin(turn) * aside) + sine * axis;
		if (over > 0.0) {
			Outline own = first ? one : two;
			float past = own.most * VERTEX.x;
			vec3 outline = own.low * own.way + own.high * (cos(past) * own.beyond + sin(past) * aside);
			// (straight over the ball, or by its middle where that's more than a quarter of the way round it)
			float bend = 2.0 * over * (1.0 - over) * max(-dot(facing, outline), 0.0);
			facing = normalize(mix(facing, outline, over) + bend * own.way);
		}
		at = first ? from + radii.x * facing : to + radii.y * facing;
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
