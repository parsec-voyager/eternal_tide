// A land of pyramids with pyramids on every face (the engine's march::koch, whose View this draws; its sources are
// there): each face has faces of its own, flat on it or standing, and all that's on one is under a low pyramid of a few
// sides. A ray goes from one such pyramid to the next, down to the last one that it's under at each step, and has met
// the land where that's too small to tell apart. The first pass's goes by how far it's clear all round (step_from()).
#include "res://march_head.gdshaderinc"

// The sorts of face, and how many a view's balls start from at the most (the engine's)
const int GROUND = 0;
const int TRIANGLE = 1;
const int HALF = 2;
const int SQUARE = 3;
const int MOST_LEVELS = 24;
// A face is told apart while one of its numbers is this many times the finest thing's size, and has all of its color
// and light at 3 times that: until then those of the one it's on
const float FINEST = 1.0;
// How much of a pixel past where it goes over to another face a ray's next step starts
const float OVER = 0.005;
// How far a float32's roundings may put a point behind a face that its ray came to, in the face's numbers
const float ROUNDED = 4.0e-7;
const float NEARER = 1.0;
const float RELAX = 1.0;
const float NEVER = 1.0e30;
// The ground's color, where nothing stands that's big enough to see
const vec3 PLAIN = vec3(0.604, 0.507, 0.342);
// A ball's four numbers: its first face, the one after its last, and how big it is. A face's three rows: a point in its
// own numbers, by the view's
uniform vec4 faces[192];
// What each is: its sort, 4 times its color (0: the ground's, else one more than the palette's) and 32 times how deep
// it is
uniform ivec4 kinds[16];

// One of a face's own: a way is scale * (its numbers taken turn places on, then the first two changed over if swapped)
// in its numbers, and a place more further on
struct Own {
	int face;
	bool stands;
	int turn;
	bool swapped;
	vec3 scale;
	vec3 more;
};

vec3 way_in(Own own, vec3 way) {
	way = own.turn == 0 ? way : own.turn == 1 ? way.yzx : way.zxy;
	return own.scale * (own.swapped ? way.yxz : way);
}

// The one of its own that a point over a face, or in what stands on it, has to do with (not the ground's). All of a
// sort look alike from every side, so the face is turned or mirrored first till the point is in one part of it
Own own_of(int face, vec3 p) {
	Own own = Own(face, false, 0, false, vec3(2.0), vec3(0.0));
	if (face == TRIANGLE) {
		float last = max(p.x, max(p.y, p.z));
		own.turn = p.x == last ? 1 : p.y == last ? 2 : 0;
		own.stands = last - (p.x + p.y + p.z - 1.0) / 3.0 <= 0.5;
		own.face = own.stands ? HALF : TRIANGLE;
		own.scale = own.stands ? vec3(-2.0, -2.0, 2.0) : vec3(2.0);
		own.more = own.stands ? vec3(1.0, 1.0, -1.0) : vec3(0.0, 0.0, -1.0);
		return own;
	}
	vec2 signs = face == SQUARE ? mix(vec2(1.0), vec2(-1.0), lessThan(p.xy, vec2(0.0))) : vec2(1.0);
	vec2 at = signs * p.xy;
	own.swapped = at.y > at.x;
	at = own.swapped ? at.yx : at;
	signs = own.swapped ? signs.yx : signs;
	if (face == HALF) {
		// (one line at a time: a point on a line of two has to be on one side of it for both)
		bool first = at.x + at.y < 1.0 / 3.0;
		bool middle = !first && at.x - at.y < 1.0 / 3.0;
		bool turned = !middle && !first && at.x < 2.0 / 3.0;
		own.face = middle ? SQUARE : HALF;
		own.scale = vec3(turned ? -3.0 : 3.0, 3.0, 3.0);
		own.more = middle ? vec3(-1.0, -1.0, 0.0) : vec3(first ? 0.0 : turned ? 2.0 : -2.0, 0.0, 0.0);
		return own;
	}
	own.stands = at.x + at.y < 0.5;
	own.face = own.stands ? TRIANGLE : SQUARE;
	own.scale = vec3(signs, 1.0) * (own.stands ? 2.0 : 4.0);
	own.more = own.stands ? vec3(0.0) : at.x - at.y < 0.5 ? vec3(-2.0, -1.0, 0.0) : vec3(-3.0, 0.0, 0.0);
	return own;
}

