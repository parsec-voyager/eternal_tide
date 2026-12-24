// A map made of copies of itself (crates/godot/src/copies.rs) as rounded cones: a cone's side and a ball at each end,
// all tangent. An instance isn't placed as its mesh is made: its transform and custom data are the numbers the engine
// tells a solid by from an eye (its copies/shown.rs), and each vertex is worked out from them for the eye the picture's
// drawn from, so a trunk a million times the view is drawn as true as a twig beside it, and the mesh is spent only on
// what faces the eye, right out to the outline, which is exact at every level of detail.
//
// A solid is drawn while it's at least a pixel thick from the drone's camera (never from each eye: a headset's two show
// the same), so which ones are drawn depends on where the camera is, not on when they were picked.
//
// Lengths are in the batch's units, about where its eye was, in Godot's axes.
#include "res://tiny.gdshaderinc"
#include "res://fog.gdshaderinc"
#include "res://look.gdshaderinc"

// Where the drone's camera is drawn (world), the batch's unit there, and how far the camera has gone from the batch's
// eye
uniform vec3 drawn_from;
uniform float drawn_unit = 1.0;
uniform vec3 gone;
// A solid is looked for in the view before its corners are worked out if its radius is under so many times its distance
const float WIDE = 100.0;
// How many radians across what's drawn is at the least, and how far the view goes
uniform float thin = 0.001;
uniform float reach = 50000.0;
// A test's: 1 draws nothing but zeros (what march_ray.gdshaderinc has for a ray's steps), 2 the log2 of how far off it
// is over 17, as its digits in 32nds
uniform int show = 0;

// A corner worked out: where it is, which way the surface faces there (the world's axes), the solid's color, and how
// much more along the axis than where a ball meets the side it faces, toward the side (over 0: that's inside the solid)
struct Corner {
	vec3 at;
	vec3 facing;
	vec3 color;
	float covered;
};

struct Cone {
	// The way straight out from the axis to the eye, and the axis' own
	vec3 out_way;
	vec3 axis;
	// How far the eye is from the side, and 1 over how far from the axis
	float away;
	float curve;
	// How much narrower a unit of the side is, and longer a unit of the axis
	float sine;
	float cosine;
	// How far along the side the eye is, from its start and to its end
	vec2 along;
};

// The cone from an eye by further on (Shown::moved())
Cone moved(Cone c, vec3 by) {
	float up = dot(by, c.axis);
	vec3 across = by - up * c.axis;
	vec3 out_way = c.out_way + c.curve * across;
	float far = length(out_way);
	float more = (2.0 * dot(c.out_way, across) + c.curve * dot(across, across)) / (1.0 + far);
	float along = up * c.cosine - more * c.sine;
	c.out_way = far > 0.0 ? out_way / far : c.out_way;
	c.away += more * c.cosine + up * c.sine;
	c.curve /= max(far, TINY);
	c.along += vec2(along, -along);
	return c;
}

// How far the eye is from a ball at an end of the side, and from its middle
vec2 ball_from(float away, float radius, float along) {
	float aside = away + radius;
	float middle = sqrt(aside * aside + along * along);
	return vec2((away * (aside + radius) + along * along) / (middle + radius), middle);
}

float distance_from(Cone c, vec2 radii) {
	if (c.along.x < 0.0) {
		return ball_from(c.away, radii.x, c.along.x).x;
	}
	return c.along.y < 0.0 ? ball_from(c.away, radii.y, c.along.y).x : c.away;
}

// Half a turn of so much, as its sine, true to the last digit however small (a GPU's own sin() needn't be)
float sine_of(float x) {
	float s = x * x;
	return x * (1.0 + s * (-1.0 / 6.0 + s * (1.0 / 120.0 + s * (-1.0 / 5040.0 + s * (1.0 / 362880.0 - s / 39916800.0)))));
}

// The sine of half the turn at a share (-1 to 1) of the way to the outline, whose own is most, round a circle of a
// radius that's near off: evenly where it's small, and where it's all but a wall as much finer as it's nearer
float half_turn(float share, float most, float near, float radius) {
	float whole = asin(min(most, 1.0));
	float over = max(2.0 * radius * whole / max(near, TINY), 0.01);
	float x = share * log(over + sqrt(over * over + 1.0));
	return sine_of(whole * 0.5 * (exp(x) - exp(-x)) / over);
}

