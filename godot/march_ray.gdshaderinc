// A ray marched through a solid fractal, whichever way it's drawn (march_main.gdshaderinc over the view itself,
// march_low.gdshaderinc into a smaller picture first), after a shape's own two functions (march_bulb.gdshaderinc,
// march_folds.gdshaderinc), and its rays' RELAX and NEARER:
//   float step_from(vec3 p, float fine): how far a ray may go from p without passing the fractal, told down to fine
//   vec3 surface(vec3 p, float pixel, out vec3 normal): the color of the fractal at p, where a pixel is that big, and the
//   way its surface faces
// in the map's axes (z up), from the drone's camera, in the drawn world's units. (A shape with met_at() and cleared() of its
// own, instead of step_from(), defines OWN_RAY; one whose surface() tells the light it sends on, not its color, OWN_LIGHT)

// The most steps of a ray here
#ifndef STEPS_HERE
#define STEPS_HERE MOST_STEPS
#endif

// How far along a ray (along: a unit long) from a place meets the fractal, a pixel there being so many radians and nothing of
// it nearer than start (past reach: it meets nothing), and in how many steps
#ifndef OWN_RAY
float met_at(vec3 from, vec3 along, float pixel, float start, out int steps) {
	float far = start;
	steps = 0;
#ifndef ONLY_ARCS
#ifdef ARCS
	// (by balls first where the engine has found them the cheaper, then by arcs what's left: a ray along a wall)
	int most = most_short;
#else
	int most = STEPS_HERE;
#endif
	bool met = false;
	float clear_before = 0.0;
	float went = 0.0;
	for (; far < reach && steps < most; steps++) {
		float fine = NEARER * pixel * far;
		float clear = step_from(from + far * along, FINE * fine);
		if (went > clear_before && clear + clear_before < went) {
			far += clear_before - went;
			went = 0.0;
			clear_before = 0.0;
			continue;
		}
		if (clear < TOUCH * fine) {
			met = true;
			break;
		}
		went = RELAX * clear;
		clear_before = clear;
		far += went;
	}
#ifdef ARCS
	if (met || far >= reach) {
		return far;
	}
	// (the last of those steps went no further than it was clear)
	far += clear_before - went;
#endif
#endif
#ifdef ARCS
	Along kept = none_kept();
	for (; far < reach && steps < MOST_STEPS; steps++) {
		float fine = NEARER * pixel * far;
		Clear clear = clear_along(from, along, far, TOUCH * NEARER * pixel, FINE * fine, kept);
		if (clear.off < TOUCH * fine) {
			break;
		}
		// (just over a crease)
		far += max(clear.ball, clear.on + OVER * min(clear.off, fine));
	}
#endif
	return far;
}
#endif

// The light along a ray from a place that went so far, and the way the surface it met faces (none: it met nothing)
vec3 light_from(vec3 from, vec3 along, float pixel, float far, out vec3 normal) {
	normal = vec3(0.0);
	bool met = far < reach;
	vec3 way = to_world(along);
	vec3 color = er_sky_light(way, 1.0);
	if (met) {
		// (as far back along the ray as it may have stopped short: a step may have ended a rounding inside the wall)
		vec3 own = surface(from + far * (1.0 - TOUCH * NEARER * pixel) * along, pixel * far, normal);
#ifdef OWN_LIGHT
		color = own;
#else
		color = er_look(own, to_world(normal), mat4(1.0));
#endif
		if (er_fog_in_materials && er_fog_distance > 0.0) {
			ErFog fog = er_fog_at(way * far, mat4(1.0));
			color = color * fog.left + fog.air;
		}
	}
	return color;
}

// What a test asked to be shown of a ray (1 or 2): a number, 0 to 1, as three digits of 32 values each, all the picture's 10
// bits of light keep
vec3 shown(float far, int steps) {
	float told = show == 1 ? float(steps) / 256.0 : far < reach ? log2(max(far, 1.0)) / 17.0 : 0.0;
	return (floor(fract(told * vec3(1.0, 32.0, 1024.0)) * 32.0) + 0.5) / 32.0;
}

// The light along a ray, marched from start on, and how far it went
vec3 marched(vec3 from, vec3 along, float pixel, float start, out float far, out vec3 normal) {
	int steps;
	far = met_at(from, along, pixel, start, steps);
	vec3 light = light_from(from, along, pixel, far, normal);
	return show == 1 || show == 2 ? shown(far, steps) : light;
}
