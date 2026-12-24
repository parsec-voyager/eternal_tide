// The Mandelbulb, power 8 (the engine's march::bulb, whose View this draws; its sources are there): a point's orbit is
// followed as its offset from the camera's, whose own is worked out exactly, so the offset keeps its digits however far
// down the dive is; the steps over which the offset only turns and stretches are in its ball's start.
#include "res://march_head.gdshaderinc"

// The engine's: an orbit further out than this has left; the bulb is within WITHIN of its middle; how much further than
// the distance's estimate a line may go, and a ray than that (LONGER times for each of the orbit's steps after the
// first, the most a unit was stretched over what it was along the orbit to the power of UNEVEN, no more than
// MOST_LONGER); how many times as far as it's clear a ray steps; the share of a pixel it takes for one; the steps past
// the camera's own orbit
const float BAILOUT = 2.0;
const float WITHIN = 1.25;
const float LENGTHEN = 1.4;
const float LONGER = 1.07;
const float UNEVEN = 0.3;
const float MOST_LONGER = 2.0;
const float RELAX = 1.3;
const float NEARER = 0.9;
const int MOST_AFTER = 12;
// The camera's orbit, four a step: (z, rho), (q^2, q^4), (u, u^2), (u^4, u^8), q = z + i rho, u = (x + i y) / rho
uniform vec4 orbit[256];
uniform int orbit_length = 1;
// The camera's place in the fractal and how big the drawn world's unit is there; and whether the orbit's first step is
// among them (a point far outside is told by the ball the bulb is in)
uniform vec3 at_camera;
uniform float unit = 1.0;
uniform bool from_first = false;
// Where a ball's points may start by a curve, nine a ball: what x, y, z, xx, yy, zz, xy, xz and yz each move a point's
// offset from the orbit by; and in their fourth numbers the step it's at, how far a unit has been stretched by then at
// most and along the orbit alone, and the steps since the ball's start
uniform vec4 curves[72];
// A ball's four numbers: the step it starts at, how far a unit has been stretched by then, what the steps before it add
// to the color. A step adds a color of the palette's four where the orbit is near its axis, the height over the distance
// from the middle past CAPS, and nothing all round: a step told from nearer by colors its own small spots, and the rest
// stays the color it was.
const vec2 CAPS = vec2(0.80, 0.88);

vec2 times(vec2 a, vec2 b) {
	return vec2(a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x);
}

vec2 square(vec2 a) {
	return vec2((a.x + a.y) * (a.x - a.y), 2.0 * a.x * a.y);
}

// How much a step stretches at most, and along the orbit, by r^2, the distance from the pole and q^8's second part
vec2 stretch(float r2, float rho, float out_) {
	float r7 = r2 * r2 * r2 * sqrt(r2);
	return 8.0 * vec2(max(r7, rho > 0.0 ? abs(out_) / rho : 8.0 * r7), r7);
}

// The 8th power of a point
vec3 power(vec3 z, out float rho, out float out_) {
	rho = length(z.xy);
	vec2 u = rho > 0.0 ? z.xy / rho : vec2(1.0, 0.0);
	vec2 q8 = square(square(square(vec2(z.z, rho))));
	vec2 u8 = square(square(square(u)));
	out_ = q8.y;
	return vec3(u8 * q8.y, q8.x);
}

// How the 8th power of the point d from the camera's orbit at step i differs from the orbit's own, nothing big taken from
// anything big
vec3 apart(int i, vec3 d, out float rho, out float out_) {
	vec4 z = orbit[4 * i];
	vec4 qs = orbit[4 * i + 1];
	vec4 us = orbit[4 * i + 2];
	vec4 u48 = orbit[4 * i + 3];
	rho = length(z.xy + d.xy);
	float both = max(rho + z.w, TINY);
	float further = dot(2.0 * z.xy + d.xy, d.xy) / both;
	vec2 q = vec2(d.z, further);
	q = times(q, 2.0 * z.zw + q);
	q = times(q, 2.0 * qs.xy + q);
	q = times(q, 2.0 * qs.zw + q);
	vec2 u = (d.xy - us.xy * further) / max(rho, TINY);
	u = times(u, 2.0 * us.xy + u);
	u = times(u, 2.0 * us.zw + u);
	u = times(u, 2.0 * u48.xy + u);
	out_ = 2.0 * qs.z * qs.w + q.y;
	return vec3(u * out_ + u48.zw * q.y, q.x);
}

vec3 turned(int k, vec3 p) {
	return vec3(dot(rows[3 * k].xyz, p), dot(rows[3 * k + 1].xyz, p), dot(rows[3 * k + 2].xyz, p));
}

