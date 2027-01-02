// The Romanesco (the engine's march::buds, whose View this draws; what it is and its sources are there): a cone of buds
// round and round, each the whole again. A point goes down from bud to bud, each time into the one whose cone is the
// nearest, till that's as small as a pixel or well clear of the point. It starts in the bud, or among the few, that its
// ball about the camera has: a cone far bigger than the ball is told by how its distance changes from the camera on.
#include "res://march_head.gdshaderinc"

// How many times as far as it's clear a ray steps, and the share of a pixel it takes for one
const float RELAX = 1.0;
const float NEARER = 1.0;
// How far about a point (pixels) the way its surface faces goes by
const float ABOUT = 2.0;
// The engine's: the cone that holds a whole (its cosine, its sine, where it ends down and out); the one the buds sit on;
// how many levels a point goes down from its ball's
const vec2 HULL = vec2(0.6364821547541607, 0.7712914278529878);
const float LOW = -0.95;
const float WIDE = 0.86;
const vec2 CONE = vec2(0.7880107536067219, 0.6156614753256583);
const int MOST_LEVELS = 24;
// A bud this far clear of a point (the bud is 1) is told by its cone alone, and one no bigger than so many pixels
const float START = 0.3;
const float SMALL = 1.43;
// How many times as far as the points about one that its way is told by the next bud is where theirs are all gone down alike
const float ALIKE = 10.0;
// A whole's first bud, in the whole's numbers: a point in its own is BUD p + TO; and how big it is
const mat3 BUD = mat3(
		vec3(-1.7199305734304078, 0.0, 0.9930023795575135),
		vec3(0.0, -1.9860047591150267, 0.0),
		vec3(0.9930023795575135, 0.0, 1.7199305734304078));
const vec3 TO = vec3(1.8413915477442546, 0.0, 0.31056456283617184);
const float BIG = 0.5035234660996506;
// 1 over the ln of how many times as big a bud is as the next one up
const float STEPS_UP = 21.7727684682467;
// What its level adds to a point's color: by how high up its bud's side it is, the height that adds nothing,
// and the least it's taken for
const float ROUND = 0.7;
const float MIDDLE = 0.68;
const float LEAST = 0.5;

// A ball's (shells): its first node, how many side by side, how far the camera is from the cone theirs are told from, and
// how far from the camera the ball is sure of. A node, five each: the way out from a bud's axis through the camera, round
// it and up it, and as their fourth numbers how far out the camera is and how far it's from the cone by its side and its
// foot; by its rim, then how big the bud is, and which way out the camera is in the bud's own numbers; and the color so far,
// how it changes from the camera on and what it is there. One with more in it is 0 big: its last has those, as a ball's
uniform vec4 nodes[240];
// So many buds further up undone, a turn and a stretch: 0 to 15, and 0 to 15 sixteens
uniform vec4 turns[16];

// How far a point is from the cone that holds a whole
float hull(vec3 q) {
	float out_ = length(q.xy);
	return max(out_ * HULL.x + q.z * HULL.y, max(LOW - q.z, out_ - WIDE));
}

// Where a point lies from the camera in a cone's ways, and how much further out from its axis than the camera (w)
vec4 off(vec4 x, vec4 y, vec4 z, vec3 p) {
	vec3 to = vec3(dot(x.xyz, p), dot(y.xyz, p), dot(z.xyz, p));
	float far = length(vec2(x.w + to.x, to.y));
	return vec4(to, (to.x * (x.w + x.w + to.x) + to.y * to.y) / (x.w + far + 1.0e-30));
}

// How a whole's k-th bud is turned and how many times it's grown to the whole's size
vec3 turn_of(float k) {
	int at = int(k);
	vec2 a = turns[at & 15].xy;
	vec2 b = turns[at >> 4].zw;
	vec2 by = vec2(a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x);
	return vec3(by, length(by));
}

// A way in that bud's numbers
vec3 by_turn(vec3 v, vec3 by) {
	return BUD * vec3(by.x * v.x - by.y * v.y, by.x * v.y + by.y * v.x, by.z * v.z);
}

// A point in them, and how big the bud is
vec3 in_bud(vec3 p, float k, out float size) {
	vec3 by = turn_of(k);
	size = BIG / by.z;
	return by_turn(p, by) + TO;
}

// How far it is from that bud's cone
float cone_of(vec3 p, float k) {
	float size;
	return hull(in_bud(p, k, size)) * size;
}

// For one under a whole's first bud: one of the first 13 beside it, that none of the others is
float beside(float k, bool first) {
	return k >= 0.0 ? min(k, 255.0) : k >= -3.0 ? k + 3.0 : first && k >= -8.0 ? k + 10.0 : k >= -5.0 ? k + 5.0
			: k + 13.0 * floor((12.5 - k) / 13.0);
}

