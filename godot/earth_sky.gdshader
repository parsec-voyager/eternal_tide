shader_type spatial;
render_mode unshaded, cull_disabled, depth_draw_never, fog_disabled, shadows_disabled;
// The sky over the Earth (ErEarth: the add-on's space.py), from the ground up into space with stars. Drawn on a
// quad over the whole view at the far plane (main.gd's), not as Godot's sky: a sky shader isn't told which of a
// headset's eyes it draws for, and this sky is the planet's own shape, seen from where the eye is. High up the drone
// is the size of a continent and its eyes thousands of kilometers apart: worked out from one point for both, the
// planet's disc stood beside the tiles' globe, a different way for each eye. Here each eye's own height, distance
// from the center and way up are taken from the air's (worked out for the point between the eyes) by its offset. Its brightness
// along a view ray is how much clear air the ray passes through to space, counted in the sea-level zenith's columns (air
// mass, m): the sky is the air's color times 1 - e^(-K m), so on the ground, where every direction looks through at
// least a column of air, it's that color everywhere, and climbing out of the air, the zenith darkens first, through deep
// blue to black, while the horizon, looked at through hundreds of kilometers of air, stays bright: from space, a thin
// glowing limb around the planet. The stars come in as the sky goes dark, fixed to the Earth's axes.
//
// Air mass along a ray from height h (in scale heights, r = R + h from the center): looking up or level, e^-h Ch(x, mu),
// x = r / H, mu the cosine from straight up, Ch the Chapman function, sqrt(pi x / 2) erfcx(mu sqrt(x / 2)), erfcx(y) ~
// 2 / (sqrt(pi) (y + sqrt(y^2 + 4 / pi))); looking down past the planet, the ray dips to its lowest point, hMin, and
// climbs out again: 2 e^-hMin Ch(xMin, 0) - e^-h Ch(x, -mu). A ray that would meet the ground sees the planet, not the
// sky (where it isn't drawn yet, the air's color).
#include "res://air.gdshaderinc"
#include "res://tiny.gdshaderinc"
#include "res://stars.gdshaderinc"

// A test's (main.gd --sky-one-eye): 1 takes both eyes' sky from the point between them, as a sky shader had to
uniform float one_eye = 0.0;
// A test's (main.gd --sky-from-view): 1 takes an eye's place from the view's own origin, as it was (see fragment())
uniform float from_view = 0.0;
// A test's (main.gd --sky-from-screen): 1 takes a pixel's ray from its place on screen, as it was (see vertex())
uniform float from_screen = 0.0;

// A pixel's ray from its eye, the view's axes (vertex())
varying vec3 ray;

const float SKY_K = 4.0;
const float SQRT_PI = 1.7724538509055159;

float erfcx(float y) {
	return 2.0 / (SQRT_PI * (y + sqrt(y * y + 4.0 / PI)));
}

float chapman(float x, float mu) {
	return sqrt(0.5 * PI * x) * erfcx(mu * sqrt(0.5 * x));
}

// The clear air's columns along a ray from height h (scale heights), x = r / H, mu its cosine from straight up
float air_mass(float h, float x, float mu) {
	if (mu >= 0.0) {
		return exp(-h) * chapman(x, mu);
	}
	// x - x sqrt(1 - mu^2), without cancellation: how far below the camera the ray's lowest point is
	float drop = x * mu * mu / (1.0 + sqrt(max(0.0, 1.0 - mu * mu)));
	float h_min = h - drop;
	if (h_min < 0.0) {
		return 1.0e4;
	}
	return 2.0 * exp(-h_min) * chapman(x - drop, 0.0) - exp(-h) * chapman(x, -mu);
}

void vertex() {
	// The whole view, whatever the camera, a hair nearer than the far plane (the depth is reversed: 0 is the far
	// plane, and what's drawn at the clip end is some 1e-5): behind everything drawn
	POSITION = vec4(VERTEX.xy, 1.0e-7, 1.0);
	// The way each corner looks from its eye (the view's origin: one eye's offset is zero on the screen), for the
	// pixels between them: across a plane of one depth the way is a straight blend of its corners', so each pixel's
	// is exact. It was worked out in each pixel from where the pixel is on screen (SCREEN_UV), the one thing in the
	// picture placed that way (the tiles are by their vertices): right only while the view is drawn over the whole
	// of its picture. The headset's dynamic resolution (the vendors plugin's, on by default) draws each eye into a
	// part of it, as small as its system asks for by the GPU's load (88% each way at the Earth's start), and
	// Godot 4.7's SCREEN_UV still counts across the whole: the sky drawn was the true sky's corner stretched over the
	// view, its planet bigger than the globe and beside it, its stars sliding as the head turned (the user's
	// flight of 17 December 2026; measured in the headset on the 19th, --sky-from-screen the old way)
	vec4 corner = INV_PROJECTION_MATRIX * vec4(VERTEX.xy, 1.0, 1.0);
	ray = corner.xyz / corner.w - EYE_OFFSET;
}

void fragment() {
	// The way this pixel looks from its eye (vertex()'s ray), in the world's axes
	vec4 near = INV_PROJECTION_MATRIX * vec4(SCREEN_UV * 2.0 - 1.0, 1.0, 1.0);
	vec3 dir = normalize((INV_VIEW_MATRIX * vec4(mix(ray, near.xyz / near.w - EYE_OFFSET, from_screen), 0.0)).xyz);
	// The eye from the head (the air's numbers are the head's: er_air_at), by where the eye is in the world. Not by
	// its offset from the view's origin: with two eyes that origin is the one camera's whose view holds both of
	// theirs, some centimeters behind the head, and the sky's planet was that far off the tiles' globe. Nothing to
	// see while the Earth is meters away; a drone grown until the Earth is a ball at arm's length saw a blue orb
	// beside it wherever the Earth stood off the view's middle (the user, 4 and 6 December 2026)
	vec3 eye = (1.0 - one_eye) * mix((INV_VIEW_MATRIX * vec4(EYE_OFFSET, 1.0)).xyz - er_air_at,
			(INV_VIEW_MATRIX * vec4(EYE_OFFSET, 0.0)).xyz, from_view);
	// The eye's own distance from the center, height and way up: |c up + e| = c sqrt(1 + rise), its height the
	// air's plus c rise / (sqrt(1 + rise) + 1), without cancellation however far the center is (air.gdshaderinc)
	float c = max(er_air.y, TINY);
	vec3 off = eye / c;
	float rise = 2.0 * dot(er_air_up, off) + dot(off, off);
	float grow = sqrt(max(0.0, 1.0 + rise));
	float height = er_air.x + c * rise / (grow + 1.0);
	vec3 up = (er_air_up + off) / max(grow, TINY);
	float mu = dot(dir, up);
	// The eye's height and its distance from the center, in the clear air's scale heights
	float H = max(er_air_clear.w, TINY);
	float m = air_mass(clamp(height / H, -1.0e30, 1.0e30), min(c * grow / H, 1.0e30), mu);
	float light = clamp((1.0 - exp(-SKY_K * m)) / (1.0 - exp(-SKY_K)), 0.0, 1.0);
	vec3 color = er_air_color * light;
	if (light < 0.999) {
		// The Earth's axes (z up) from Godot's (y up)
		vec3 d = vec3(dir.x, -dir.z, dir.y);
		color += stars(d) * (1.0 - light);
	}
	ALBEDO = color;
	// (drawn with what's see-through, after everything solid: only the pixels nothing else covers are worked out)
	ALPHA = 1.0;
}