// The same of a solid seen from inside, all the way round: the strips as wide as keeps each as near the round wall, for
// how far off it is itself (some near off and as much more as it's round from there), however near the wall the eye is
float turn_inside(float share, float most, float near, float radius) {
	float whole = asin(min(most, 1.0));
	float off = sqrt(near / max(2.0 * radius, TINY));
	float x = abs(share) * whole / (sqrt(off * off + whole) + off);
	return sign(share) * sine_of(x * (x + 2.0 * off));
}

// Whether the picture has none of a solid: both its balls (their middles in the view's space), and so all between them,
// are past the same side of the view
bool past_the_view(vec3 from, vec3 to, vec2 radii, mat4 projection) {
	mat4 rows = transpose(projection);
	vec4 a = projection * vec4(from, 1.0);
	vec4 b = projection * vec4(to, 1.0);
	// (left, right, down and up: how far in from each, times how long that side's own vector is)
	vec4 in_a = vec4(a.w + a.x, a.w - a.x, a.w + a.y, a.w - a.y);
	vec4 in_b = vec4(b.w + b.x, b.w - b.x, b.w + b.y, b.w - b.y);
	vec4 long = vec4(length(rows[3].xyz + rows[0].xyz), length(rows[3].xyz - rows[0].xyz),
		length(rows[3].xyz + rows[1].xyz), length(rows[3].xyz - rows[1].xyz));
	return any(lessThan(max(in_a + radii.x * long, in_b + radii.y * long), vec4(0.0)));
}

vec3 linear(float packed) {
	uint bits = uint(packed + 0.5);
	vec3 c = vec3(float(bits >> 16u), float((bits >> 8u) & 255u), float(bits & 255u)) / 255.0;
	return mix(pow((c + 0.055) / 1.055, vec3(2.4)), c / 12.92, lessThanEqual(c, vec3(0.04045)));
}

// A corner of the solid from the eye, corner being the mesh's: across the side (-1 to 1) and along it (0 to 1); or of a
// ball, from the middle of what's seen of it: which way (a unit vector) and 2 (the first end's) or 4 (the second's)
// more than how far out to the outline (0 to 1). With whole on, it's not what's seen from outside but all of it.
Corner placed(Cone c, vec2 radii, vec3 corner, bool whole) {
	Corner made;
	vec3 normal = c.cosine * c.out_way + c.sine * c.axis;
	vec3 down = c.cosine * c.axis - c.sine * c.out_way;
	if (corner.z < 1.0) {
		// (how thick it is, or would be if it went on, where the eye is: under 0 past the point it narrows to)
		float radius = 1.0 / max(c.curve, TINY) - c.away * c.cosine;
		float most = whole || c.away <= 0.0 ? 1.0 : sqrt(c.away * c.curve / (2.0 * c.cosine));
		// (a wall's no wider than the view)
		most = min(most, 2.0 * reach / max(abs(radius), TINY));
		float q = whole ? turn_inside(corner.x, most, abs(c.away), abs(radius))
			: half_turn(corner.x, most, abs(c.away), abs(radius));
		float turn = 2.0 * q * sqrt(max(1.0 - q * q, 0.0));
		vec3 round_way = cross(c.axis, c.out_way);
		// (nor longer; and its corners closer together by the eye)
		float near = max(abs(c.away), 1.0e-4 * reach / 50000.0);
		vec2 ends = clamp(vec2(-c.along.x, c.along.y), vec2(-2.0 * reach), vec2(2.0 * reach)) / near;
		ends = sign(ends) * log(abs(ends) + sqrt(ends * ends + 1.0));
		float x = mix(ends.x, ends.y, corner.y);
		float far = corner.y <= 0.0 ? clamp(-c.along.x, -2.0 * reach, 2.0 * reach)
			: corner.y >= 1.0 ? clamp(c.along.y, -2.0 * reach, 2.0 * reach) : 0.5 * near * (exp(x) - exp(-x));
		made.facing = c.cosine * ((1.0 - 2.0 * q * q) * c.out_way + turn * round_way) + c.sine * c.axis;
		made.covered = -1.0;
		vec3 off = -2.0 * q * q * c.out_way + turn * round_way;
		made.at = -c.away * normal + far * down + max(radius - c.sine * far, 0.0) * off;
		return made;
	}
	bool first = corner.z < 3.5;
	float radius = first ? radii.x : radii.y;
	float along = first ? c.along.x : -c.along.y;
	vec2 far = ball_from(c.away, radius, along);
	// The way from its middle to the eye, and two across
	vec3 way = ((c.away + radius) * normal + along * down) / max(far.y, TINY);
	float side = way.z >= 0.0 ? 1.0 : -1.0;
	float a = -1.0 / (side + way.z);
	float b = way.x * way.y * a;
	vec3 right = vec3(1.0 + side * way.x * way.x * a, side * b, -side * way.x);
	vec3 up = vec3(b, side + way.y * way.y * a, -way.y);
	float most = whole || far.x <= 0.0 ? 1.0 : sqrt(far.x / (2.0 * far.y));
	most = min(most, 2.0 * reach / max(radius, TINY));
	float share = corner.z - (first ? 2.0 : 4.0);
	float q = whole ? turn_inside(share, most, abs(far.x), radius) : half_turn(share, most, abs(far.x), radius);
	vec3 off = -2.0 * q * q * way + 2.0 * q * sqrt(max(1.0 - q * q, 0.0)) * (corner.x * right + corner.y * up);
	made.facing = way + off;
	made.covered = (dot(made.facing, c.axis) - c.sine) * (first ? 1.0 : -1.0);
	made.at = -far.x * way + radius * off;
	return made;
}

