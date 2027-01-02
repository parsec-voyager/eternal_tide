shader_type spatial;
render_mode unshaded, cull_disabled, skip_vertex_transform, shadows_disabled;
// The bends of a copies map: horns that go round a part of a circle, and rings (the engine's copies/bend.rs, whose
// Arc's functions these are). Only what faces the eye, right out to the outline; or all the way round, for one the eye
// may be inside of or looks at the thin end of.
//
// An instance's transform and custom data (batch.rs's bend()), told from a place on its middle line near the batch's eye:
// the way there from the circle's middle, and the circle's axis; the circle's radius, and in radii of that how thick the
// bend is there, and how much thicker by the radian; how far the eye is above its skin there, how far along the line
// from where that's nearest, and how far round from the first way to the axis; how far round the circle it goes on from
// there to its two ends; its color; and which piece it's of. A mesh's corner is, round it (-1 to 1, outline to outline)
// and along it (0 to 1), and 1 if that's all the way round.
#include "res://copies.gdshaderinc"

varying vec3 facing;
varying flat vec3 own_color;
varying flat float all_round;

struct Arc {
	vec3 out_way;
	vec3 axis;
	float thick;
	float lean;
	float straight;
	float above;
	float along;
	float way;
};

// The ring of its skin so far on from that place: how far the eye's above it, how far along the line from where that's
// nearest; and how far it's out from the line there and along the axis, and how much more so out than it is from the line
// at the place itself
struct Section {
	float above;
	float along;
	float out_by;
	float high;
	float more;
};

// by is further on than the eye, by the place's ways: out, on along the line and along the axis
Section section_of(Arc a, vec3 by, float turn) {
	float on = a.along - a.thick * a.lean;
	float aside = (a.above + a.lean * a.along) / a.straight + a.thick * a.straight;
	float out_by = aside * cos(a.way);
	float high = aside * sin(a.way);
	float half_sine = sine_of(0.5 * turn);
	float back = 2.0 * half_sine * half_sine;
	float sine = 2.0 * half_sine * cos(0.5 * turn);
	float more = by.x - back * (1.0 + out_by + by.x) + sine * (on + by.y);
	float on_more = by.y - back * (on + by.y) - sine * (1.0 + out_by + by.x);
	float now = length(vec2(out_by + more, high + by.z));
	float wider = (more * (2.0 * out_by + more) + by.z * (2.0 * high + by.z)) / max(aside + now, TINY);
	Section s;
	s.above = a.above + a.straight * wider - a.lean * (on_more + turn);
	s.along = a.along + on_more + a.lean * a.lean * turn;
	s.out_by = out_by + more;
	s.high = high + by.z;
	s.more = more;
	return s;
}

Arc arc_moved(Arc a, vec3 by) {
	Section s = section_of(a, vec3(dot(by, a.out_way), dot(by, cross(a.axis, a.out_way)), dot(by, a.axis)), 0.0);
	a.above = s.above;
	a.along = s.along;
	a.way = atan(s.high, s.out_by);
	return a;
}

// How far the eye is from the ball at an end
float from_end(Arc a, float turn) {
	Section s = section_of(a, vec3(0.0), turn);
	return ball_from(s.above, a.thick + a.lean * turn, (s.along + a.lean * s.above) / a.straight).x;
}

// How far it is from all of it
float from_arc(Arc a, vec2 ends) {
	float far = min(from_end(a, ends.x), from_end(a, ends.y));
	Section s = section_of(a, vec3(0.0), 0.0);
	float x = 1.0 + s.out_by;
	float y = a.along - a.thick * a.lean;
	float square = a.lean * a.lean;
	float aside = x * x + y * y;
	float under = (aside - square) * (1.0 - square) - square * s.high * s.high;
	if (under >= 0.0 && aside >= square) {
		float root = sqrt(under);
		float apart = sqrt(max(aside + 1.0 + s.high * s.high - 2.0 * (square + root), 0.0));
		float turn = atan(y, x) + atan(a.lean * apart, square + root);
		turn += turn < ends.x ? TAU : turn > ends.y ? -TAU : 0.0;
		if (turn >= ends.x && turn <= ends.y) {
			far = min(far, section_of(a, vec3(0.0), turn).above);
		}
	}
	return far;
}

