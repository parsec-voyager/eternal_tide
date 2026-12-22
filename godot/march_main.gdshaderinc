// The solid fractals' vertex() and fragment(), after a shader's own two functions (march_head.gdshaderinc):
//   float step_from(vec3 p, float fine): how far a ray may go from p without passing the fractal, told down to fine
//   vec3 surface(vec3 p, float pixel, out vec3 normal): the color of the fractal at p, where a pixel is that big, and the
//   way its surface faces
// in the map's axes (z up), from the drone's camera, in the drawn world's units.

// A pixel's ray from its eye, the view's axes
varying vec3 ray;

void vertex() {
	// The whole view, whatever the camera, a hair nearer than the far plane, and each corner's way from its eye, as
	// earth_sky.gdshader has them (its vertex() says why not by the pixel's place on the screen)
	POSITION = vec4(VERTEX.xy, 1.0e-7, 1.0);
	vec4 corner = INV_PROJECTION_MATRIX * vec4(VERTEX.xy, 1.0, 1.0);
	ray = corner.xyz / corner.w - EYE_OFFSET;
}

vec3 to_map(vec3 v) {
	return vec3(v.x, -v.z, v.y);
}

vec3 to_world(vec3 v) {
	return vec3(v.x, v.z, -v.y);
}

void fragment() {
	vec3 looking = normalize(ray);
	// (a pixel's angle: a headset draws the edges of its view in bigger ones, which this follows)
	float pixel = max(length(dFdx(looking)), length(dFdy(looking)));
	vec3 way = normalize((INV_VIEW_MATRIX * vec4(looking, 0.0)).xyz);
	vec3 from = to_map((INV_VIEW_MATRIX * vec4(EYE_OFFSET, 1.0)).xyz - drawn_from);
	vec3 along = to_map(way);
	float far = 0.0;
	float clear_before = 0.0;
	float went = 0.0;
	bool met = true;
	int steps = 0;
	for (; steps < MOST_STEPS; steps++) {
		float fine = pixel * far;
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
	vec3 color = er_sky_light(way, 1.0);
	if (met) {
		vec3 normal;
		// (half a pixel back along the ray: a step may have ended a rounding inside the wall)
		vec3 own = surface(from + far * (1.0 - TOUCH * pixel) * along, pixel * far, normal);
		color = er_look(own, to_world(normal), mat4(1.0));
		if (er_fog_in_materials && er_fog_distance > 0.0) {
			ErFog fog = er_fog_at(way * far, mat4(1.0));
			color = color * fog.left + fog.air;
		}
	}
	if (show > 0) {
		// (a test's number, 0 to 1, as three digits of 32 values each, all the picture's 10 bits of light keep)
		float told = show == 1 ? float(steps) / 256.0 : met ? log2(max(far, 1.0)) / 16.0 : 0.0;
		color = (floor(fract(told * vec3(1.0, 32.0, 1024.0)) * 32.0) + 0.5) / 32.0;
	}
	ALBEDO = color;
	// (drawn with what's see-through, after the sky)
	ALPHA = 1.0;
}
