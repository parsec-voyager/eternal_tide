// A tube folded from a thinner one, Hilbert's curve as a solid (the engine's march::cubes, whose View this draws; its
// sources are there): cubes with narrow gaps between, each again made of such cubes by a table. A ray goes through the
// open cells between one by one, each told by going down from its ball's cells: so each of its steps goes all the way
// to the next wall it may meet, and there are few. The first pass's goes by how far it's clear all round (step_from()).
#include "res://march_head.gdshaderinc"

// Lanes a side of a cube, its parts (a gap is one across, a lane one less than there are lanes), how many times smaller
// each tube is, and cells a side (the engine's)
const float LANES = 4.0;
const float PARTS = 15.0;
const float SMALLER = 5.0;
const int CELLS = 7;
const int MOST_LEVELS = 24;
// A gap is told apart from twice the finest thing's size on, and has all of its walls' color and light at 3 times that:
// until then the wall's it's in
const float FINEST_GAP = 2.0;
// How much of a pixel past a cell's side a ray's next step starts; and how much past the one it ends at: a hair less
// than TOUCH, as far as the point whose light is told is before the ray's end, so that's in the open yet, right before
// it
const float OVER = 0.01;
const float IN_IT = 0.4;
const float NEARER = 1.0;
const float RELAX = 1.0;
const float NEVER = 1.0e30;
// The outermost walls
const vec3 OUTER = vec3(0.82, 0.76, 0.63);
// What's in each state's cells: a row a state, one more than another state's number, or 0 for an open one
uniform sampler2D cells : filter_nearest, repeat_disable;
// A ball's rows: where its lower cells end and its upper ones start along each axis, and how big their cubes are; where
// the lower ones start, and their level's color; where the upper ones end, and 1 if the ball holds the whole instead,
// from low to high. Its numbers: which of the lower and of the upper cells are gaps (1 along x, 2 along y, 4 along z)
// Where the cubes that a ball's lower and upper cells are told as start
uniform vec4 starts[16];
// What's in a ball's 8 cells: a state, or under 0 what cut it: -1 nothing (outside), -2 less its color
uniform ivec4 states[16];

// A cell: where it is, where the cube it's told as starts (a gap is a cube's second layer and the gaps beside it) and
// how big that is, what's in it, and its level's color
struct Room {
	vec3 low;
	vec3 high;
	vec3 start;
	bvec3 gap;
	float side;
	int state;
	int level;
};

// The cell of its ball's that a point is in
Room first_room(int k, vec3 p) {
	vec4 between = rows[3 * k];
	vec4 low = rows[3 * k + 1];
	vec4 high = rows[3 * k + 2];
	bool whole = high.w > 0.5;
	bvec3 upper = whole ? bvec3(false) : greaterThanEqual(p, between.xyz);
	Room room;
	room.low = mix(low.xyz, between.xyz, upper);
	room.high = whole ? high.xyz : mix(between.xyz, high.xyz, upper);
	room.start = mix(starts[2 * k].xyz, starts[2 * k + 1].xyz, upper);
	ivec2 gaps = ivec2(shells[k].xy);
	ivec3 kinds = ivec3(upper.x ? gaps.y : gaps.x, upper.y ? gaps.y : gaps.x, upper.z ? gaps.y : gaps.x);
	room.gap = bvec3((kinds.x & 1) != 0, (kinds.y & 2) != 0, (kinds.z & 4) != 0);
	room.side = between.w;
	int at = 4 * int(upper.x) + 2 * int(upper.y) + int(upper.z);
	room.state = states[2 * k + (at >> 2)][at & 3];
	room.level = int(low.w);
	return room;
}

// The cell of a cell's own that a point in it is in, and which that is
Room own_room(Room room, vec3 p, out ivec3 cell) {
	float part = room.side / PARTS;
	vec3 parts = (p - room.start) / part;
	vec3 lane = floor(parts / LANES);
	// (a rounding past the cell's own side is in it still)
	cell = 2 * ivec3(lane) + ivec3(greaterThanEqual(parts - LANES * lane, vec3(LANES - 1.0)));
	cell = clamp(cell, ivec3(room.gap), ivec3(CELLS - 1) - (CELLS - 4) * ivec3(room.gap));
	ivec3 half = cell / 2;
	ivec3 gap = cell - 2 * half;
	Room own;
	own.gap = notEqual(gap, ivec3(0));
	own.side = room.side / SMALLER;
	own.low = room.start + part * (LANES * vec3(half) + (LANES - 1.0) * vec3(gap));
	own.high = own.low + part * mix(vec3(LANES - 1.0), vec3(1.0), own.gap);
	own.start = own.low - vec3(gap) * (LANES - 1.0) * own.side / PARTS;
	own.level = (room.level + 1) & 3;
	float held = texelFetch(cells, ivec2(cell.x + CELLS * (cell.y + CELLS * cell.z), room.state), 0).r;
	own.state = int(held * 255.0 + 0.5) - 1;
	if (own.state < 0) {
		own.state = -2 - room.level;
	}
	return own;
}

// The open cell a point is in, or the piece of the tube, told down to gaps FINEST_GAP times fine wide
Room room_at(int k, vec3 p, float fine) {
	Room room = first_room(k, p);
	for (int i = 0; i < MOST_LEVELS && room.state >= 0 && room.side >= FINEST_GAP * PARTS * fine; i++) {
		ivec3 cell;
		room = own_room(room, p, cell);
	}
	return room;
}

