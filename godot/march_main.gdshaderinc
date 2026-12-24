// The solid fractals' vertex() and fragment() over the view itself, each of its pixels marched (march_ray.gdshaderinc). A
// view the smaller picture is laid over instead (march_picture.gdshader) has none of it.
#include "res://march_ray.gdshaderinc"
#include "res://march_eyes.gdshaderinc"

// A pixel's ray from its eye, the view's axes
varying vec3 ray;

void vertex() {
	// The whole view, whatever the camera, a hair nearer than the far plane, and each corner's way from its eye, as
	// earth_sky.gdshader has them (its vertex() says why not by the pixel's place on the screen)
	POSITION = vec4(VERTEX.xy, 1.0e-7, 1.0);
	vec4 corner = INV_PROJECTION_MATRIX * vec4(VERTEX.xy, 1.0, 1.0);
	ray = corner.xyz / corner.w - EYE_OFFSET;
	if (pictured(INV_PROJECTION_MATRIX, INV_VIEW_MATRIX, EYE_OFFSET, VIEW_INDEX)) {
		POSITION = vec4(2.0, 2.0, 2.0, 1.0);
	}
}

void fragment() {
	vec3 looking = normalize(ray);
	// (a pixel's angle: a headset draws the edges of its view in bigger ones, which this follows)
	float pixel = max(length(dFdx(looking)), length(dFdy(looking)));
	vec3 way = normalize((INV_VIEW_MATRIX * vec4(looking, 0.0)).xyz);
	vec3 from = to_map((INV_VIEW_MATRIX * vec4(EYE_OFFSET, 1.0)).xyz - drawn_from);
	float far;
	vec3 normal;
	ALBEDO = marched(from, to_map(way), pixel, 0.0, far, normal);
	// (drawn with what's see-through, after the sky)
	ALPHA = 1.0;
}
