// Caves in the walls of caves, a wave of space at every size (the engine's march::waves, whose View this draws; its
// sources are there): of each only the walls between its mazes of caves are kept, and the next's are cut into those. A
// ball has the caves far bigger than itself as one curved wall, and goes through the smaller ones size by size.
#include "res://march_head.gdshaderinc"

// The most sizes of cave there are (the engine's), and the most a wave comes to
const int MOST_SIZES = 24;
const float MOST = 1.4177;
// How many times as far as it's clear a ray steps, and the share of a pixel it takes for one
const float RELAX = 1.5;
const float NEARER = 1.0;
// A cave's walls have no color or light of their own while a quarter of its period is under so many pixels, all of it
// at 3 times that: finer, they'd only glitter (the sponge's)
const float SEEN = 1.5;
// How thick the walls are, what makes a wave's value a distance, how round the rims are, and how sure a distance is
// then
uniform vec4 wave;
// The sizes of cave, the biggest first: where the camera is in each (quarters of its period, and one more), and how
// many of those a unit here is
uniform vec4 phases[MOST_SIZES];
uniform int sizes = 0;
// Which of the palette's colors the first has (each has two, for its two mazes)
uniform int first_color = 0;
// Where the camera is from the middle of it all, in quarters of the biggest's period, and how far from there it goes
// (0: the first size here isn't the biggest)
uniform vec4 middle;
// A ball's rows: how its wall's distance changes with a point, and the distance at the camera; with the point's
// squares, and the first size of cave it goes through one by one; with xy, xz and yz. Its four numbers: its wall's
// color, as shares of the palette's

// A ball's own wall: how far over it a point is, and how that changes
float wall_at(int k, vec3 p, out vec3 slope) {
	vec3 by = rows[3 * k].xyz;
	vec3 squares = rows[3 * k + 1].xyz;
	vec3 mixed = rows[3 * k + 2].xyz;
	slope = by + 2.0 * squares * p + mixed.xxy * p.yxx + mixed.yzz * p.zzy;
	return rows[3 * k].w + dot(p, by + p * squares + vec3(p.y * mixed.x, p.z * mixed.z, p.x * mixed.y));
}

// The sine's stand-in, of numbers of quarter periods and one more
vec3 sines(vec3 at) {
	vec3 x = 1.0 - abs(mod(at, 4.0) - 2.0);
	return 0.5 * x * (3.0 - x * x);
}

// The greater of two, rounded where they're within soft of each other, and the second's share in it
float rounded(float a, float b, float soft, out float share) {
	share = clamp(0.5 + 0.5 * (b - a) / soft, 0.0, 1.0);
	float less = min(share, 1.0 - share);
	return max(a, b) + soft * less * less;
}

float step_from(vec3 p, float fine) {
	int k = shell_at(p);
	vec3 slope;
	float over = wall_at(k, p, slope);
	float most = (MOST - wave.x) * wave.y + wave.z;
	for (int i = int(rows[3 * k + 1].w); i < sizes; i++) {
		float scale = phases[i].w;
		float quarter = 1.0 / scale;
		if (i == 0 && middle.w > 0.0) {
			over = (length(middle.xyz + p * scale) - middle.w) * quarter;
		}
		if (quarter < fine || over > most * quarter) {
			break;
		}
		vec3 at = phases[i].xyz + p * scale;
		float own = (abs(dot(sines(at), sines(at + 1.0).yzx)) - wave.x) * wave.y * quarter;
		float share;
		over = rounded(over, own, wave.z * quarter, share);
	}
	return wave.w * over;
}

vec3 surface(vec3 p, float pixel, out vec3 normal) {
	int k = shell_at(p);
	float over = wall_at(k, p, normal);
	vec4 color = shells[k];
	float most = (MOST - wave.x) * wave.y + wave.z;
	for (int i = int(rows[3 * k + 1].w); i < sizes; i++) {
		float scale = phases[i].w;
		float quarter = 1.0 / scale;
		if (i == 0 && middle.w > 0.0) {
			vec3 from = middle.xyz + p * scale;
			over = (length(from) - middle.w) * quarter;
			normal = normalize(from);
			color = vec4(0.25);
		}
		if (quarter < FINE * pixel || over > most * quarter) {
			break;
		}
		vec3 at = phases[i].xyz + p * scale;
		vec3 x = 1.0 - abs(mod(at, 4.0) - 2.0);
		vec3 y = 1.0 - abs(mod(at + 1.0, 4.0) - 2.0);
		vec3 s = 0.5 * x * (3.0 - x * x);
		vec3 c = 0.5 * y * (3.0 - y * y);
		vec3 up = mix(vec3(-1.5), vec3(1.5), lessThan(mod(at, 4.0), vec3(2.0))) * (1.0 - x * x);
		vec3 on = mix(vec3(-1.5), vec3(1.5), lessThan(mod(at + 1.0, 4.0), vec3(2.0))) * (1.0 - y * y);
		float value = dot(s, c.yzx);
		vec3 slope = (up * c.yzx + s.zxy * on) * (value < 0.0 ? -wave.y : wave.y);
		float share;
		over = rounded(over, (abs(value) - wave.x) * wave.y * quarter, wave.z * quarter, share);
		share *= smoothstep(1.0, 3.0, quarter / (SEEN * pixel));
		normal = mix(normal, slope, share);
		vec4 its = vec4(0.0);
		its[(first_color + 2 * i + (value < 0.0 ? 1 : 0)) & 3] = 1.0;
		color = mix(color, its, share);
	}
	normal = normalize(normal);
	return (color.x * palette[0] + color.y * palette[1] + color.z * palette[2] + color.w * palette[3]).rgb;
}