void vertex() {
	Arc a;
	a.out_way = MODEL_MATRIX[0].xyz;
	a.axis = MODEL_MATRIX[1].xyz;
	float circle = MODEL_MATRIX[2].x;
	a.thick = MODEL_MATRIX[2].y;
	a.lean = MODEL_MATRIX[2].z;
	a.straight = sqrt(max(1.0 - a.lean * a.lean, 0.0));
	a.above = MODEL_MATRIX[3].x;
	a.along = MODEL_MATRIX[3].y;
	a.way = MODEL_MATRIX[3].z;
	vec2 ends = INSTANCE_CUSTOM.xy;
	// From the drone's camera: is it still a pixel thick?
	a = arc_moved(a, gone / circle);
	float far = from_arc(a, ends) * circle;
	float most = max(a.thick + a.lean * ends.x, a.thick + a.lean * ends.y) * circle;
	// (all of its corners at one place: nothing)
	vec3 at = vec3(0.0);
	facing = vec3(0.0, 0.0, 1.0);
	all_round = VERTEX.z;
	if (far <= reach && 2.0 * most >= thin * far) {
		// From the eye the picture's drawn from
		a = arc_moved(a, ((INV_VIEW_MATRIX * vec4(EYE_OFFSET, 1.0)).xyz - drawn_from) / (drawn_unit * circle));
		// Along it: closer together by the eye, and no farther than the view (but to its very ends)
		float near = max(length(vec2(a.above, a.along)), 1.0e-4 * reach / (50000.0 * circle));
		// (and a hair past those, a part of a pixel: into what goes on from there, so that no gap shows)
		// (or what float32 makes of an end that's far round, where a ring's two meet)
		vec2 hair = max(vec2(0.25 * thin * max(far, 0.0) / circle), 1.0e-6 * abs(ends));
		vec2 to = ends + vec2(-hair.x, hair.y);
		// (one so far round that it comes back to the eye from the other side is there all the way)
		float most_round = 3.0 * reach / circle;
		to.x = to.x < most_round - TAU ? to.x : max(to.x, -most_round);
		to.y = to.y > TAU - most_round ? to.y : min(to.y, most_round);
		vec2 steps = to / (near * (sqrt(1.0 + abs(to) / near) + 1.0));
		float x = mix(steps.x, steps.y, VERTEX.y);
		float turn = VERTEX.y <= 0.0 ? to.x : VERTEX.y >= 1.0 ? to.y : near * x * (2.0 + abs(x));
		Section s = section_of(a, vec3(0.0), turn);
		float radius = a.thick + a.lean * turn;
		float aside = max(length(vec2(s.out_by, s.high)), TINY);
		// Round it from where it's nearest the eye, as far as it's seen; or all of it, from where that is at the eye's own
		// place, the same all along it: where the eye is over its middle line, the nearest is now here, now there
		vec2 toward = vec2(s.out_by, s.high) / aside;
		float q;
		if (VERTEX.z > 0.5) {
			// (the strips closer together by an eye near its wall, turn_inside()'s. Its two edges are one place)
			float off = (a.above > 0.0 ? 4.0 : 1.0) * sqrt(abs(a.above) / max(2.0 * a.thick, TINY));
			float share = abs(VERTEX.x) * 0.5 * PI / (sqrt(off * off + 0.5 * PI) + off);
			float round_to = (VERTEX.x > -1.0 ? sign(VERTEX.x) : 1.0) * 2.0 * share * (share + 2.0 * off);
			// (by how far that has come: of two angles taken for themselves the wall right by the eye was off by their
			// rounding)
			float from_line = (a.above + a.lean * a.along) / a.straight + a.thick * a.straight;
			round_to += atan(sin(a.way) * s.more, from_line + cos(a.way) * s.more);
			q = sine_of(0.5 * (round_to - TAU * round(round_to / TAU)));
		} else {
			float seen = s.above >= 2.0 * a.straight * aside ? 1.0
				: sqrt(max(s.above, 0.0) / (2.0 * a.straight * aside));
			q = half_turn(VERTEX.x, min(seen, 2.0 * reach / max(radius * circle, TINY)), abs(s.above), radius);
		}
		float round_by = 2.0 * q * sqrt(max(1.0 - q * q, 0.0));
		vec3 ahead = cross(a.axis, a.out_way);
		vec3 out_way = cos(turn) * a.out_way + sin(turn) * ahead;
		ahead = cos(turn) * ahead - sin(turn) * a.out_way;
		vec3 up = toward.x * out_way + toward.y * a.axis;
		vec3 side = toward.x * a.axis - toward.y * out_way;
		vec3 off = -2.0 * q * q * up + round_by * side;
		facing = a.straight * (up + off) - a.lean * ahead;
		at = -(s.above + a.lean * s.along) / a.straight * up - s.along * ahead + radius * a.straight * off;
		at = mat3(VIEW_MATRIX) * (drawn_unit * circle * at) + EYE_OFFSET;
	}
	VERTEX = at;
	own_color = linear(INSTANCE_CUSTOM.z);
}

void fragment() {
	vec3 normal = normalize(facing);
	if (all_round > 0.5 && dot(normal, (INV_VIEW_MATRIX * vec4(VERTEX, 0.0)).xyz) > 0.0) {
		normal = -normal;
	}
	ErMaterialFog fog = er_material_fog(VERTEX, INV_VIEW_MATRIX);
	// (for the screen's cavity: lines.gd)
	NORMAL = mat3(VIEW_MATRIX) * normal;
	ALBEDO = er_look(own_color, normal, mat4(1.0)) * fog.tint;
	FOG = fog.fog;
	if (show != 0) {
		ALBEDO = er_shown(VERTEX);
		FOG = vec4(0.0);
	}
}
