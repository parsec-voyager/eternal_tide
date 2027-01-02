// A land (the engine's march::land): ground under an open sky, in squares of points about the drone, each level's twice as
// fine as the last one's and half as wide, the sea around it. The graphics chip has worked them out into these pictures
// (crates/godot/src/march_land.rs and land.glsl, whose docs say how it's the ground the flight is measured by).
//
// A ray goes from cell to cell of a level's points, over those whose highest point it passes, the further off the coarser
// (as on a pyramid of highest points: J. Dummer, "Cone Step Mapping"; A. Tevs and others, "Maximum Mipmaps for Fast,
// Accurate, and Scalable Dynamic Height Field Rendering", 2008), and where it may meet the ground from square to square
// of them, each two triangles. Its color and light are then told at the pixel, the next levels' gullies in it, down to
// those a pixel or two wide: so the next level, when it comes, moves nothing by more than a part of a pixel.
#define OWN_RAY
#define OWN_LIGHT
#include "res://march_head.gdshaderinc"

const float NEARER = 0.0;
const int MOST_RINGS = 16;
const int LAND_STEPS = 320;
// Points a side of a cell, and the coarsest cells a ray goes by: so many levels over the one it's in
const float CELL = 8.0;
const int LIFTS = 4;
// A place on a line between two squares is in the one the ray goes into: so much of a step further on
const float ON = 1.0 / 256.0;
// Heights are kept in so much of a step
const float ONE = 256.0;

// A layer a level, at a point's place modulo their size: its height over the level's base, and how near a valley's line or a
// ridge's it is with how steep the land is at large; and the highest point of each cell, the finer levels' too
uniform highp sampler2DArray ground : filter_nearest, repeat_enable;
uniform highp sampler2DArray lines : filter_nearest, repeat_enable;
uniform highp sampler2DArray tops : filter_nearest, repeat_enable;
// The levels there are to go by, the finest first
uniform int rings = 0;
// Where the drone's camera is in each's steps: past a whole step across, and over its base; and a view unit in steps
uniform highp vec4 ring_eye[16];
// That whole step's place and the whole steps over the sea (their last 32 bits), and the layer
uniform highp ivec4 ring_whole[16];
// What of it is there (from the drone's camera, view units: low x, y, high x, y), whole cells
uniform highp vec4 ring_held[16];
// Which level it is
uniform int ring_level[16];
// The drone's camera over the sea: view units, the island's own steps, and a view unit in those
uniform highp vec3 over_sea;
uniform int land_seed;
// The gullies' side slope for a land's of 1
uniform float cut = 0.35;

uint mixed(uint h) {
	h ^= h >> 16u;
	h *= 0x85EBCA6Bu;
	h ^= h >> 13u;
	h *= 0xC2B2AE35u;
	return h ^ (h >> 16u);
}

// (land.glsl's)
uint chance(uint x, uint y, uint seed) {
	uint b = y * 0x85EBCA77u;
	return mixed(((x * 0x9E3779B1u) ^ ((b << 13u) | (b >> 19u))) + seed);
}

bool is_held(int ring, vec2 p) {
	vec4 held = ring_held[ring];
	return p.x >= held.x && p.y >= held.y && p.x < held.z && p.y < held.w;
}

// Whether it has the four cells about a place too
bool is_well_held(int ring, vec2 p) {
	float aside = 0.5 * CELL / ring_eye[ring].w;
	return is_held(ring, p - aside) && is_held(ring, p + aside);
}

// The finest level worth going by where a pixel is so wide (view units): its steps no less than half of that
int ring_for(float wide) {
	return rings > 0 ? clamp(int(log2(max(wide * ring_eye[0].w, 1.0e-6) * 0.5) + 1.0), 0, rings - 1) : 0;
}

// The finest of them that has a place, looked for from one on (rings: none has)
int ring_at(int ring, vec2 p) {
	while (ring < rings && !is_held(ring, p)) {
		ring++;
	}
	return ring;
}

