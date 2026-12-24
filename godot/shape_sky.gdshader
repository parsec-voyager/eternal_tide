shader_type spatial;
render_mode unshaded, cull_disabled, depth_draw_never, fog_disabled, shadows_disabled;
// The sky round a shape the Earth is wrapped onto (Globe::Shape): earth_sky.gdshader's, whose planet is a ball, for any
// shape. On the same quad over the whole view, by the same rule: the air's color times 1 - e^(-K m), m the clear air's
// columns the view ray passes through. Here m is summed along the ray from the shape's field (ErEarth.dress_sky()): how
// far each place is from the shape, and the scale of the ground nearest it, which the air is as many times thicker by
// (even_air 1: the same everywhere). So the thin blue glow runs round the shape's own outline, wide where its ground is
// blown up.
//
// The ray's steps: no longer than most of the way to the shape or NEAR_STEP, whichever's more (between them the height's
// taken as even, and over a ball of the Earth's size it's off by 0.3 km then), and near the camera no longer than a share
// of how far they've come, so the air the camera's in is seen as finely as it changes. The field's voxels are 100 km: the
// camera's own height, known exactly, puts right what the field has there, for FIELD_TRUST km round it.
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
const int STEPS = 72;
const float NEAR_STEP = 120.0;
const float FIELD_TRUST = 200.0;

vec2 field_at(vec3 p) {
	return textureLod(field, (p - field_from) / field_size, 0.0).rg;
}

// The clear air's columns along a ray from p (km, the map's axes)
float air_mass(vec3 p, vec3 dir) {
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
	vec2 f = field_at(p + t * dir);
	bool among = t <= 0.0;
	float lift = among ? camera_height - f.r : 0.0;
	float grow = among ? log2(max(camera_scale, TINY)) - (1.0 - even_air) * f.g : 0.0;
	float m = 0.0;
	float height = f.r + lift;
	float size = exp2((1.0 - even_air) * f.g + grow) * air_height;
	float density = max(height, 0.0) / size;
	for (int i = 0; i < STEPS; i++) {
		float far = max(0.7 * abs(height), NEAR_STEP);
		if (among) {
			far = min(far, max(0.3 * t, 0.5 * abs(height) + 0.2 * size));
		}
		far = min(far, end - t + 1.0e-3);
		t += far;
		f = field_at(p + t * dir);
		float near = exp(-t / FIELD_TRUST);
		height = f.r + lift * near;
		float size_there = exp2((1.0 - even_air) * f.g + grow * near) * air_height;
		float there = max(height, 0.0) / size_there;
		float even = abs(there - density) > 1.0e-3 ? (exp(-density) - exp(-there)) / (there - density) : exp(-0.5 * (density + there));
		m += even * far * 2.0 / (size + size_there);
		density = there;
		size = size_there;
		if (m > 2.0 || t >= end) {
			break;
		}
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
	float m = air_mass(camera_at + vec3(eye.x, -eye.z, eye.y), d);
	float light = clamp((1.0 - exp(-SKY_K * m)) / (1.0 - exp(-SKY_K)), 0.0, 1.0);
	vec3 color = er_air_color * light;
	if (light < 0.999) {
		color += stars(d) * (1.0 - light);
	}
	ALBEDO = color;
	ALPHA = 1.0;
}
