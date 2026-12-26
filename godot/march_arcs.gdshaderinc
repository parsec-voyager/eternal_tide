// Long steps along a ray, for the lists of steps that fold at a box and a ball (the engine's march::arcs, whose docs say
// why; the same line by line): up to the first crease that a ray's orbit crosses, what a round makes of the whole ray is an
// arc of a circle, s further on at
//   at + s (2 speed - s bow) / (1 - 2 lean s + turn s^2)
// so where the ray comes too near the fractal, or to that crease, is solved for, not felt for.
#define ARCS

// How many of the finest things told apart the creases of a round must be away for the ray's next step to go on from it,
// not from its first round; how far past the nearest crease a step ends, of the finest thing (it may not, further than it's
// clear); a view so wide that the point itself, added each round, bends its arcs, and how much of what a ray is kept clear
// by that may come to; what a round's numbers may be off by
const float KEPT = 32.0;
const float OVER = 0.5;
const float DRIFTS = 1.0e-5;
const float MISSED = 0.2;
const float ROUNDED = 4.0e-6;

// What a round (i; orbit_length: past the camera's orbit) makes of a ray from its point far along it on
struct Along {
	float far;
	int i;
	// The point's own (its offset from the camera's orbit, for as long as that lasts), and the arc from there
	vec3 at;
	vec3 speed;
	vec3 bow;
	float lean;
	float turn;
	// How far a view unit has been stretched at most
	float stretched;
	// One over how far on the nearest crease is that any round so far folds at
	float near;
};

// One over how far on a number that changes at this speed, with this bow, crosses the crease ahead of it, gap away (both
// the way it's going); if it never does, one over where it's back, as far as it surely stays this side of the one behind
// (or under 0)
float crossing(Along o, float speed, float bow, float gap) {
	float b = speed + gap * o.lean;
	float d = b * b - gap * (bow + gap * o.turn);
	bool back = min(d, gap) < 0.0;
	return (back ? bow : b + sqrt(max(d, 0.0))) / max(back ? speed + speed : gap, TINY);
}

// The same of the crease ahead of a number between low and high, or outside them
float ahead(Along o, float at, float low, float high, float speed, float bow) {
	bool falls = speed < 0.0;
	float gap = falls ? at - (at > high ? high : low) : (at < low ? low : high) - at;
	return crossing(o, abs(speed), falls ? -bow : bow, gap);
}

// A round further, but for its point: where it folds, by how much it stretches there, half what the point adds each unit
// along the ray, and whether that bends its arc (MISSED)
void fold(inout Along o, Folds folds, float by, vec3 down, bool drifts, float missed) {
	float x = ahead(o, folds.at.x, folds.low.x, folds.high.x, o.speed.x, o.bow.x);
	float y = ahead(o, folds.at.y, folds.low.y, folds.high.y, o.speed.y, o.bow.y);
	float z = ahead(o, folds.at.z, folds.low.z, folds.high.z, o.speed.z, o.bow.z);
	vec3 way = vec3(folds.at.x < folds.low.x || folds.at.x > folds.high.x ? -1.0 : 1.0,
			folds.at.y < folds.low.y || folds.at.y > folds.high.y ? -1.0 : 1.0,
			folds.at.z < folds.low.z || folds.at.z > folds.high.z ? -1.0 : 1.0);
	vec3 to = folds.to * way;
	float lean = 2.0 * dot(to, o.speed);
	float turn = 4.0 * dot(o.speed, o.speed) - 2.0 * dot(to, o.bow);
	float rim = ahead(o, folds.square, folds.inner, folds.outer, lean, -turn);
	o.near = max(o.near, max(max(x, y), max(z, rim)));
	// (between the ball's rims it turns inside out: over the square)
	float over = folds.square > folds.inner && folds.square < folds.outer ? by * SQUARE : 0.0;
	lean *= over;
	turn *= over;
	o.lean -= lean;
	o.turn += turn;
	vec3 grown = SIGN * by * way;
	o.speed = grown * (o.speed - lean * to) + down;
	o.bow = grown * (o.bow + turn * to) + 4.0 * o.lean * down;
	o.stretched = o.stretched * by + unit;
	if (drifts) {
		o.near = max(o.near, pow(max(unit * o.turn / max(o.stretched * missed, TINY), 0.0), 1.0 / 3.0));
	}
}

// The same round from s further along the ray on, short of its nearest crease
Along further(Along o, float s) {
	float over = 1.0 / (1.0 + s * (s * o.turn - 2.0 * o.lean));
	vec3 moved = s * over * (2.0 * o.speed - s * o.bow);
	o.lean = (o.lean - s * o.turn) * over;
	o.turn *= over;
	o.speed = over * (o.speed - s * o.bow) + o.lean * moved;
	o.bow = over * o.bow + o.turn * moved;
	o.at += moved;
	o.near /= 1.0 - s * o.near;
	o.far += s;
	return o;
}

