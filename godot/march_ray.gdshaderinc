// A ray marched through a solid fractal, whichever way it's drawn (march_main.gdshaderinc over the view itself,
// march_low.gdshaderinc into a smaller picture first), after a shape's own two functions (march_bulb.gdshaderinc,
// march_folds.gdshaderinc), and its rays' RELAX and NEARER:
//   float step_from(vec3 p, float fine): how far a ray may go from p without passing the fractal, told down to fine
//   vec3 surface(vec3 p, float pixel, out vec3 normal): the color of the fractal at p, where a pixel is that big, and the
//   way its surface faces
// in the map's axes (z up), from the drone's camera, in the drawn world's units.

// The light along a ray (along: a unit long) from a place, a pixel there being so many radians, the fractal known to be
// clear of it as far as start; how far it went, and the way the surface it met faces (none: it met nothing)
vec3 marched(vec3 from, vec3 along, float pixel, float start, out float far, out vec3 normal) {
	far = start;
	normal = vec3(0.0);
	float clear_before = 0.0;
	float went = 0.0;
	bool met = start < reach;
	int steps = 0;
	for (; met && steps < MOST_STEPS; steps++) {
		float fine = NEARER * pixel * far;
		float clear = step_from(from + far * along, FINE * fine);
		if (went > clear_before && clear + clear_before < went) {
			far += clear_before - went;
			went = 0.0;
			clear_before = 0.0;
			continue;
		}
		if (clear < TOUCH * fine) {
			break;
		}
		went = RELAX * clear;
		clear_before = clear;
		far += went;
		if (far > reach) {
			met = false;
			break;
		}
	}
	vec3 way = to_world(along);
	vec3 color = er_sky_light(way, 1.0);
	if (met) {
		// (as far back along the ray as it may have stopped short: a step may have ended a rounding inside the wall)
		vec3 own = surface(from + far * (1.0 - TOUCH * NEARER * pixel) * along, pixel * far, normal);
		color = er_look(own, to_world(normal), mat4(1.0));
		if (er_fog_in_materials && er_fog_distance > 0.0) {
			ErFog fog = er_fog_at(way * far, mat4(1.0));
			color = color * fog.left + fog.air;
		}
	}
	if (show == 1 || show == 2) {
		// (a test's number, 0 to 1, as three digits of 32 values each, all the picture's 10 bits of light keep)
		float told = show == 1 ? float(steps) / 256.0 : met ? log2(max(far, 1.0)) / 17.0 : 0.0;
		color = (floor(fract(told * vec3(1.0, 32.0, 1024.0)) * 32.0) + 0.5) / 32.0;
	}
	return color;
}