// A corner in the view's space, of the picture's own eye: the mesh's, of the solid that an instance's transform and
// custom data tell
Corner er_corner(vec3 corner, mat4 told, vec4 more, mat4 view, mat4 inv_view, mat4 projection, vec3 eye_offset,
		bool whole) {
	Cone c;
	c.out_way = told[0].xyz;
	c.axis = told[1].xyz;
	c.away = told[2].x;
	c.curve = told[2].y;
	c.sine = told[2].z;
	c.cosine = sqrt(max(1.0 - c.sine * c.sine, 0.0));
	c.along = told[3].xy;
	vec2 radii = vec2(told[3].z, more.x);
	c = moved(c, gone);
	float far = distance_from(c, radii);
	bool ball = c.along.x + c.along.y <= 0.0;
	// (all of its corners at one place: nothing)
	Corner none = Corner(vec3(0.0), vec3(0.0, 0.0, 1.0), vec3(0.0), 1.0);
	float wide = max(radii.x, radii.y);
	if (far > reach || 2.0 * wide < thin * far || (ball && (corner.z < 1.0 || corner.z > 3.5))) {
		return none;
	}
	vec3 eye = ((inv_view * vec4(eye_offset, 1.0)).xyz - drawn_from) / drawn_unit;
	// (one much bigger than how far off it is would be told by too few digits: it's drawn, wherever it is)
	if (wide < WIDE * abs(far)) {
		vec3 normal = c.cosine * c.out_way + c.sine * c.axis;
		vec3 down = c.cosine * c.axis - c.sine * c.out_way;
		vec3 from = -(c.away + radii.x) * normal - c.along.x * down - eye;
		vec3 to = -(c.away + radii.y) * normal + c.along.y * down - eye;
		mat3 turn = mat3(view);
		if (past_the_view(turn * (drawn_unit * from) + eye_offset, turn * (drawn_unit * to) + eye_offset,
				1.001 * drawn_unit * radii, projection)) {
			return none;
		}
	}
	Corner made = placed(moved(c, eye), radii, corner, whole);
	made.at = mat3(view) * (drawn_unit * made.at) + eye_offset;
	made.color = linear(more.y);
	return made;
}

vec3 er_shown(vec3 at) {
	float told = show == 2 ? log2(max(length(at), 1.0)) / 17.0 : 0.0;
	return (floor(fract(told * vec3(1.0, 32.0, 1024.0)) * 32.0) + 0.5) / 32.0;
}
