#version 450
// A land's ground worked out on the graphics chip (march_land.rs): its levels' points, each from the sixteen about it on
// the level before, and the highest of each cell of them, which the rays go by. point() is the engine's
// march::land::point, line by line: whole numbers throughout, so this ground is the one the flight is measured by, to its
// last digit. What the numbers mean is told there. (Overflow past 32 bits is only ever a uint's: a signed one's isn't
// defined everywhere.)

layout(local_size_x = 8, local_size_y = 8) in;

// A layer for each level: a point's slot is its place modulo the window's size. Heights over the window's base, and what
// packed() makes of the rest, both whole numbers a float32 holds
layout(set = 0, binding = 0, r32f) uniform image2DArray ground;
layout(set = 0, binding = 1, r32f) uniform image2DArray lines;
// The highest point of each cell of a level's own; and with what the finer levels have there, in the level's steps
layout(set = 0, binding = 2, r32f) uniform image2DArray own_tops;
layout(set = 0, binding = 3, r32f) uniform image2DArray all_tops;
// The coarsest level's points, as the engine has them
layout(set = 0, binding = 4, std430) readonly buffer Seeds {
	ivec2 seeds[];
};

layout(push_constant, std430) uniform Job {
	// The first point's place (its last 32 bits; for tops a cell's, its last 29) and how many across and up
	uvec2 low;
	ivec2 wide;
	// What to do; the level's layer and the other level's: the one before, or for tops the next finer (under 0: none)
	int what;
	int layer;
	int other;
	// What the other's base is over this one's (this one's steps; for tops twice that, in the finer's)
	int more;
	uint base;
	uint seed;
	int cut;
	int hold;
	// The other level's points that are there, in cells; for seeds, the points a side of theirs
	uvec2 other_low;
	ivec2 other_wide;
} job;

const int GROW = 0;
const int SEED = 1;
const int OWN_TOPS = 2;
const int ALL_TOPS = 3;

const int ONE = 256;
const int STEPS_A_CELL = 8;
const ivec4 SHARES[2] = ivec4[2](ivec4(0, 16, 0, 0), ivec4(-1, 9, 9, -1));
const ivec4 SLOPES[2] = ivec4[2](ivec4(-8, 0, 8, 0), ivec4(2, -22, 22, -2));
const int MOST_RISE = 1 << 20;
const int MOST_HIGH = (1 << 23) - 1;
const int WAVE = 14;
const uint CELL = 3u;
const int REACH = 9 << 14;
const int FLAT = 512;
const int STEEPEST = 614;
const int BUMPS = 983;
// Lower than any ground
const float NONE = -1.0e30;

uint mixed(uint h) {
	h ^= h >> 16;
	h *= 0x85EBCA6Bu;
	h ^= h >> 13;
	h *= 0xC2B2AE35u;
	return h ^ (h >> 16);
}

uint chance(uint x, uint y, uint seed) {
	uint b = y * 0x85EBCA77u;
	return mixed(((x * 0x9E3779B1u) ^ ((b << 13) | (b >> 19))) + seed);
}

int root(int x) {
	int r = int(sqrt(float(x)));
	r -= r * r > x ? 1 : 0;
	r += (r + 1) * (r + 1) <= x ? 1 : 0;
	return r;
}

int over(int a, int b) {
	int size = int(uint(abs(a)) / uint(b));
	return a < 0 ? -size : size;
}

int eased(int t) {
	return (((t * t) >> 12) * (12288 - 2 * t)) >> 12;
}

int sine(uint turn) {
	int past = int((turn + 16384u) & 65535u) - 32768;
	int z = (16384 - abs(past)) >> 2;
	return (z * (12288 - ((z * z) >> 12))) >> 13;
}

int packed_up(int line, int large) {
	return (clamp(line, -2047, 2047) + 2048) | (clamp(large, 0, 4095) << 12);
}

ivec3 slot(uvec2 at, int layer) {
	return ivec3(ivec2(at & uvec2(imageSize(ground).xy - 1)), layer);
}

