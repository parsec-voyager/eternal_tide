// The Earth's air over a shape the Earth is wrapped onto (Globe::Shape, crates/earth/src/shape.rs): air.gdshaderinc's two
// layers, following the shape. A place there is `scale` times its size on Earth, and its air with it: as many times
// thicker, as many times further to see through. So the ground near by looks as it does on Earth wherever it is, and from
// far off the air is the thicker where the ground's blown up (even_air 1: the same air everywhere instead, the Earth's).
//
// There's no planet's center to tell a height from along a ray to the camera, so the height is a parabola in how far
// along the ray it is from the ground: it starts at the ground's own height, sets off by how steeply the ray leaves
// the ground (the way up there), and curves away as it does over a ball of ROUND meters. Near the camera its slope is
// instead the one that ends at the camera's own height, which is exact there. The air along it is summed by
// Gauss-Legendre's three points over the part that has any (HEIGHTS scale heights up, or the whole way), within half a
// percent of the whole.
//
// On a shape one part can be seen over another, from under the air of its own: far off, the air at the camera's end
// counts too, summed the same way from the camera up along the ray (nothing from over the air). Near by it's in the
// parabola already.
//
// In a shape that's inside out (INSIDE_OUT, earth.rs's tile_shader()) the ground curves up round the camera: a ray between
// two places of it climbs through the air and comes down through it again, so the parabola bends the other way. There's
// no horizon: the more level a ray sets off, the nearer the ground it ends at. Each end's air is summed along its own half
// of the ray, at any distance. Held against the sum along the ray itself in a hollow Earth, from 1 m to 6,000 km up and as
// far as its other side: within 1% of it but where the ray only just leaves the air (4%, all of it blue there), and no
// color off by more than 0.6% of the whole.
#include "res://air.gdshaderinc"
#include "res://tiny.gdshaderinc"

uniform float even_air = 0.0;

const float HEIGHTS = 5.0;
// Meters: about the shapes' own size (their area is the Earth's)
const float ROUND = 6.371e6;
// Which way the height along a ray bends: up from the ground as it curves away, or down to it
#ifdef INSIDE_OUT
const float BOW = -1.0;
#else
const float BOW = 1.0;
#endif

// The air's thickness (scale heights' worth: drawn units of the ground's air) from the ground, h0 high, along a ray that
// climbs by `slope` and curves by `bend`, for `far`, in a layer of scale height H
float er_shape_layer(float h0, float slope, float bend, float far, float H) {
	float er_whole = min(far, 2.0 * HEIGHTS * H / max(slope + sqrt(max(slope * slope + 4.0 * HEIGHTS * bend * H, 0.0)), TINY));
	vec3 er_t = er_whole * vec3(0.1127017, 0.5, 0.8872983);
	vec3 er_h = max(vec3(h0) + er_t * (slope + bend * er_t), vec3(0.0));
	return er_whole * dot(exp(-er_h / H), vec3(0.2777778, 0.4444444, 0.2777778));
}

// How far a ray that climbs by `slope` from the ground goes through the air there, against one straight up: 1 / this. The
// air's own top bends away from the ray's straight line by `curve`: what keeps a level ray's way out finite.
float er_air_slant(vec2 slope) {
	float er_climb = max(slope.x, 0.0);
	return er_climb + sqrt(er_climb * er_climb + slope.y);
}

// The air to a point as a triangle's corners have it: er_air_on_shape()
struct ErAirTo {
	vec3 level;
	vec3 slanted;
	vec2 slope;
};

// For a vertex shader: the air's thickness (each channel's) to view-space point at, on ground whose way up is `up` (the
// view's axes), h high there (drawn units of the Earth's own), the ground's scale there `scale` (times its size on
// Earth), `unit` drawn units a meter, and the world's turn into the view's axes. In two parts and the ray's slope, each as
// good as straight between a triangle's corners, for er_air_through() to put together in a pixel: `level`, and what's the
// more the more level the ray leaves the ground, `slanted`. The thickness itself isn't straight there: beside a sharp edge
// up turns within one triangle.
ErAirTo er_air_on_shape(vec3 at, vec3 up, float h, float scale, float unit, mat4 view) {
	ErAirTo er_to;
	er_to.level = vec3(0.0);
	er_to.slanted = vec3(0.0);
	er_to.slope = vec2(1.0, 0.0);
	if (er_air.w < 0.5) {
		return er_to;
	}
	// How many times its size on Earth the air is here; and everything from here on in that air's own units
	float er_size = mix(max(scale, TINY), 1.0, even_air);
	float er_far = length(at);
	float er_d = er_far / er_size;
	float er_top = er_air.x / er_size;
	float er_error = er_air.z * er_d;
	float er_ball = ROUND * unit / er_size;
	er_to.slope.x = -dot(up, at) / max(er_far, TINY);
	float er_climb = max(er_to.slope.x, 0.0);
	float er_bend = BOW * 0.5 * (1.0 - er_climb * er_climb) / er_ball;
	float er_off = smoothstep(0.02, 0.2, er_d / er_ball);
	// The camera's end: how many times its size the air is there (er_air.w: 1 more), how steeply the ray climbs from it
	float er_size_at = max(er_air.w - 1.0, TINY);
	float er_climb_at = dot((view * vec4(er_air_up, 0.0)).xyz, at) / max(er_far, TINY);
	float er_bend_at = BOW * 0.5 * (1.0 - er_climb_at * er_climb_at) * er_size_at / (ROUND * unit);
	er_to.slope.y = 4.0 * HEIGHTS * er_air_clear.w * 0.5 / er_ball;
	vec3 er_depth = vec3(0.0);
	for (int i = 0; i < 2; i++) {
		vec4 er_layer = i == 0 ? er_air_haze : er_air_clear;
		float er_trust = er_error / er_layer.w;
		float er_h = max(h * scale / er_size, 0.0) / (1.0 + er_trust * er_trust);
		float er_slope = mix((max(er_top, 0.0) - er_h) / max(er_d, TINY) - er_bend * er_d, er_climb, er_off);
#ifdef INSIDE_OUT
		er_depth += er_layer.rgb * er_shape_layer(er_h, er_slope, er_bend, 0.5 * er_d, er_layer.w);
		float er_d_at = er_far / er_size_at;
		float er_h_at = max(er_air.x, 0.0) / er_size_at;
		float er_slope_at = mix((er_h * er_size / er_size_at - er_h_at) / max(er_d_at, TINY) - er_bend_at * er_d_at,
				max(er_climb_at, 0.0), er_off);
		er_to.level += er_layer.rgb * er_shape_layer(er_h_at, er_slope_at, er_bend_at, 0.5 * er_d_at, er_layer.w);
#else
		er_depth += er_layer.rgb * er_shape_layer(er_h, er_slope, er_bend, er_d, er_layer.w);
		if (er_off > 0.0) {
			er_to.level += er_off * er_layer.rgb * er_shape_layer(max(er_air.x, 0.0) / er_size_at, max(er_climb_at, 0.0),
					er_bend_at, er_far / er_size_at, er_layer.w);
		}
#endif
	}
	er_to.level += (1.0 - er_off) * er_depth;
	er_to.slanted = er_off * er_air_slant(er_to.slope) * er_depth;
	return er_to;
}

// color (linear) seen through that air
vec3 er_air_through(vec3 color, vec3 level, vec3 slanted, vec2 slope) {
	vec3 er_left = exp(-(level + slanted / max(er_air_slant(slope), TINY)));
	return color * er_left + er_air_color * (1.0 - er_left);
}
