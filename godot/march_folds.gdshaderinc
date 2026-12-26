// The Menger sponge by folding (the engine's march::folds, whose View this draws; its sources are there): a step
// mirrors a point into one corner of the cube and makes that corner's cube as big as the whole. A ball starts at the
// last level bigger than it, the mirrors of the levels before that cross it applied first.
#include "res://march_head.gdshaderinc"

// Mirrors a ball at most, and levels a point is folded through past its ball's start (the engine's)
const int MOST_MIRRORS = 8;
const int MOST_LEVELS = 24;
// How many times as far as it's clear a ray steps, and the share of a pixel it takes for one
const float RELAX = 1.5;
const float NEARER = 1.0;
// A ball's mirrors: (normal, the camera's distance). A ball's four numbers: its first level's cube half across, that
// level, how many mirrors it has
uniform vec4 mirrors[64];
// The cubes about the camera's as big as a ball's first, 3 a side: how far the middle one goes down each axis from the
// camera and how far up (two a ball), and the level that cut out each: an int for each x, 3 bits a cube by y, then z (0: none did;
// else 1 more than which of the palette's colors its walls have)
uniform vec4 ends[16];
uniform ivec4 cut_by[SHELLS];
// A hole's walls have no color or light of their own while it's under twice this many pixels across, all of it at 6 times:
// finer, they'd only glitter
const float SEEN = 1.5;

// A point as it lies in its ball's first cube
vec3 placed(int k, vec3 p) {
	int first = k * MOST_MIRRORS;
	int end = first + int(shells[k].z);
	for (int i = first; i < end; i++) {
		p -= 2.0 * min(dot(mirrors[i], vec4(p, 1.0)), 0.0) * mirrors[i].xyz;
	}
	vec4 at = vec4(p, 1.0);
	return vec3(dot(rows[3 * k], at), dot(rows[3 * k + 1], at), dot(rows[3 * k + 2], at));
}

vec3 folded(vec3 y) {
	y = abs(y);
	y.xy = vec2(max(y.x, y.y), min(y.x, y.y));
	y.xz = vec2(max(y.x, y.z), min(y.x, y.z));
	y.yz = vec2(max(y.y, y.z), min(y.y, y.z));
	y.z = 1.0 / 3.0 - abs(y.z - 1.0 / 3.0);
	return 3.0 * y - vec3(2.0, 2.0, 0.0);
}

float step_from(vec3 p, float fine) {
	int k = shell_at(p);
	vec3 y = placed(k, p);
	float across = shells[k].x;
	for (int i = 0; i < MOST_LEVELS && across >= fine; i++) {
		y = folded(y);
		across /= 3.0;
	}
	vec3 q = abs(y) - 1.0;
	return across * (length(max(q, 0.0)) + min(max(q.x, max(q.y, q.z)), 0.0));
}

// The level that cut the space p is in (the first whose cube p is outside of) and that level's cube half across; the level
// -1 for none. One before p's ball starts is told by the cubes about the camera's: by how far off their faces are, as a
// float has a wall close to the camera on either side of itself by where it lies across a cube that big
vec2 cut_at(vec3 p, float fine) {
	int k = shell_at(p);
	float across = shells[k].x;
	ivec3 at = 1 - ivec3(lessThan(p, -ends[2 * k].xyz)) + ivec3(greaterThan(p, ends[2 * k + 1].xyz));
	int before = (cut_by[k][at.x] >> (3 * (3 * at.y + at.z))) & 7;
	if (before > 0) {
		return vec2(float(before - 1), across);
	}
	vec3 y = clamp(placed(k, p), -1.0, 1.0);
	for (int i = 1; i < MOST_LEVELS && across >= fine; i++) {
		y = folded(y);
		across /= 3.0;
		if (any(greaterThan(abs(y), vec3(1.0)))) {
			return vec2(shells[k].y + float(i), across);
		}
	}
	return vec2(-1.0, across);
}

// The way out of the cube y is in (or the nearest to it), by its axes as they lie in the view
vec3 out_of(vec3 y, vec3 a, vec3 b, vec3 c) {
	vec3 q = abs(y) - 1.0;
	float most = max(q.x, max(q.y, q.z));
	// (inside, by its nearest face)
	vec3 off = most > 0.0 ? max(q, 0.0) : vec3(greaterThanEqual(q, vec3(most)));
	off *= sign(y);
	return normalize(off.x * a + off.y * b + off.z * c);
}

vec3 surface(vec3 p, float pixel, out vec3 normal) {
	// The way out of the nearest cube, by the point's folding with the axes as they lie there: a side mirrored turns its
	// axis round, two sorted change places. A cube's faces come in as it grows from SEEN pixels across half of it to 3
	// times that: until then the bigger cube's own, which it was cut from
	vec2 cut = cut_at(p, FINE * pixel);
	vec3 color = 0.25 * (palette[0] + palette[1] + palette[2] + palette[3]).rgb;
	if (cut.x >= 0.0) {
		color = mix(color, palette[int(cut.x) & 3].rgb, smoothstep(1.0, 3.0, cut.y / (SEEN * pixel)));
	}
	int k = shell_at(p);
	int first = k * MOST_MIRRORS;
	int count = int(shells[k].z);
	vec3 y = placed(k, p);
	vec3 a = rows[3 * k].xyz;
	vec3 b = rows[3 * k + 1].xyz;
	vec3 c = rows[3 * k + 2].xyz;
	float across = shells[k].x;
	normal = out_of(y, a, b, c);
	for (int i = 0; i < MOST_LEVELS && across >= 3.0 * SEEN * pixel; i++) {
		a *= y.x < 0.0 ? -1.0 : 1.0;
		b *= y.y < 0.0 ? -1.0 : 1.0;
		c *= y.z < 0.0 ? -1.0 : 1.0;
		y = abs(y);
		vec3 was;
		if (y.x < y.y) {
			y = y.yxz;
			was = a;
			a = b;
			b = was;
		}
		if (y.x < y.z) {
			y = y.zyx;
			was = a;
			a = c;
			c = was;
		}
		if (y.y < y.z) {
			y = y.xzy;
			was = b;
			b = c;
			c = was;
		}
		if (y.z > 1.0 / 3.0) {
			y.z = 2.0 / 3.0 - y.z;
			c = -c;
		}
		y = 3.0 * y - vec3(2.0, 2.0, 0.0);
		across /= 3.0;
		normal = normalize(mix(normal, out_of(y, a, b, c), smoothstep(1.0, 3.0, across / (SEEN * pixel))));
	}
	// (the point's own mirrors, the last first)
	bool crossed[8];
	for (int i = 0; i < count; i++) {
		float side = dot(mirrors[first + i], vec4(p, 1.0));
		crossed[i] = side < 0.0;
		p -= 2.0 * min(side, 0.0) * mirrors[first + i].xyz;
	}
	for (int i = count - 1; i >= 0; i--) {
		if (crossed[i]) {
			normal -= 2.0 * dot(normal, mirrors[first + i].xyz) * mirrors[first + i].xyz;
		}
	}
	return color;
}