// A square's four corners (steps over the base): at its place, one across, one up, both
vec4 corners(int ring, ivec2 square) {
	ivec4 whole = ring_whole[ring];
	float size = float(textureSize(ground, 0).x);
	vec2 at = (vec2((whole.xy + square) & ivec2(textureSize(ground, 0).x - 1)) + 1.0) / size;
	return textureGather(ground, vec3(at, float(whole.w))).wzxy / ONE;
}

// A cell's highest point and its place: from the camera's whole step on, in steps
float top_at(int ring, vec2 q, out vec2 corner) {
	ivec4 whole = ring_whole[ring];
	ivec2 cell = (whole.xy >> ivec2(3)) + ivec2(floor((q + vec2(whole.xy & ivec2(7))) / CELL));
	corner = vec2((cell - (whole.xy >> ivec2(3))) * 8 - (whole.xy & ivec2(7)));
	return texelFetch(tops, ivec3(cell & ivec2(textureSize(tops, 0).x - 1), whole.w), 0).r / ONE;
}

// How far along a ray the sea is (past reach: it's not met)
float sea_at(vec3 from, vec3 along) {
	float over = over_sea.x + from.z;
	return along.z < 0.0 ? max(over, 0.0) / -along.z : 2.0 * reach;
}

// How much of a square a ray goes through between two places before it meets a flat part of the ground, over it by so much
// at the first and at the second (past 1: it doesn't)
float met_between(float before, float after) {
	return after > 0.0 ? 2.0 : before <= 0.0 ? 0.0 : before / (before - after);
}