// The bud of a whole nearest to a point, by its cone: how far that is, how far the next one's is, and which the two are.
// They're of the four about the point in the lattice that the buds' 5 spirals and 8 make.
vec4 nearest(vec3 p) {
	float out_ = length(p.xy);
	float along = out_ * CONE.y - p.z * CONE.x + 0.6 * abs(out_ * CONE.x + p.z * CONE.y);
	float up = -log(max(along, 0.02 * length(p) + 1.0e-30)) * STEPS_UP;
	float round_ = (p.x == 0.0 && p.y == 0.0 ? 0.0 : atan(p.y, p.x)) / TAU;
	float first = 5.0 * floor(up * 0.0557280900008412 - 8.0 * round_) + 8.0 * floor(up * 0.0901699437494743 + 5.0 * round_);
	vec4 k = first + vec4(0.0, 5.0, 8.0, 13.0);
	bool end = first < 0.0 || first > 242.0;
	if (end) {
		k = vec4(beside(k.x, true), beside(k.y, false), beside(k.z, false), beside(k.w, false));
	}
	vec4 far = vec4(cone_of(p, k.x), cone_of(p, k.y), cone_of(p, k.z), cone_of(p, k.w));
	if (end) {
		// (one that's there twice counts once)
		far.y = k.y == k.x ? 1.0e9 : far.y;
		far.z = k.z == k.x || k.z == k.y ? 1.0e9 : far.z;
		far.w = k.w == k.x || k.w == k.y || k.w == k.z ? 1.0e9 : far.w;
	}
	// (the nearer of two, and of the other two; then the nearest of all, and the next)
	vec4 low = far.y < far.x ? vec4(far.yx, k.yx) : vec4(far.xy, k.xy);
	vec4 high = far.w < far.z ? vec4(far.wz, k.wz) : vec4(far.zw, k.zw);
	if (high.x < low.x) {
		vec4 was = low;
		low = high;
		high = was;
	}
	return high.x < low.y ? vec4(low.x, high.x, low.z, high.z) : low;
}

// The node nearest to a point of those side by side (group), by its cone: how far that is, and how far the next one's
vec2 nearest_node(vec3 p, vec4 group, out int at, out int next) {
	vec2 best = vec2(1.0e30);
	at = -1;
	next = -1;
	for (int k = 5 * int(group.x); k < 5 * int(group.x + group.y); k += 5) {
		vec4 it = off(nodes[k], nodes[k + 1], nodes[k + 2], p);
		float far = max(nodes[k + 1].w + HULL.x * it.w + HULL.y * it.z,
				max(nodes[k + 2].w - it.z, nodes[k + 3].x + it.w));
		if (far < best.x) {
			best = vec2(far, best.x);
			next = at;
			at = k;
		} else if (far < best.y) {
			best.y = far;
			next = k;
		}
	}
	return best;
}

// A way in the view as a node's bud has it (the bud is 1)
vec3 turned(vec3 v, int at) {
	vec4 its = nodes[at + 3];
	vec2 over = vec2(dot(nodes[at].xyz, v), dot(nodes[at + 1].xyz, v));
	return vec3(its.z * over.x - its.w * over.y, its.w * over.x + its.z * over.y, dot(nodes[at + 2].xyz, v)) / its.y;
}

// The point in that bud's numbers; off_: its group's
vec3 in_node(vec3 p, int at, float off_) {
	float out_ = nodes[at].w;
	float up = (off_ + nodes[at + 1].w - HULL.x * out_) / HULL.y;
	return vec3(nodes[at + 3].zw * out_, up) / nodes[at + 3].y + turned(p, at);
}

// What a bud of this size that a point q lies in adds to its color
float tone_of(vec3 q, float size, float fine) {
	return (1.0 - smoothstep(0.1, 1.0, fine / size)) * ROUND * (max((q.z + CONE.x) / CONE.x, LEAST) - MIDDLE);
}

