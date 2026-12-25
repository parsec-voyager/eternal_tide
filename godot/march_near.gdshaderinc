// What a list of steps that folds at a box and a ball looks like at a point, as march_steps.gdshaderinc's surface() has it
// (four points about it and the point itself), for less than half of its rounds: as long as no crease of a round's is
// among the five, a round makes the same of all of them, a turn and a stretch, and they're told together.

// How far apart in a round's own numbers they may be at most, told together (a round's stretch changes by as big a share
// across them)
const float TOGETHER = 0.03;

// What a round makes of the ways between points so near each other, where it folds (march_arcs.gdshaderinc's fold(), of a
// way itself and not half of it), if none of its creases is as near as apart
bool moved_on(inout mat3 ways, Folds folds, float by, float apart) {
	vec3 off = min(abs(folds.at - folds.low), abs(folds.at - folds.high));
	float rims = min(abs(folds.square - folds.inner), abs(folds.square - folds.outer));
	if (min(min(off.x, off.y), min(off.z, rims * RIMS)) <= apart) {
		return false;
	}
	vec3 way = vec3(folds.at.x < folds.low.x || folds.at.x > folds.high.x ? -1.0 : 1.0,
			folds.at.y < folds.low.y || folds.at.y > folds.high.y ? -1.0 : 1.0,
			folds.at.z < folds.low.z || folds.at.z > folds.high.z ? -1.0 : 1.0);
	vec3 grown = SIGN * by * way;
	vec3 to = folds.to * way;
	vec3 over = folds.square > folds.inner && folds.square < folds.outer ? 2.0 * by * SQUARE * to : vec3(0.0);
	ways[0] = grown * (ways[0] - dot(to, ways[0]) * over);
	ways[1] = grown * (ways[1] - dot(to, ways[1]) * over);
	ways[2] = grown * (ways[2] - dot(to, ways[2]) * over);
	ways[0].x += unit;
	ways[1].y += unit;
	ways[2].z += unit;
	return true;
}

vec3 surface(vec3 p, float pixel, out vec3 normal) {
	float h = 0.577 * ABOUT * pixel;
	float fine = ABOUT * pixel;
	vec3 own = unit * p;
	vec3 c = at_camera + own;
	// The start, if no cut to another is among them
	int next = int(shells[shell_at(p)].x);
	bool together = true;
	while (next < 0) {
		vec4 cut = splits[-2 * next - 2];
		vec4 sides = splits[-2 * next - 1];
		float over = dot(cut, vec4(p, 1.0));
		together = together && over * over > dot(cut.xyz, cut.xyz) * fine * fine;
		next = int(over < 0.0 ? sides.x : sides.y);
	}
	int start = 4 * next;
	vec4 from = starts[start + 3];
	Went went = Went(int(from.x), offset_at(start, p), from.y, from.z);
	bool begun = together;
	// What the rounds make of a way along each axis
	mat3 ways = transpose(mat3(starts[start].xyz, starts[start + 1].xyz, starts[start + 2].xyz));
	float by;
	float its;
	Folds folds;
	while (together && went.i + 1 < orbit_length && went.stretched * fine <= PLAIN) {
		vec3 after = went.d;
		round_from(went.i, after, own, by, its, folds);
		together = moved_on(ways, folds, by, went.stretched * fine);
		if (together) {
			went = Went(went.i + 1, after, went.stretched * by + unit, went.tone + its);
		}
	}
	bool plain = together;
	vec3 z = orbit_at(went.i) + went.d;
	while (together && went.stretched * fine <= TOGETHER && went.i < orbit_length + MOST_AFTER) {
		vec3 after = z;
		round_plain(after, c, by, its, folds);
		together = moved_on(ways, folds, by, went.stretched * fine);
		if (together) {
			went = Went(went.i + 1, went.d, went.stretched * by + unit, went.tone + its);
			z = after;
		}
	}

	// Each of the four on its own from there, by orbits followed far out (the cube's flat sides would show as flat light)
	normal = vec3(0.0);
	for (int k = 0; k < 4; k++) {
		vec3 e = vec3(k == 0 || k == 3 ? 1.0 : -1.0, k >= 2 ? 1.0 : -1.0, (k & 1) == 1 ? 1.0 : -1.0);
		vec3 q = p + h * e;
		Went own_ = went;
		vec3 at = z + ways * (h * e);
		if (!plain) {
			own_.d += ways * (h * e);
			if (!begun) {
				own_ = begun_at(q);
			}
			own_ = went_on(own_, q, fine);
			at = orbit_at(own_.i) + own_.d;
		}
		normal += e * step_out(own_, at, q, fine, false);
	}
	float size = length(normal);
	normal = size > 0.0 ? normal / size : -normalize(p);
	// The color the point's orbit adds up to, a round's fading out as a pixel comes to cover a share of what it tells apart
	if (!plain) {
		went = went_on(went, p, pixel);
		z = orbit_at(went.i) + went.d;
	}
	for (int i = went.i; i < orbit_length + MOST_AFTER; i++) {
		float seen = 1.0 - smoothstep(0.1, 1.0, went.stretched * pixel);
		if (dot(z, z) > BAILOUT * BAILOUT || seen <= 0.0) {
			break;
		}
		round_plain(z, c, by, its);
		went.tone += seen * its;
		went.stretched = went.stretched * by + unit;
	}
	return palette_at(went.tone);
}