vec3 curved(int k, vec3 p) {
	vec3 along_x = curves[k].xyz + p.x * curves[k + 3].xyz + p.y * curves[k + 6].xyz;
	vec3 along_y = curves[k + 1].xyz + p.y * curves[k + 4].xyz + p.z * curves[k + 8].xyz;
	vec3 along_z = curves[k + 2].xyz + p.z * curves[k + 5].xyz + p.x * curves[k + 7].xyz;
	return p.x * along_x + p.y * along_y + p.z * along_z;
}

// How far a ray may go by an orbit that has left: r^2 and how far it stretched a unit there, and its steps
float left(float r2, vec2 stretched, int steps) {
	float longer = pow(LONGER, float(steps - 1)) * pow(stretched.x / stretched.y, UNEVEN);
	longer = steps > 0 ? min(longer, MOST_LONGER) : 1.0;
	return LENGTHEN * longer * 0.25 * log(r2) * sqrt(r2) / stretched.x;
}

float step_from(vec3 p, float fine) {
	int k = 9 * shell_at(p);
	int i = int(curves[k].w);
	int first = i - int(curves[k + 3].w);
	vec2 stretched = vec2(curves[k + 1].w, curves[k + 2].w);
	vec3 d = curved(k, p);
	vec3 own = unit * p;
	vec3 z = vec3(0.0);
	float r2;
	float rho;
	float out_;
	while (true) {
		z = orbit[4 * i].xyz + d;
		r2 = dot(z, z);
		if (r2 > BAILOUT * BAILOUT) {
			return from_first && i == 0 ? (sqrt(r2) - WITHIN) / unit : left(r2, stretched, i - first);
		}
		if (stretched.x * fine > 1.0) {
			return 0.0;
		}
		if (i + 1 >= orbit_length) {
			break;
		}
		d = apart(i, d, rho, out_) + own;
		stretched = stretched * stretch(r2, rho, out_) + unit;
		i++;
	}
	for (int after = 0; after < MOST_AFTER; after++) {
		z = power(z, rho, out_) + at_camera + own;
		stretched = stretched * stretch(r2, rho, out_) + unit;
		r2 = dot(z, z);
		if (r2 > BAILOUT * BAILOUT) {
			return left(r2, stretched, i - first + after + 1);
		}
		if (stretched.x * fine > 1.0) {
			return 0.0;
		}
	}
	return 0.0;
}

// The power's derivative at z, on each of turn's columns
void turn_along(vec3 z, inout mat3 turn) {
	float rho = length(z.xy);
	vec2 u = rho > 0.0 ? z.xy / rho : vec2(1.0, 0.0);
	vec2 q = vec2(z.z, rho);
	vec2 q2 = square(q);
	vec2 q4 = square(q2);
	vec2 q7 = times(times(q4, q2), q);
	float out_ = square(q4).y;
	vec2 u2 = square(u);
	vec2 u4 = square(u2);
	vec2 u7 = times(times(u4, u2), u);
	vec2 u8 = square(u4);
	for (int c = 0; c < 3; c++) {
		vec3 d = turn[c];
		float further = dot(u, d.xy);
		vec2 dq = 8.0 * times(q7, vec2(d.z, further));
		vec2 du = 8.0 * times(u7, (d.xy - u * further) / max(rho, TINY));
		turn[c] = vec3(du * out_ + u8 * dq.y, dq.x);
	}
}

vec3 surface(vec3 p, float pixel, out vec3 normal) {
	int k = shell_at(p);
	int i = int(shells[k].x);
	float tone = shells[k].z;
	mat3 turn = transpose(mat3(rows[3 * k].xyz, rows[3 * k + 1].xyz, rows[3 * k + 2].xyz));
	vec3 d = turned(k, p);
	vec3 own = unit * p;
	float rho;
	float out_;
	vec3 z = orbit[4 * i].xyz + d;
	float grown = 0.0;
	for (int step_ = 0; step_ < 64 + MOST_AFTER; step_++) {
		// (a step's tone fades out as a pixel comes to cover a share of its round)
		grown = sqrt(max(dot(turn[0], turn[0]), max(dot(turn[1], turn[1]), dot(turn[2], turn[2]))));
		float r = length(z);
		tone += (1.0 - smoothstep(0.05, 0.5, grown * pixel)) * smoothstep(CAPS.x, CAPS.y, abs(z.z) / max(r, TINY));
		if (r > BAILOUT || grown * pixel > 1.0) {
			break;
		}
		turn_along(z, turn);
		turn[0].x += unit;
		turn[1].y += unit;
		turn[2].z += unit;
		if (i + 1 < orbit_length) {
			d = apart(i, d, rho, out_) + own;
			i++;
			z = orbit[4 * i].xyz + d;
		} else {
			z = power(z, rho, out_) + at_camera + own;
		}
	}
	normal = normalize(z * turn);
	return palette_at(0.25 * tone);
}