// How far a line may go from a point, told down to buds fine across. It starts in a bud, the point in its numbers q and so
// big, or with none (0) in those its ball has
float told(vec3 p, vec3 q, float size, float fine) {
	vec4 group = shells[shell_at(p)];
	float clear = group.w - length(p);
	// Where it's gone down from: a ball's buds or a node's (group), a node (at; off, its group's), or a bud (q and size).
	// First the ball's, then what's beside the way down that a line may come to the soonest (then_): that's from the plane
	// where it's the nearest on, and no nearer than the cones it lies in (own).
	int at = -1;
	float off_ = 0.0;
	float soonest = -1.0e30;
	float own = size > 0.0 ? size * hull(q) : -1.0e30;
	float then_soonest = 1.0e30;
	float then_own = 1.0e30;
	int then_at = -1;
	float then_off = 0.0;
	// (a bud by the whole it's one of: the point in its numbers, how big that is, and which it is)
	vec3 then_q = vec3(0.0);
	float then_size = 0.0;
	float then_k = 0.0;
	float later = 1.0e30;
	for (int way = 0; way < 2; way++) {
		for (int depth = 0; depth < 16 && size == 0.0; depth++) {
			if (at < 0) {
				int next;
				vec2 best = nearest_node(p, group, at, next);
				off_ = group.z;
				if (group.y > 1.0) {
					float its = max(own, off_ + best.y);
					float bound = max(soonest, max(its, 0.5 * (best.y - best.x)));
					if (way == 0 && bound < then_soonest) {
						later = min(later, then_soonest);
						then_soonest = bound;
						then_own = its;
						then_at = next;
						then_off = off_;
					} else {
						later = min(later, bound);
					}
				}
				// (nothing of a bud is out of its cone: those at a whole's foot would be)
				own = max(own, off_ + best.x);
			}
			if (nodes[at + 3].y > 0.0) {
				size = nodes[at + 3].y;
				q = in_node(p, at, off_);
			} else {
				group = nodes[at + 4];
				at = -1;
			}
		}
		for (int level = 0; level < MOST_LEVELS && own <= START * size && size >= SMALL * fine; level++) {
			vec4 bud = nearest(q);
			float its = max(own, size * bud.y);
			float bound = max(soonest, max(its, 0.5 * size * (bud.y - bud.x)));
			if (way == 0 && bound < then_soonest) {
				later = min(later, then_soonest);
				then_soonest = bound;
				then_own = its;
				then_q = q;
				then_size = size;
				then_k = bud.w;
			} else {
				later = min(later, bound);
			}
			own = max(own, size * bud.x);
			float smaller;
			q = in_bud(q, bud.z, smaller);
			size *= smaller;
		}
		clear = min(clear, max(own, soonest + fine));
		if (then_soonest + fine >= clear) {
			break;
		}
		soonest = then_soonest;
		own = then_own;
		at = then_at;
		off_ = then_off;
		size = 0.0;
		if (then_size > 0.0) {
			q = in_bud(then_q, then_k, size);
			size *= then_size;
		}
	}
	return min(clear, later + fine);
}

float step_from(vec3 p, float fine) {
	return told(p, vec3(0.0), 0.0, fine);
}

vec3 surface(vec3 p, float pixel, out vec3 normal) {
	// Its color, by the buds it lies in, and a bud that all about it lies in too (the point in its numbers, how big it is, and
	// how the view's axes lie in it): nowhere near one beside it, nor the cones of those that one's in
	float h = 0.577 * ABOUT * pixel;
	vec3 all_q = vec3(0.0);
	float all_size = 0.0;
	mat3 all_ways = mat3(1.0);
	vec4 group = shells[shell_at(p)];
	float gap = 1.0e30;
	float own = -1.0e30;
	int at = -1;
	for (int depth = 0; depth < 16; depth++) {
		int next;
		vec2 best = nearest_node(p, group, at, next);
		gap = min(gap, best.y - best.x);
		own = max(own, group.z + best.x);
		if (nodes[at + 3].y > 0.0) {
			break;
		}
		group = nodes[at + 4];
	}
	float size = nodes[at + 3].y;
	vec3 q = in_node(p, at, group.z);
	mat3 ways = mat3(turned(vec3(1.0, 0.0, 0.0), at), turned(vec3(0.0, 1.0, 0.0), at), turned(vec3(0.0, 0.0, 1.0), at));
	float tone = nodes[at + 4].w + dot(nodes[at + 4].xyz, p);
	for (int level = 0; level < MOST_LEVELS && own <= START * size && size >= SMALL * pixel; level++) {
		if (min(gap, -own) > ALIKE * h) {
			all_q = q;
			all_size = size;
			all_ways = ways;
		}
		vec4 bud = nearest(q);
		gap = min(gap, size * (bud.y - bud.x));
		own = max(own, size * bud.x);
		float smaller;
		q = in_bud(q, bud.z, smaller);
		vec3 by = turn_of(bud.z);
		ways = mat3(by_turn(ways[0], by), by_turn(ways[1], by), by_turn(ways[2], by));
		size *= smaller;
		tone += tone_of(q, size, pixel);
	}
	normal = vec3(0.0);
	for (int k = 0; k < 4; k++) {
		vec3 e = vec3(k == 0 || k == 3 ? 1.0 : -1.0, k >= 2 ? 1.0 : -1.0, (k & 1) == 1 ? 1.0 : -1.0);
		normal += e * told(p + h * e, all_q + h * (all_ways * e), all_size, ABOUT * pixel);
	}
	float far = length(normal);
	normal = far > 0.0 ? normal / far : -normalize(p);
	// (there and back along the palette, from a crease's color to a tip's)
	float turn = tone - 2.0 * floor(0.5 * tone);
	return palette_at(0.05 + 0.66 * min(turn, 2.0 - turn));
}