float met_at(vec3 from, vec3 along, float pixel, float start, out int steps) {
	float last = min(sea_at(from, along), reach);
	float far = start;
	// (none of these is ever divided by 0)
	vec2 way = vec2(along.x < 0.0 ? -1.0 : 1.0, along.y < 0.0 ? -1.0 : 1.0);
	vec2 apiece = 1.0 / max(abs(along.xy), vec2(1.0e-7));
	int lift = start > 0.0 ? 1 : LIFTS;
	steps = 0;
	for (; steps < LAND_STEPS; steps++) {
		if (far >= last) {
			return last;
		}
		vec3 p = from + far * along;
		int ring = ring_for(pixel * far);
		// (each by its own ON, as its cell is found: by another's a place right at its edge was told from the cell past it)
		while (ring < rings && !is_held(ring, p.xy + way * ON / ring_eye[ring].w)) {
			ring++;
		}
		if (ring == rings) {
			// Off the land there is: on to where it starts, if the ray goes there
			if (rings == 0) {
				return last;
			}
			vec4 held = ring_held[rings - 1];
			vec2 enter = (mix(held.zw, held.xy, step(0.0, way)) - p.xy) * way * apiece;
			vec2 leave = (mix(held.xy, held.zw, step(0.0, way)) - p.xy) * way * apiece;
			float to = max(max(enter.x, enter.y), 0.0);
			if (to >= min(leave.x, leave.y)) {
				return last;
			}
			far += to + ON / ring_eye[rings - 1].w;
			continue;
		}
		int by = min(ring + lift, rings - 1);
		vec4 eye = ring_eye[by];
		vec2 q = eye.xy + p.xy * eye.w;
		float z = eye.z + p.z * eye.w;
		float fall = along.z * eye.w;
		vec2 corner;
		float top = top_at(by, q + way * ON, corner);
		vec2 left = (mix(q - corner, corner + CELL - q, step(0.0, way))) * apiece / eye.w;
		float on_to = max(min(left.x, left.y), 0.0);
		if (min(z, z + on_to * fall) > top) {
			// Over all of the cell
			far += on_to;
			lift = min(lift + 1, LIFTS);
			continue;
		}
		float until = far + on_to;
		if (z > top) {
			far += (z - top) / -fall;
		}
		if (by > ring) {
			lift = by - ring - 1;
			continue;
		}
		// From square to square through the cell
		for (; steps < LAND_STEPS; steps++) {
			p = from + far * along;
			q = eye.xy + p.xy * eye.w;
			z = eye.z + p.z * eye.w;
			vec2 square = clamp(floor(q + way * ON), corner, corner + CELL - 1.0);
			vec2 in_it = clamp(q - square, 0.0, 1.0);
			left = mix(in_it, 1.0 - in_it, step(0.0, way)) * apiece / eye.w;
			on_to = min(left.x, left.y);
			vec4 high = corners(by, ivec2(square));
			vec2 after = clamp(in_it + on_to * eye.w * along.xy, 0.0, 1.0);
			float z_after = z + on_to * fall;
			if (min(z, z_after) <= max(max(high.x, high.y), max(high.z, high.w))) {
				// (two triangles: one by the corner at its place, and one by that across from it)
				vec2 sums = vec2(in_it.x + in_it.y, after.x + after.y);
				vec3 low = vec3(high.y - high.x, high.z - high.x, high.x);
				vec3 far_off = vec3(high.w - high.z, high.w - high.y, high.y + high.z - high.w);
				bool from_low = sums.x < 1.0 || (sums.x == 1.0 && sums.y < 1.0);
				vec3 first = from_low ? low : far_off;
				vec3 second = from_low ? far_off : low;
				bool both = (sums.x < 1.0) != (sums.y < 1.0) && sums.x != sums.y;
				float half_way = both ? clamp((1.0 - sums.x) / (sums.y - sums.x), 0.0, 1.0) : 1.0;
				vec2 between = mix(in_it, after, half_way);
				float z_between = mix(z, z_after, half_way);
				float over = z - dot(first, vec3(in_it, 1.0));
				float over_between = z_between - dot(first, vec3(between, 1.0));
				float met = half_way * met_between(over, over_between);
				if (met > 1.0 && both) {
					met = half_way + (1.0 - half_way) * met_between(over_between, z_after - dot(second, vec3(after, 1.0)));
				}
				if (met <= 1.0) {
					return min(far + met * on_to, last);
				}
			}
			far += on_to;
			if (far >= until - 0.5 * ON / eye.w || far >= last) {
				break;
			}
		}
		lift = 1;
	}
	return min(far, last);
}

// How far from a place the ground is clear of every ray whose way is within wide of along's (both a unit long)
float cleared(vec3 from, vec3 along, float wide) {
	// (the sea's met no sooner than by the steepest of them)
	float last = min(sea_at(from, vec3(along.xy, along.z - wide)), reach);
	float far = 0.0;
	float flat_way = max(length(along.xy), 1.0e-6);
	int lift = LIFTS;
	for (int steps = 0; steps < LAND_STEPS / 2; steps++) {
		if (far >= last) {
			return last;
		}
		vec3 p = from + far * along;
		float around = wide * far;
		// (a cell's half is as far as the four about a place are sure to go)
		int ring = ring_at(ring_for(around), p.xy);
		if (ring == rings) {
			// (off the land: what there is starts further on, or there's none)
			if (rings == 0) {
				return last;
			}
			vec4 held = ring_held[rings - 1];
			vec2 off = max(max(held.xy - p.xy, p.xy - held.zw), 0.0);
			float clear = max(off.x, off.y) - around;
			if (clear <= 0.25 * around || clear <= 0.0) {
				return far;
			}
			far += clear;
			continue;
		}
		int by = min(ring + lift, rings - 1);
		// (at the edge of what a level has, the cells past it are another place's)
		while (by < rings - 1 && !is_well_held(by, p.xy)) {
			by++;
		}
		vec4 eye = ring_eye[by];
		vec2 q = eye.xy + p.xy * eye.w;
		float free = 0.5 * CELL - around * eye.w;
		float gained = 0.0;
		if (free > 0.0) {
			ivec4 whole = ring_whole[by];
			vec2 cells = (q + vec2(whole.xy & ivec2(7))) / CELL - 0.5;
			ivec2 cell = (whole.xy >> ivec2(3)) + ivec2(floor(cells));
			float size = float(textureSize(tops, 0).x);
			vec2 at = (vec2(cell & ivec2(textureSize(tops, 0).x - 1)) + 1.0) / size;
			vec4 four = textureGather(tops, vec3(at, float(whole.w))) / ONE;
			float top = max(max(four.x, four.y), max(four.z, four.w));
			float over = eye.z + (p.z - around) * eye.w - top;
			// (so far that neither its side nor its floor comes to the ground's highest)
			float fall = max(-along.z + wide, 1.0e-6);
			gained = over > 0.0 ? min(free / (flat_way + wide), over / fall) / eye.w : 0.0;
		}
		if (gained > 0.25 * around && gained > 0.0) {
			far += gained;
			lift = min(lift + 1, LIFTS);
		} else if (free > 0.0 && by > ring && by == ring + lift) {
			lift--;
		} else {
			return far + gained;
		}
	}
	return far;
}