// The ground's triangle under a point of it: whether that's turned half about, and how far on a place is in its numbers
vec3 tile_at(vec3 p, out bool about) {
	vec3 under = floor(p - (p.x + p.y + p.z - 1.0) / 3.0);
	// (they come to 0 or -1, or a rounding's to blame, right by a corner)
	float across = under.x + under.y;
	under.z = clamp(under.z, -1.0 - across, -across);
	about = across + under.z < -0.5;
	return about ? 1.0 + under : -under;
}

// A place in it but for that (one 1), or a way (0)
vec3 in_tile(vec3 p, float one, bool about) {
	return about ? 2.0 / 3.0 * (p.x + p.y + p.z - one) - p : p;
}

// The sides of what holds all that's on a face, but for the face itself, each over 0 within; of a way (one 0), how fast
// each grows along it
vec4 over(int face, vec3 p, float one) {
	if (face == TRIANGLE) {
		return vec4(one - p.y - p.z, one - p.x - p.z, one - p.x - p.y, one);
	}
	if (face == HALF) {
		return vec4(p.x - 2.0 * p.z, p.y - 2.0 * p.z, one - p.x - p.y - 2.0 * p.z, one);
	}
	if (face == SQUARE) {
		return one - 2.0 * p.z + vec4(-p.x - p.y, p.y - p.x, p.x - p.y, p.x + p.y);
	}
	return vec4(1.5 * one - p.x - p.y - p.z, one, one, one);
}

// How far over the face itself
float above(int face, vec3 p, float one) {
	return face == HALF || face == SQUARE ? p.z : p.x + p.y + p.z - one;
}

// The same of the walls about the space that only it has, of its bigger one's own
vec4 walls(int face, bool stands, vec3 p, float one) {
	if (face == TRIANGLE && !stands) {
		return vec4(p - (p.x + p.y + p.z - one) / 3.0, one);
	}
	if (face == HALF && stands) {
		return vec4(p.x + p.z, p.y + p.z, one - p.x - p.y - 2.0 * p.z, one);
	}
	if (face == SQUARE) {
		return one + vec4(-p.x - p.y, p.y - p.x, p.x - p.y, p.x + p.y);
	}
	return face == GROUND ? vec4(one) : vec4(p.x, p.y, one - p.x - p.y, one);
}

// How long each of those sides' ways is
vec4 over_long(int face) {
	return face == TRIANGLE ? vec4(1.41422, 1.41422, 1.41422, 1.0) : face == HALF ? vec4(2.23607, 2.23607, 2.4495, 1.0)
			: face == SQUARE ? vec4(2.4495) : vec4(1.73206, 1.0, 1.0, 1.0);
}

vec4 walls_long(int face, bool stands) {
	return face == HALF && stands ? vec4(1.41422, 1.41422, 2.4495, 1.0)
			: face == SQUARE ? vec4(1.41422) : vec4(1.0, 1.0, 1.41422, 1.0);
}

float least(vec4 v) {
	return min(min(v.x, v.y), min(v.z, v.w));
}

float most(vec4 v) {
	return max(max(v.x, v.y), max(v.z, v.w));
}

// How far along a ray leaves the first of some sides, by what they are at its start and how fast they grow along it
float leaves(vec4 at, vec4 rate) {
	return least(mix(vec4(NEVER), -at / rate, lessThan(rate, vec4(0.0))));
}

// How far along it has crossed all that it's outside of (NEVER: it goes away from one)
float enters(vec4 at, vec4 rate, bvec4 outside) {
	return most(mix(vec4(0.0), mix(vec4(NEVER), -at / rate, greaterThan(rate, vec4(0.0))), outside));
}

// A ball's face's numbers of a point (one 1) or a way (0)
vec3 in_face(int i, vec3 p, float one) {
	return vec3(dot(faces[3 * i], vec4(p, one)), dot(faces[3 * i + 1], vec4(p, one)), dot(faces[3 * i + 2], vec4(p, one)));
}

int kind_of(int i) {
	return kinds[i >> 2][i & 3];
}

