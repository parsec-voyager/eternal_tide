// A fractal written as a list of steps (the engine's march::steps, whose View this draws): the part of its shader that's
// the same for every list. The engine writes the rest about it, out of the list itself (march::shader): a round of the
// steps for a point's offset from the camera's orbit (round_from) and, once past that, for the point itself (round_plain);
// and how the orbit's numbers are laid out.

// Where a point starts (four of starts a start): its ball's own start, or by which side of the ball's cuts it's on
int start_of(vec3 p) {
	int next = int(shells[shell_at(p)].x);
	while (next < 0) {
		vec4 sides = splits[-2 * next - 1];
		next = int(dot(splits[-2 * next - 2], vec4(p, 1.0)) < 0.0 ? sides.x : sides.y);
	}
	return 4 * next;
}

vec3 offset_at(int start, vec3 p) {
	vec4 at = vec4(p, 1.0);
	return vec3(dot(starts[start], at), dot(starts[start + 1], at), dot(starts[start + 2], at));
}

float step_from(vec3 p, float fine) {
	int start = start_of(p);
	vec3 d = offset_at(start, p);
	int i = int(starts[start + 3].x);
	float stretched = starts[start + 3].y;
	vec3 own = unit * p;
	vec3 z;
	float r;
	float by;
	float its;
	while (true) {
		z = orbit_at(i) + d;
		r = length(z);
		if (r > BAILOUT) {
			return from_first && i == 0 ? (r - WITHIN) / unit : left(r) / stretched;
		}
		if (stretched * fine > TOLD) {
			return 0.0;
		}
		if (i + 1 >= orbit_length) {
			break;
		}
		round_from(i, d, own, by, its);
		stretched = stretched * by + GROWN * unit;
		i++;
	}
	vec3 c = at_camera + own;
	for (int after = 0; after < MOST_AFTER; after++) {
		round_plain(z, c, by, its);
		stretched = stretched * by + GROWN * unit;
		r = length(z);
		if (r > BAILOUT) {
			return left(r) / stretched;
		}
		if (stretched * fine > TOLD) {
			return 0.0;
		}
	}
	return 0.0;
}

// Which way the surface faces is told by how the distance changes over this many pixels about the point: over 14,000 pixels
// of 5 views' (2026-12-22) the light on one was off by 0.093 from the mean of 25 rays through it, and by 0.17 told by the
// orbit's own derivative, which is one point's of a pixel full of knobs, and shook 3.7 times as much as the view moved
const float ABOUT = 2.0;
// How many times as far as it's clear a ray steps, and the share of a pixel it takes for one
const float RELAX = 1.5;
const float NEARER = 1.0;

vec3 surface(vec3 p, float pixel, out vec3 normal) {
	vec2 e = vec2(1.0, -1.0);
	float h = 0.577 * ABOUT * pixel;
	float fine = ABOUT * pixel;
	normal = e.xyy * step_from(p + h * e.xyy, fine) + e.yyx * step_from(p + h * e.yyx, fine)
			+ e.yxy * step_from(p + h * e.yxy, fine) + e.xxx * step_from(p + h * e.xxx, fine);
	float size = length(normal);
	normal = size > 0.0 ? normal / size : -normalize(p);
	// The color its orbit adds up to, a round's fading out as a pixel comes to cover a share of what it tells apart
	int start = start_of(p);
	vec3 d = offset_at(start, p);
	int i = int(starts[start + 3].x);
	float stretched = starts[start + 3].y;
	float tone = starts[start + 3].z;
	vec3 own = unit * p;
	vec3 z = orbit_at(i) + d;
	bool plain = false;
	for (int round_ = 0; round_ < MOST_ROUNDS; round_++) {
		float seen = 1.0 - smoothstep(0.1, 1.0, stretched * pixel);
		if (length(z) > BAILOUT || seen <= 0.0) {
			break;
		}
		float by;
		float its;
		if (!plain && i + 1 < orbit_length) {
			round_from(i, d, own, by, its);
			i++;
			z = orbit_at(i) + d;
		} else {
			plain = true;
			round_plain(z, at_camera + own, by, its);
		}
		tone += seen * its;
		stretched = stretched * by + GROWN * unit;
	}
	return palette_at(tone);
}