// A cubic's four shares for a place between its two middle points, and how fast they change (Catmull and Rom's)
vec4 shares(float t) {
	return vec4(((2.0 - t) * t - 1.0) * t, (3.0 * t - 5.0) * t * t + 2.0, ((4.0 - 3.0 * t) * t + 1.0) * t, (t - 1.0) * t * t) * 0.5;
}

vec4 slopes(float t) {
	return vec4((4.0 - 3.0 * t) * t - 1.0, (9.0 * t - 10.0) * t, (8.0 - 9.0 * t) * t + 1.0, (3.0 * t - 2.0) * t) * 0.5;
}

// Gullies are told whole where a pixel is so many of their level's steps, and not at all where it's as many as the other (a
// wave of them is 7)
const vec2 FROM_PIXELS = vec2(7.0 / 6.0, 7.0 / 3.0);

// How many steps of a way in the map a pixel covers on a surface that it meets at a slant, one being so many steps wide
float covered(vec3 way, vec3 along, vec3 normal, float wide) {
	float facing = min(dot(along, normal), -0.05);
	return wide * length(way - normal * dot(along, way) / facing);
}

// The next level's gullies at a place of it (whole steps, and past them), as land.glsl's point() has them: the land's slope
// with theirs, and how near a line it is now (-1 in a valley's, 1 on a ridge's). Across them a pixel covers so many of the
// level's steps: those no wider than two or three pixels aren't there yet
void add_gullies(uvec2 whole, vec2 past, uint seed, vec2 across, float pixel, inout vec2 slope, inout float line) {
	float share = 1.0 - smoothstep(FROM_PIXELS.x, FROM_PIXELS.y, pixel);
	if (share <= 0.0) {
		return;
	}
	float steep = length(slope);
	uvec2 cell = whole >> uvec2(3u);
	vec2 at = (vec2(whole & uvec2(7u)) + past) / 8.0;
	vec2 waves = vec2(0.0);
	float all = 1.0e-6;
	for (int j = -2; j <= 2; j++) {
		for (int i = -2; i <= 2; i++) {
			uvec2 c = (cell + uvec2(ivec2(i, j))) & uvec2(0x1FFFFFFFu);
			uint r = chance(c.x, c.y, seed);
			vec2 p = at - vec2(float(i), float(j)) - vec2(float(r & 255u), float((r >> 8u) & 255u)) / 256.0;
			float t = 1.0 - dot(p, p) / 2.25;
			if (t > 0.0) {
				float weight = t * t * t;
				weight *= weight;
				float turn = TAU * 8.0 / 7.0 * dot(p, across);
				waves += weight * vec2(cos(turn), sin(turn));
				all += weight;
			}
		}
	}
	float size = length(waves);
	float strong = min(2.0 * size / all, 1.0);
	float wave = 1.0 - abs(atan(waves.y, waves.x)) * 2.0 / PI;
	float near = max(2.0 * abs(line) - 1.0, 0.0);
	float free = smoothstep(0.0, 0.55, 1.0 - near);
	float shown = mix(sign(line) * near, wave * strong, free);
	float side = min(cut * sqrt(min(steep * steep, 256.0) + 0.25), 0.6);
	// (a side's slope turns over at its lines within a pixel)
	float facing = clamp(waves.y / max(size, 1.0e-6) / max(0.9 * pixel, 1.0e-3), -1.0, 1.0);
	slope -= share * side * strong * free * facing * across;
	line = mix(line, shown, share);
}