ivec2 spot(uvec2 at, int layer) {
	ivec3 slot = slot(at, layer);
	return ivec2(int(imageLoad(ground, slot).r), int(imageLoad(lines, slot).r));
}

ivec2 point(uvec2 at) {
	// (the one of the parent's that it lies on or after: half its place, from the parent's own on)
	uvec2 parent = job.other_low * uint(STEPS_A_CELL);
	parent += uvec2(ivec2(at - 2u * parent) >> 1);
	int own = int(imageLoad(ground, slot(parent, job.other)).r);
	ivec2 odd = ivec2(at & 1u);
	int high = 0;
	int line = 0;
	int large = 0;
	int gx = 0;
	int gy = 0;
	for (int j = 0; j < 4; j++) {
		for (int i = 0; i < 4; i++) {
			ivec2 its = spot(parent + uvec2(ivec2(i, j) - 1), job.other);
			int rise = clamp(its.x - own, -MOST_RISE, MOST_RISE);
			int share = SHARES[odd.x][i] * SHARES[odd.y][j];
			high += share * rise;
			line += share * ((its.y & 4095) - 2048);
			large += share * (its.y >> 12);
			gx += SLOPES[odd.x][i] * SHARES[odd.y][j] * rise;
			gy += SHARES[odd.x][i] * SLOPES[odd.y][j] * rise;
		}
	}
	high = 2 * own + ((high + 64) >> 7) + job.more * ONE;
	line = clamp((line + 128) >> 8, -2047, 2047);
	large = clamp((large + 128) >> 8, 0, 4095);
	gx = (gx + 32) >> 6;
	gy = (gy + 32) >> 6;

	int most = max(abs(gx), abs(gy));
	int steep = 0;
	ivec2 across = ivec2(4096, 0);
	if (most > 0) {
		int shift = findMSB(most) - 13;
		ivec2 g = shift > 0 ? ivec2(gx, gy) >> shift : ivec2(gx, gy) * (1 << -shift);
		int size = root(g.x * g.x + g.y * g.y);
		across = ivec2(over(-g.y * 4096, size), over(g.x * 4096, size));
		steep = shift > 0 ? size << shift : size >> -shift;
	}

	uvec2 cell = at >> CELL;
	ivec2 f = ivec2((at & 7u) * 32u);
	int re = 0;
	int im = 0;
	int all = 1;
	int hill = 0;
	for (int dj = -2; dj <= 2; dj++) {
		for (int di = -2; di <= 2; di++) {
			uvec2 c = (cell + uvec2(ivec2(di, dj))) & 0x1FFFFFFFu;
			uint r = chance(c.x, c.y, job.seed);
			ivec2 p = f - ivec2(di, dj) * 256 - ivec2(r & 255u, (r >> 8) & 255u);
			int apart = p.x * p.x + p.y * p.y;
			if (apart >= REACH) {
				continue;
			}
			int t = (REACH - apart) / 9;
			int t2 = (t * t) >> 14;
			int weight = (((t2 * t2) >> 14) * t2) >> 14;
			uint turn = uint(p.x * across.x + p.y * across.y + WAVE * (4 << 16)) / uint(WAVE);
			re += (weight * sine(turn + 16384u)) >> 4;
			im += (weight * sine(turn)) >> 4;
			all += weight;
			hill += (weight * (int((r >> 16) & 255u) - 128)) >> 7;
		}
	}
	re >>= 10;
	im >>= 10;
	int strong = min((root(re * re + im * im) << 15) / all, 4096);
	int ratio = (min(abs(re), abs(im)) << 12) / max(max(abs(re), abs(im)), 1);
	int arc = ratio + ((((ratio * (4096 - ratio)) >> 12) * 1424) >> 12);
	if (abs(im) > abs(re)) {
		arc = 8192 - arc;
	}
	if (re < 0) {
		arc = 16384 - arc;
	}
	int wave = ((4096 - (arc >> 1)) * strong) >> 12;

	int near = max(2048 - 2 * (2048 - abs(line)), 0);
	int old = 2 * (line < 0 ? -near : near);
	int free = eased(min(((4096 - 2 * near) * 4096) / 2253, 4096));
	int shown = old + (((wave - old) * free) >> 12);
	int gentle = min(steep, 16384);
	int side = root(gentle * gentle + FLAT * FLAT);
	int deep = (min((job.cut * side) >> 10, STEEPEST) * WAVE) >> 1;
	int moved = (deep * (shown - 2048)) >> 12;
	moved += (over(hill * 256, all) * BUMPS) >> 8;

	large += (min(steep >> 6, 4095) - large) >> 2;
	int size = max(large, 32);
	int bits = findMSB(size) - 5;
	int part = ((size << 12) >> (bits + 5)) - 4096;
	int wall = eased((clamp(large - 240, 0, 720) * 4096) / 720);
	int bench = 4096 - job.hold - (((4096 - job.hold) * wall) >> 12);
	uint whole = job.base * uint(ONE) + uint(high);
	uint steps = job.base + uint(high >> 8);
	int layered = 0;
	for (int n = 0; n < 2; n++) {
		int k = bits + n;
		int up = int((whole & ((1u << (k + 12)) - 1u)) << 4) + moved;
		int past = up >> (k + 16);
		int t = (up - (past << (k + 16))) >> k;
		uint r = chance(((steps >> (k + 4)) + uint(past)) & 0xFFFFFu, 77u, job.seed);
		int from = 32768 - 9830 + (int(r & 255u) - 128) * 161;
		int rise = (clamp(t - from, 0, 19661) * 13653) >> 13;
		rise = ((((rise * rise) >> 15) * (98304 - 2 * rise)) >> 15) * 2;
		int loose = min((bench * 2 * int((r >> 8) & 255u)) >> 8, 3891);
		layered += (((((rise - t) * loose) >> 12) * (n == 0 ? 4096 - part : part)) >> 12) * (1 << k);
	}
	high = clamp(high + ((moved + layered + 8) >> 4), -MOST_HIGH, MOST_HIGH);
	return ivec2(high, packed_up(shown >> 1, large));
}

