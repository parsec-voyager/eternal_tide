// A fractal written as a list of steps (the engine's march::steps, whose View this draws): the part of its shader that's
// the same for every list. The engine writes the rest about it, out of the list itself (march::shader): a round of the
// steps for a point's offset from the camera's orbit (round_from) and, once past that, for the point itself (round_plain);
// and how the orbit's numbers are laid out. A POINT is a vec3, or with a list whose points may sleep a round a vec4, the 4th
// whether it does.

// Where a point starts (four of starts a start): its ball's own start, or by which side of the ball's cuts it's on
int start_of(vec3 p) {
	int next = int(shells[shell_at(p)].x);
	while (next < 0) {
		vec4 sides = splits[-2 * next - 1];
		next = int(dot(splits[-2 * next - 2], vec4(p, 1.0)) < 0.0 ? sides.x : sides.y);
	}
	return 4 * next;
}

POINT offset_at(int start, vec3 p) {
	vec4 at = vec4(p, 1.0);
	vec3 d = vec3(dot(starts[start], at), dot(starts[start + 1], at), dot(starts[start + 2], at));
	return point_of(d, starts[start + 3].w);
}

// How far a point's orbit got by offsets from the camera's: at that one's round i, off it by d, a view unit stretched so
// much; what its rounds add to the point's color
struct Went {
	int i;
	POINT d;
	float stretched;
	float tone;
};

// Where a point starts
Went begun_at(vec3 p) {
	int start = start_of(p);
	vec4 from = starts[start + 3];
	return Went(int(from.x), offset_at(start, p), from.y, from.z);
}

// A point's rounds by its offset, for as long as that's finer than a float of the point's own tells
Went went_on(Went went, vec3 p, float fine) {
	vec3 own = unit * p;
	while (went.i + 1 < orbit_length && went.stretched * fine <= PLAIN) {
		if (!GROWS && length((orbit_at(went.i) + went.d).xyz) > BAILOUT) {
			break;
		}
		float by;
		float its;
		round_from(went.i, went.d, own, by, its);
		went.stretched = went.stretched * by + GROWN * unit;
		went.i++;
		// (one that has settled stays as it is, its color too)
		if (SETTLES && by <= SETTLED) {
			break;
		}
		went.tone += its;
	}
	return went;
}

Went went_from(vec3 p, float fine) {
	return went_on(begun_at(p), p, fine);
}

// The rest of them on its own, and how far the fractal is by where it ends: as soon as it's out of the cube that orbits
// which never leave stay in, if these steps have one (steps::Cube), once it's far out, or once it settles (steps::Settling)
float step_out(Went went, POINT z, vec3 p, float fine, bool soon) {
	vec3 c = at_camera + unit * p;
	vec3 middle = SHARE * c;
	float stretched = went.stretched;
	soon = soon && CUBED;
	for (int i = went.i; i < orbit_length + MOST_AFTER; i++) {
		if (soon) {
			vec3 off = abs(z.xyz - middle);
			float past = max(off.x, max(off.y, off.z)) - HALF;
			if (past > CLEAR) {
				return CAREFUL * past / (stretched + AGAINST * unit);
			}
		} else if (dot(z.xyz, z.xyz) > BAILOUT * BAILOUT) {
			float r = length(z.xyz);
			return !GROWS && from_first && i == 0 ? (r - WITHIN) / unit : left(r) / stretched;
		}
		float far = SETTLES ? far_out(z.xyz) : 1.0;
		if (stretched * fine > TOLD * far * far) {
			break;
		}
		float by;
		float its;
		round_plain(z, c, by, its);
		stretched = stretched * by + GROWN * unit;
		if (SETTLES && by <= SETTLED) {
			// (from outside no nearer than the ball it's all in; and from far outside no further)
			float past = length(c) - 1.001 * WITHIN;
			if (past > OUTSIDE * WITHIN) {
				return past / unit;
			}
			float off = settled_at(z.xyz) / stretched;
			return past > 0.0 ? max(off, past / unit) : off;
		}
	}
	return 0.0;
}

float step_on(Went went, vec3 p, float fine, bool soon) {
	return step_out(went, orbit_at(went.i) + went.d, p, fine, soon);
}

float step_from(vec3 p, float fine) {
	return step_on(went_from(p, fine), p, fine, true);
}

// Which way the surface faces is told by how the distance changes over this many pixels about the point: over 14,000 pixels
// of 5 views' (2026-12-22) the light on one was off by 0.093 from the mean of 25 rays through it, and by 0.17 told by the
// orbit's own derivative, which is one point's of a pixel full of knobs, and shook 3.7 times as much as the view moved
const float ABOUT = 2.0;
// How many times as far as it's clear a ray steps
const float RELAX = 1.5;

#ifndef FOLDS
// (by orbits followed far out: the cube's flat sides would show as flat light)
float step_to(vec3 p, float fine) {
	return step_on(went_from(p, fine), p, fine, false);
}

vec3 surface(vec3 p, float pixel, out vec3 normal) {
	vec2 e = vec2(1.0, -1.0);
	float h = 0.577 * ABOUT * pixel;
	float fine = ABOUT * pixel;
	normal = e.xyy * step_to(p + h * e.xyy, fine) + e.yyx * step_to(p + h * e.yyx, fine)
			+ e.yxy * step_to(p + h * e.yxy, fine) + e.xxx * step_to(p + h * e.xxx, fine);
	float size = length(normal);
	normal = size > 0.0 ? normal / size : -normalize(p);
	// The color its orbit adds up to, a round's fading out as a pixel comes to cover a share of what it tells apart
	Went went = went_from(p, pixel);
	float tone = went.tone;
	POINT z = orbit_at(went.i) + went.d;
	float stretched = went.stretched;
	for (int i = went.i; i < orbit_length + MOST_AFTER; i++) {
		float seen = 1.0 - smoothstep(0.1, 1.0, stretched * pixel);
		if (dot(z.xyz, z.xyz) > BAILOUT * BAILOUT || seen <= 0.0) {
			break;
		}
		float by;
		float its;
		round_plain(z, at_camera + unit * p, by, its);
		if (SETTLES && by <= SETTLED) {
			break;
		}
		tone += seen * its;
		stretched = stretched * by + GROWN * unit;
	}
	return palette_at(tone);
}
#endif