// The rock's layers at a height (whole steps, their last 32 bits, and past them) of a level, a pixel being so many of its
// steps high: their color, about 0, and how much they lean out. Layers of every thickness, each half as thick as the last;
// the thickest count least, those thinner than a pixel or two not at all
vec2 layers(uint whole, float past, float pixel, int level) {
	// (in sixteenths of a step)
	uint z = whole * 16u + uint(int(floor(past * 16.0)));
	float rest = fract(past * 16.0);
	float sixteenths = 16.0 * pixel;
	float first = clamp(log2(sixteenths) + 1.0, 0.0, 12.0);
	int bits = int(first);
	float color = 0.0;
	float lean = 0.0;
	float weight = 1.0;
	for (int j = 0; j < 16; j++) {
		uint id = z >> uint(bits);
		float t = (float(z & ((1u << uint(bits)) - 1u)) + rest) / float(1u << uint(bits));
		uint a = chance(id & 1023u, uint(level - bits), 4242u);
		uint b = chance((id + 1u) & 1023u, uint(level - bits), 4242u);
		float at = 0.35 + 0.5 * float(a & 255u) / 256.0;
		// (never sharper than a pixel)
		float blur = max(0.12, 0.6 * sixteenths / float(1u << uint(bits)));
		float off = (t - at) / blur;
		float s = smoothstep(-1.0, 1.0, off);
		float part = j == 0 ? 1.0 - fract(first) : 1.0;
		vec2 own = vec2(float((a >> 8u) & 255u), float((a >> 16u) & 255u)) / 256.0;
		vec2 next = vec2(float((b >> 8u) & 255u), float((b >> 16u) & 255u)) / 256.0;
		float count = float(j);
		color += part * (mix(own.x, next.x, s) - 0.5) * (0.25 + 0.85 * smoothstep(0.0, 6.0, count)) * (1.0 - smoothstep(8.0, 17.0, count));
		lean += weight * part * (next.y - own.y) * max(1.0 - off * off, 0.0) * 0.18 / blur;
		weight *= j > 0 ? 0.85 : 1.0;
		bits++;
	}
	return vec2(color, lean);
}

// Rock in layers, grass where it's gentle, snow up high
vec3 painted(float steep, float layer, float high) {
	float t = clamp(0.42 + 0.34 * layer, 0.0, 1.0);
	vec3 rock = t < 0.5 ? mix(vec3(0.26, 0.17, 0.12), vec3(0.50, 0.35, 0.24), 2.0 * t) : mix(vec3(0.50, 0.35, 0.24), vec3(0.74, 0.62, 0.47), 2.0 * t - 1.0);
	vec3 grass = mix(vec3(0.10, 0.17, 0.05), vec3(0.30, 0.34, 0.12), t);
	vec3 low = mix(grass, rock, smoothstep(0.85, 1.6, steep));
	float snow = smoothstep(15.0, 19.0, high + 2.0 * layer) * (1.0 - smoothstep(0.9, 1.7, steep));
	return mix(low, vec3(0.86, 0.90, 0.96), snow);
}

const vec3 WATER = vec3(0.05, 0.16, 0.24);