// How big one of its numbers is in the view
float size_of(int i) {
	return inversesqrt(dot(faces[3 * i].xyz, faces[3 * i].xyz));
}

float step_from(vec3 p, float fine) {
	vec4 ball = shells[shell_at(p)];
	float on = ball.z - length(p);
	for (int i = int(ball.x); i < int(ball.y); i++) {
		vec3 q = in_face(i, p, 1.0);
		int face = kind_of(i) & 3;
		float size = size_of(i);
		float to_face = -above(face, q, 1.0) / (face == HALF || face == SQUARE ? 1.0 : 1.73206);
		float off = max(to_face, most(-over(face, q, 1.0) / over_long(face)));
		if (off >= 0.0) {
			on = min(on, size * off);
			continue;
		}
		float clear = NEVER;
		for (int level = 0; level < MOST_LEVELS && size >= FINEST * fine; level++) {
			clear = min(clear, size * least(over(face, q, 1.0) / over_long(face)));
			bool stands = false;
			if (face == GROUND) {
				bool about;
				vec3 more = tile_at(q, about);
				q = in_tile(q, 1.0, about) + more;
				face = TRIANGLE;
			} else {
				Own own = own_of(face, q);
				q = way_in(own, q) + own.more;
				face = own.face;
				stands = own.stands;
				size /= own.scale.z;
			}
			if (above(face, q, 1.0) < 0.0) {
				return 0.0;
			}
			off = most(-over(face, q, 1.0) / over_long(face));
			if (off >= 0.0) {
				clear = min(clear, size * least(walls(face, stands, q, 1.0) / walls_long(face, stands)));
				return max(min(clear, size * off), 0.0);
			}
		}
		return 0.0;
	}
	return max(on, 0.0);
}

#ifdef ARCS
// (march_ray.gdshaderinc's, whose steps go on along the ray by these. Kept from one to the next: the last face that the
// ray was under what holds all on it, until it leaves that: its start and way in the face's numbers, the face and how
// big one of them is, 0 for none, and how far along it leaves)
struct Along {
	vec3 from;
	vec3 way;
	int face;
	float size;
	float leave;
};

struct Clear {
	float ball;
	float on;
	float off;
};

Along none_kept() {
	return Along(vec3(0.0), vec3(0.0), GROUND, 0.0, 0.0);
}

// How far a ray goes on from its point far along it before it may meet the land (off 0: it's in it)
Clear clear_along(vec3 from, vec3 along, float far, float touch, float fine, inout Along kept) {
	if (kept.size == 0.0) {
		vec3 p = from + far * along;
		vec4 ball = shells[shell_at(p)];
		float ahead = dot(p, along);
		float on = sqrt(ahead * ahead + max(ball.z * ball.z - dot(p, p), 0.0)) - ahead;
		for (int i = int(ball.x); i < int(ball.y) && kept.size == 0.0; i++) {
			Along its = Along(in_face(i, from, 1.0), in_face(i, along, 0.0), kind_of(i) & 3, size_of(i), 0.0);
			vec4 at = over(its.face, its.from, 1.0);
			vec4 rate = over(its.face, its.way, 0.0);
			bvec4 outside = lessThan(at + far * rate, vec4(0.0));
			float climb = above(its.face, its.way, 0.0);
			float down = above(its.face, its.from, 1.0);
			float up = down + far * climb;
			its.leave = leaves(at, rate);
			if (up >= 0.0 && !any(outside)) {
				kept = its;
				continue;
			}
			// (the step before may have gone past the face itself, by its edge, where nothing on it is over it far enough)
			if (up < 0.0 && climb < 0.0 && up > (2.0 * OVER * fine + ROUNDED * its.size) * climb
					&& least(walls(its.face, false, its.from + far * its.way, 1.0)) >= 0.0) {
				return Clear(0.0, 0.0, 0.0);
			}
			float enter = max(enters(at, rate, outside), up >= 0.0 ? 0.0 : climb > 0.0 ? -down / climb : NEVER);
			float leave = min(its.leave, climb < 0.0 ? -down / climb : NEVER);
			// (what's under the ground is land: a ray that's over what stands there as its rounding has it is in that)
			on = enter < leave || its.face == GROUND ? min(on, enter - far) : on;
		}
		if (kept.size == 0.0) {
			return Clear(0.0, max(on, 0.0), NEVER);
		}
	}
	// Down to the first of its own faces, of its own's own and so on that the point isn't under
	for (int level = 0; level < MOST_LEVELS && kept.size >= FINEST * fine; level++) {
		Along its;
		vec3 q = kept.from + far * kept.way;
		bool stands = false;
		if (kept.face == GROUND) {
			bool about;
			vec3 more = tile_at(q, about);
			its = Along(in_tile(kept.from, 1.0, about) + more, in_tile(kept.way, 0.0, about), TRIANGLE, kept.size, 0.0);
		} else {
			Own own = own_of(kept.face, q);
			its = Along(way_in(own, kept.from) + own.more, way_in(own, kept.way), own.face, kept.size / own.scale.z, 0.0);
			stands = own.stands;
		}
		q = its.from + far * its.way;
		// (under a flat one, by a rounding, it's in the land as well)
		if (above(its.face, q, 1.0) < 0.0) {
			break;
		}
		vec4 at = over(its.face, its.from, 1.0);
		vec4 rate = over(its.face, its.way, 0.0);
		bvec4 outside = lessThan(at + far * rate, vec4(0.0));
		its.leave = leaves(at, rate);
		if (any(outside)) {
			float enter = enters(at, rate, outside);
			float on = min(kept.leave, max(leaves(walls(its.face, stands, its.from, 1.0), walls(its.face, stands, its.way, 0.0)), far));
			on = enter < its.leave ? min(on, enter) : on;
			kept.size = kept.leave > on + OVER * fine ? kept.size : 0.0;
			return Clear(0.0, max(on - far, 0.0), NEVER);
		}
		kept = its;
	}
	return Clear(0.0, 0.0, 0.0);
}
#endif

