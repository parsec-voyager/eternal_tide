shader_type spatial;
render_mode unshaded, cull_disabled, depth_draw_never, fog_disabled, shadows_disabled;
// The sky round a shape the Earth is wrapped onto (Globe::Shape): earth_sky.gdshader's, whose planet is a ball, for any
// shape. On the same quad over the whole view, by the same rule: the air's color times 1 - e^(-K m), m the clear air's
// columns the view ray passes through. Here m is summed along the ray from the shape's field (ErEarth.dress_sky()): how
// far each place is from the shape, and the scale of the ground nearest it, which the air is as many times thicker by
// (even_air 1: the same everywhere). So the thin blue glow runs round the shape's own outline, wide where its ground is
// blown up.
//
// Made for the headset (5 to 6 fetches of the field a sky pixel on average, 13 in the worst of nine views, where the
// first way took 15 and 24): the air the camera's in is summed at once, along a parabola from its own height, known
// exactly, to the field's height NEAR_AIR off, by Gauss-Legendre's four points. From there by steps, as long as most of
// the way to the shape or NEAR_STEP, whichever's more: between them the height's taken as even, less how far the line
// bends below that (BEND). And no further than the light goes on rising: past one column it's the air's color whole.
// Held against the shape itself (its triangles, not the field) in seven views of the two monkeys, it's as near as the
// first way was: what's off is the field's own coarseness. (Longer steps for a ray leaving the shape save one fetch in
// six, but where the next step is too long and has to be taken back, or misses a little air, the glow gets a faint
// edge, on the ears.)
#include "res://air.gdshaderinc"
#include "res://tiny.gdshaderinc"
#include "res://stars.gdshaderinc"

// km from the shape (r) and the scale's base-2 logarithm (g); its corner and size (km, the map's axes)
uniform sampler3D field : filter_linear, repeat_disable;
uniform vec3 field_from;
uniform vec3 field_size;
uniform float air_height = 8.0;
uniform float even_air = 0.0;
// Where the camera is (km, the map's axes), its height, the ground's scale there, and drawn units a km, each frame
uniform vec3 camera_at;
uniform float camera_height = 0.0;
uniform float camera_scale = 1.0;
uniform float per_km = 1.0;
uniform float one_eye = 0.0;
uniform float from_view = 0.0;
uniform float from_screen = 0.0;

varying vec3 ray;

const float SKY_K = 4.0;
const int STEPS = 40;
const float NEAR_STEP = 120.0;
const float STEP_SHARE = 0.9;
// km
const float NEAR_AIR = 80.0;
// A parabola's mean depth under its chord, by how much its slope turns over it
const float BEND = 1.0 / 12.0;
const vec4 GAUSS_AT = vec4(0.0694318, 0.3300095, 0.6699905, 0.9305682);
const vec4 GAUSS = vec4(0.1739274, 0.3260726, 0.3260726, 0.1739274);

vec2 field_at(vec3 p) {
	return textureLod(field, (p - field_from) / field_size, 0.0).rg;
}

// The clear air's scale height there (km), from the field's scale
float size_of(float log_scale) {
	return exp2((1.0 - even_air) * log_scale) * air_height;
}

// The clear air's columns along a ray from p (km, the map's axes), which is `height` over the ground, `up` the way up
// there: one at most
float air_mass(vec3 p, vec3 dir, float height, vec3 up) {
	// Where it goes through the field's box
	vec3 way = mix(vec3(-1.0), vec3(1.0), greaterThanEqual(dir, vec3(0.0))) * max(abs(dir), vec3(1.0e-6));
	vec3 a = (field_from - p) / way;
	vec3 b = (field_from + field_size - p) / way;
	vec3 first = min(a, b);
	vec3 last = max(a, b);
	float t = max(max(first.x, max(first.y, first.z)), 0.0);
	float end = min(last.x, min(last.y, last.z));
	if (end <= t) {
		return 0.0;
	}
	float m = 0.0;
	float slope = -1.0;
	vec2 f;
	float size;
	if (t <= 0.0) {
		float size_here = max(mix(camera_scale, 1.0, even_air), TINY) * air_height;
		t = min(max(NEAR_AIR, STEP_SHARE * height), end);
		f = field_at(p + t * dir);
		size = size_of(f.g);
		float climb = dot(dir, up);
		float bend = (f.r - height - climb * t) / (t * t);
		// (only as far as it takes to climb six scale heights, if it does: what's past them is a 400th)
		float whole = min(t, 12.0 * size_here / max(climb + sqrt(climb * climb + 24.0 * max(bend, 0.0) * size_here), TINY));
		vec4 at = whole * GAUSS_AT;
		vec4 sizes = mix(vec4(size_here), vec4(size), at / t);
		m = whole * dot(exp(-max(height + at * (climb + bend * at), vec4(0.0)) / sizes) / sizes, GAUSS);
		slope = climb + 2.0 * bend * t;
	} else {
		f = field_at(p + t * dir);
		size = size_of(f.g);
	}
	float density = max(f.r, 0.0) / size;
	float left = exp(-density);
	for (int i = 0; i < STEPS && m < 1.0 && t < end; i++) {
		float before = f.r;
		float far = min(max(STEP_SHARE * abs(before), NEAR_STEP), end - t + 1.0e-3);
		t += far;
		f = field_at(p + t * dir);
		float size_there = size_of(f.g);
		float there = max(f.r, 0.0) / size_there;
		float left_there = exp(-there);
		float even = abs(there - density) > 1.0e-3 ? (left - left_there) / (there - density) : left;
		float columns = far * 2.0 / (size + size_there);
		float slope_there = (f.r - before) / far;
		m += even * columns * exp(min(BEND * max(slope_there - slope, 0.0) * columns, 3.0));
		density = there;
		left = left_there;
		size = size_there;
		slope = slope_there;
	}
	return m;
}

void vertex() {
	// (earth_sky.gdshader has why each is so)
	POSITION = vec4(VERTEX.xy, 1.0e-7, 1.0);
	vec4 corner = INV_PROJECTION_MATRIX * vec4(VERTEX.xy, 1.0, 1.0);
	ray = corner.xyz / corner.w - EYE_OFFSET;
}

void fragment() {
	vec4 near = INV_PROJECTION_MATRIX * vec4(SCREEN_UV * 2.0 - 1.0, 1.0, 1.0);
	vec3 dir = normalize((INV_VIEW_MATRIX * vec4(mix(ray, near.xyz / near.w - EYE_OFFSET, from_screen), 0.0)).xyz);
	vec3 eye = (1.0 - one_eye) * mix((INV_VIEW_MATRIX * vec4(EYE_OFFSET, 1.0)).xyz - er_air_at,
			(INV_VIEW_MATRIX * vec4(EYE_OFFSET, 0.0)).xyz, from_view) / max(per_km, TINY);
	// The map's axes (z up) from Godot's (y up)
	vec3 d = vec3(dir.x, -dir.z, dir.y);
	float m = air_mass(camera_at + vec3(eye.x, -eye.z, eye.y), d, camera_height + dot(er_air_up, eye),
			vec3(er_air_up.x, -er_air_up.z, er_air_up.y));
	float light = clamp((1.0 - exp(-SKY_K * m)) / (1.0 - exp(-SKY_K)), 0.0, 1.0);
	vec3 color = er_air_color * light;
	if (light < 0.999) {
		color += stars(d) * (1.0 - light);
	}
	ALBEDO = color;
	ALPHA = 1.0;
}