// The light a surface that faces a way (the map's axes) sends on: the sun's, the sky's, of which a valley sees less, and what
// the ground throws back
vec3 lit(vec3 color, vec3 normal, float hollow) {
	vec3 sun = length(er_sun_direction) > 0.0 ? normalize(to_map(er_sun_direction)) : normalize(vec3(0.55, -0.6, 0.55));
	vec3 light = max(dot(normal, sun), 0.0) * vec3(1.35, 1.17, 0.92) + (0.55 + 0.45 * normal.z) * hollow * vec3(0.25, 0.32, 0.45);
	light += 0.1 * (1.0 - normal.z) * vec3(1.0, 0.8, 0.6);
	vec3 all = color * light;
	return 1.25 * all / (1.0 + 0.25 * all);
}

vec3 surface(vec3 p, float pixel, out vec3 normal) {
	normal = vec3(0.0, 0.0, 1.0);
	int ring = ring_at(ring_for(pixel), p.xy);
	if (ring == rings) {
		return lit(WATER, normal, 1.0);
	}
	vec4 eye = ring_eye[ring];
	ivec4 whole = ring_whole[ring];
	vec2 q = eye.xy + p.xy * eye.w;
	vec2 square = floor(q);
	vec2 past = q - square;
	ivec2 at = ivec2(square);
	// The four by four points about it
	vec4 a = corners(ring, at + ivec2(-1, -1));
	vec4 b = corners(ring, at + ivec2(1, -1));
	vec4 c = corners(ring, at + ivec2(-1, 1));
	vec4 d = corners(ring, at + ivec2(1, 1));
	mat4 high = mat4(vec4(a.xy, b.xy), vec4(a.zw, b.zw), vec4(c.xy, d.xy), vec4(c.zw, d.zw));
	vec4 by_x = shares(past.x) * high;
	vec2 slope = vec2(dot(slopes(past.x) * high, shares(past.y)), dot(by_x, slopes(past.y)));
	if (dot(by_x, shares(past.y)) < eye.z - over_sea.x * eye.w) {
		return lit(WATER, normal, 1.0);
	}
	float size = float(textureSize(lines, 0).x);
	vec2 slot = (vec2((whole.xy + at) & ivec2(textureSize(lines, 0).x - 1)) + 1.0) / size;
	vec4 four = mod(textureGather(lines, vec3(slot, float(whole.w))), 4096.0) / 2048.0 - 1.0;
	float line = mix(mix(four.w, four.z, past.x), mix(four.x, four.y, past.x), past.y);
	float wide = pixel * eye.w;
	vec3 along = normalize(p);
	vec3 facing = normalize(vec3(-slope, 1.0));
	uvec2 from = uvec2(whole.xy);
	for (int k = 1; k <= 3; k++) {
		from = from * 2u;
		q *= 2.0;
		vec2 to = floor(q);
		vec2 across = normalize(vec2(-slope.y, slope.x) + vec2(1.0e-6, 0.0));
		float apart = covered(vec3(across, 0.0), along, facing, wide) * float(1 << k);
		uint seed = chance(uint(ring_level[ring] + k), 0x1A4Du, uint(land_seed));
		add_gullies(from + uvec2(ivec2(to)), q - to, seed, across, apart, slope, line);
	}
	float tall = covered(vec3(0.0, 0.0, 1.0), along, facing, wide);
	float steep = length(slope);
	float up = 1.0 / sqrt(1.0 + steep * steep);
	vec2 layer = layers(uint(whole.z), fract(eye.z) + p.z * eye.w, max(tall, 0.05 * wide), ring_level[ring]);
	normal = normalize(vec3(-slope, 1.0) * up + vec3(0.0, 0.0, layer.y * (1.0 - up)));
	return lit(painted(steep, layer.x, over_sea.y + p.z * over_sea.z), normal, 0.68 + 0.32 * (0.5 + 0.5 * line));
}