float step_from(vec3 p, float fine) {
	int k = shell_at(p);
	vec3 low = rows[3 * k + 1].xyz;
	vec3 high = rows[3 * k + 2].xyz;
	vec3 off = max(max(low - p, p - high), 0.0);
	if (rows[3 * k + 2].w > 0.5 && off != vec3(0.0)) {
		return length(off);
	}
	Room room = room_at(k, p, fine);
	vec3 in_it = min(p - room.low, room.high - p);
	return room.state < 0 ? max(min(in_it.x, min(in_it.y, in_it.z)), 0.0) : 0.0;
}

// A ray's way with no number of it 0: what it never comes to is then very far off, on the side it's going to
vec3 slanted(vec3 along) {
	return mix(along, vec3(1.0e-9), equal(along, vec3(0.0)));
}

#ifdef ARCS
// (march_ray.gdshaderinc's, whose steps go on along the ray by these. Kept from one to the next: whether it's in the
// tube)
struct Along {
	bool met;
};

struct Clear {
	float ball;
	float on;
	float off;
};

Along none_kept() {
	return Along(false);
}

// How far a ray goes on from its point far along it before it may meet the tube (off 0: it's in it)
Clear clear_along(vec3 from, vec3 along, float far, float touch, float fine, inout Along kept) {
	if (kept.met) {
		return Clear(0.0, 0.0, 0.0);
	}
	vec3 p = from + far * along;
	int k = shell_at(p);
	along = slanted(along);
	vec3 over = vec3(1.0) / along;
	vec3 low = rows[3 * k + 1].xyz;
	vec3 high = rows[3 * k + 2].xyz;
	if (rows[3 * k + 2].w > 0.5 && (any(lessThan(p, low)) || any(greaterThan(p, high)))) {
		// On to the whole's near side, if that's ahead
		vec3 one = (low - p) * over;
		vec3 other = (high - p) * over;
		vec3 enter = min(one, other);
		vec3 leave = max(one, other);
		float at = max(max(enter.x, enter.y), max(enter.z, 0.0));
		return Clear(0.0, at < min(leave.x, min(leave.y, leave.z)) ? at : NEVER, NEVER);
	}
	Room room = room_at(k, p, fine);
	vec3 on = (mix(room.low, room.high, greaterThan(along, vec3(0.0))) - p) * over;
	kept.met = room.state >= 0;
	return Clear(0.0, kept.met ? (IN_IT - 2.0 * OVER) * fine : max(min(on.x, min(on.y, on.z)), 0.0), NEVER);
}
#endif

// The side that a ray came into a cube by, or that it leaves an open cell by (its axis), from a point in it
int side_met(Room room, vec3 p, vec3 over, bvec3 ahead) {
	bool open = room.state < 0;
	vec3 on = (mix(room.low, room.high, open ? ahead : not(ahead)) - p) * over * (open ? 1.0 : -1.0);
	return on.x < on.y ? (on.x < on.z ? 0 : 2) : (on.y < on.z ? 1 : 2);
}

vec3 cut_color(int state) {
	return state == -1 ? OUTER : palette[(-2 - state) & 3].rgb;
}

vec3 surface(vec3 p, float pixel, out vec3 normal) {
	// p is a hair before its ray met the tube, in the gap whose side it met: that has the color of the cubes that gap was
	// cut from. While it's narrow it has more or less of the side's of the cube it's in that the ray came in by, and so on
	// up. (The ray's way is as if it came from the drone's camera: an eye beside it makes no difference in a hair.)
	vec3 along = slanted(normalize(p));
	vec3 over = vec3(1.0) / along;
	bvec3 ahead = greaterThan(along, vec3(0.0));
	int k = shell_at(p);
	Room room = first_room(k, p);
	int a = side_met(room, p, over, ahead);
	normal = vec3(0.0);
	normal[a] = ahead[a] ? -1.0 : 1.0;
	if (room.state < 0) {
		return cut_color(room.state);
	}
	vec3 color = OUTER;
	if (rows[3 * k + 2].w < 0.5) {
		// (by the ball's other cell across that side)
		vec3 beside = p;
		beside[a] = rows[3 * k][a] + (p[a] < rows[3 * k][a] ? 1.0 : -1.0) * room.side;
		color = cut_color(min(first_room(k, beside).state, -1));
	}
	for (int i = 0; i < MOST_LEVELS && room.side >= FINEST_GAP * PARTS * FINE * pixel && room.state >= 0; i++) {
		float seen = smoothstep(1.0, 3.0, room.side / (FINEST_GAP * PARTS * pixel));
		vec3 its = palette[room.level].rgb;
		bvec3 gap = room.gap;
		ivec3 cell;
		room = own_room(room, p, cell);
		a = side_met(room, p, over, ahead);
		int end = ahead[a] ? int(gap[a]) : (gap[a] ? 3 : CELLS - 1);
		if (room.state < 0 || cell[a] != end) {
			vec3 way = vec3(0.0);
			way[a] = ahead[a] ? -1.0 : 1.0;
			color = mix(color, its, seen);
			normal = mix(normal, way, seen);
		}
	}
	normal = normalize(normal);
	return color;
}