vec3 color_of(int color) {
	return color == 0 ? PLAIN : palette[color - 1].rgb;
}

// The way a face's surface faces, by what the view's own three ways are in its numbers
vec3 facing(int face, mat3 ways) {
	return normalize((face == HALF || face == SQUARE ? vec3(0.0, 0.0, 1.0) : vec3(1.0)) * ways);
}

vec3 surface(vec3 p, float pixel, out vec3 normal) {
	// Where its ray ended (p is a hair before), under the last face that's told apart: what stands has the color of how
	// deep down it is, and more or less of its light and color while it's small
	p += TOUCH * pixel * normalize(p);
	vec4 ball = shells[shell_at(p)];
	int first = int(ball.x);
	vec3 q = vec3(0.0);
	float within = -NEVER;
	for (int i = first; i < int(ball.y); i++) {
		vec3 its = in_face(i, p, 1.0);
		int face = kind_of(i) & 3;
		float inside = min(above(face, its, 1.0), least(over(face, its, 1.0))) * size_of(i);
		if (inside > within) {
			within = inside;
			first = i;
			q = its;
		}
	}
	int face = kind_of(first) & 3;
	int level = kind_of(first) >> 5;
	float size = size_of(first);
	mat3 ways = transpose(mat3(faces[3 * first].xyz, faces[3 * first + 1].xyz, faces[3 * first + 2].xyz));
	normal = facing(face, ways);
	vec3 color = color_of(kind_of(first) >> 2 & 7);
	for (int i = 0; i < MOST_LEVELS && size >= FINEST * pixel; i++) {
		if (face == GROUND) {
			bool about;
			vec3 more = tile_at(q, about);
			q = in_tile(q, 1.0, about) + more;
			ways = mat3(in_tile(ways[0], 0.0, about), in_tile(ways[1], 0.0, about), in_tile(ways[2], 0.0, about));
			face = TRIANGLE;
			continue;
		}
		Own own = own_of(face, q);
		q = way_in(own, q) + own.more;
		ways = mat3(way_in(own, ways[0]), way_in(own, ways[1]), way_in(own, ways[2]));
		face = own.face;
		size /= own.scale.z;
		if (own.stands) {
			float seen = smoothstep(1.0, 3.0, size / (FINEST * pixel));
			normal = mix(normal, facing(face, ways), seen);
			color = mix(color, color_of(4 - (level & 3)), seen);
		}
		level++;
	}
	normal = normalize(normal);
	return color;
}