void main() {
	ivec2 n = ivec2(gl_GlobalInvocationID.xy);
	if (any(greaterThanEqual(n, job.wide))) {
		return;
	}
	uvec2 at = job.low + uvec2(n);
	if (job.what == GROW || job.what == SEED) {
		ivec2 its;
		if (job.what == GROW) {
			its = point(at);
		} else {
			uvec2 its_slot = at & uvec2(job.other_wide - 1);
			its = seeds[its_slot.y * uint(job.other_wide.x) + its_slot.x];
		}
		ivec3 slot = slot(at, job.layer);
		imageStore(ground, slot, vec4(float(its.x)));
		imageStore(lines, slot, vec4(float(its.y)));
		return;
	}
	ivec2 cells = imageSize(own_tops).xy;
	ivec3 cell = ivec3(ivec2(at & uvec2(cells - 1)), job.layer);
	if (job.what == OWN_TOPS) {
		// (its far edges' points too)
		float top = NONE;
		for (int y = 0; y <= STEPS_A_CELL; y++) {
			for (int x = 0; x <= STEPS_A_CELL; x++) {
				top = max(top, imageLoad(ground, slot(at * uint(STEPS_A_CELL) + uvec2(x, y), job.layer)).r);
			}
		}
		imageStore(own_tops, cell, vec4(top));
		return;
	}
	float top = imageLoad(own_tops, cell).r;
	for (int i = 0; i < 4 && job.other >= 0; i++) {
		uvec2 finer = 2u * at + uvec2(i & 1, i >> 1);
		if (all(lessThan((finer - job.other_low) & 0x1FFFFFFFu, uvec2(job.other_wide)))) {
			float its = imageLoad(all_tops, ivec3(ivec2(finer & uvec2(cells - 1)), job.other)).r;
			top = max(top, 0.5 * (its + float(job.more * ONE)));
		}
	}
	imageStore(all_tops, cell, vec4(top));
}