// The first round of the ray from p on: where its ball ends or a cut is, others start
Along begun(vec3 p, vec3 along, float far) {
	int shell = shell_at(p);
	// (never as far as the crease that isn't there)
	float near = 1.0 / (shell == 0 ? reach : max(reach * exp2(-2.0 * float(shell)) - length(p), TINY));
	int next = int(shells[shell].x);
	while (next < 0) {
		vec4 cut = splits[-2 * next - 2];
		vec4 sides = splits[-2 * next - 1];
		float over = dot(cut, vec4(p, 1.0));
		near = max(near, -dot(cut.xyz, along) / (over == 0.0 ? TINY : over));
		next = int(over < 0.0 ? sides.x : sides.y);
	}
	int start = 4 * next;
	vec4 from = starts[start + 3];
	vec3 speed = vec3(dot(starts[start].xyz, along), dot(starts[start + 1].xyz, along), dot(starts[start + 2].xyz, along));
	// (what's out of the cube is so by as much less as that moves with the point)
	float stretched = from.y + abs(SHARE) * unit;
	return Along(far, int(from.x), offset_at(start, p), 0.5 * speed, vec3(0.0), 0.0, 0.0, stretched, near);
}

// Whether a round's point z (o's) ends the ray's orbit there: out of the cube (past: by how much), or as fine as what's told
// apart; near: one over how far on it's need of the way gone from the ray at least, by any round so far
bool ended(Along o, vec3 z, vec3 c, vec3 down, float need, float fine, inout float near, out float past) {
	vec3 off = z - SHARE * c;
	vec3 out_by = abs(off) - HALF;
	past = max(out_by.x, max(out_by.y, out_by.z));
	// Out of it by the number that's furthest out: all the way on where it's so by keep times how far the ray is, and as many
	// times more as it's stretched more there (1 over the arc's own divisor), the ray is clear
	float keep = need * o.stretched * (1.0 / CAREFUL);
	float room = past - keep * o.far - ROUNDED;
	if (room > 0.0) {
		vec3 way = out_by.x == past ? vec3(sign(off.x), 0.0, 0.0) : out_by.y == past ? vec3(0.0, sign(off.y), 0.0) :
				vec3(0.0, 0.0, sign(off.z));
		// (the cube moves with the point: a part of s cubed, taken as if it were as far as the nearest crease)
		float drift = 2.0 * SHARE * dot(down, way);
		float speed = dot(o.speed, way) - 0.5 * (keep + drift) - past * o.lean;
		float bow = dot(o.bow, way) - past * o.turn - 2.0 * o.lean * drift + o.turn * max(drift, 0.0) / o.near;
		float d = speed * speed + room * bow;
		near = min(near, max(o.near, d < 0.0 ? 0.0 : (sqrt(max(d, 0.0)) - speed) / room));
	}
	return past > CLEAR || o.stretched * fine > TOLD;
}

// How clear of the fractal a ray is from a point on: how far off it is there, as good as told (0: nearer than the finest
// thing told apart); how far it surely is (march::arcs::Clear); and how far on along the ray none of it is within what's kept
// clear, as far as that can be told in one go
struct Clear {
	float off;
	float ball;
	float on;
};

// The same from the ray's point far along it, told down to fine, need of the way gone being kept clear. kept: the round the
// last call's ray may go on from
Clear clear_along(vec3 from, vec3 along, float far, float need, float fine, inout Along kept) {
	vec3 p = from + far * along;
	Along o;
	if ((far - kept.far) * kept.near < 1.0) {
		o = further(kept, far - kept.far);
	} else {
		o = begun(p, along, far);
	}
	vec3 own = unit * p;
	vec3 c = at_camera + own;
	vec3 down = 0.5 * unit * along;
	float kept_to = 1.0 / max(KEPT * fine, TINY);
	bool drifts = unit > DRIFTS * o.stretched;
	float missed = MISSED * need * far;
	float near = 1.0 / TINY;
	float past = 0.0;
	bool done = false;
	float by;
	float its;
	Folds folds;
	// By its offset from the camera's orbit while that's finer than a float of its own
	while (o.i < orbit_length) {
		vec3 z = orbit_at(o.i) + o.at;
		if (o.i + 1 == orbit_length || o.stretched * fine > PLAIN) {
			o.at = z;
			o.i = orbit_length;
			break;
		}
		if (o.near < kept_to) {
			kept = o;
		}
		done = ended(o, z, c, down, need, fine, near, past);
		if (done) {
			break;
		}
		round_from(o.i, o.at, own, by, its, folds);
		fold(o, folds, by, down, drifts, missed);
		o.i++;
	}
	for (int k = 0; !done && k < orbit_length + MOST_AFTER; k++) {
		if (o.near < kept_to) {
			kept = o;
		}
		if (ended(o, o.at, c, down, need, fine, near, past)) {
			break;
		}
		round_plain(o.at, c, by, its, folds);
		fold(o, folds, by, down, drifts, missed);
	}
	if (past <= CLEAR) {
		return Clear(0.0, 0.0, 1.0 / near);
	}
	return Clear(CAREFUL * past / o.stretched, CAREFUL * CLEAR / (o.stretched + CLEAR * sqrt(max(o.turn, 0.0))), 1.0 / near);
}

// Nothing to go on from: a crease right ahead of a place behind the ray's start
Along none_kept() {
	return Along(-1.0, 0, vec3(0.0), vec3(0.0), vec3(0.0), 0.0, 0.0, 0.0, 1.0 / TINY);
}
