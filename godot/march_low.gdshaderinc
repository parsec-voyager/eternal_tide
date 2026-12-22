// The solid fractals' vertex() and fragment() into a picture of fewer pixels than the view's (march_low.rs), which
// march_picture.gdshader lays over the view: each eye's beside the last, its rays the engine's.
#include "res://march_ray.gdshaderinc"
#include "res://march_eyes.gdshaderinc"

void vertex() {
	// (what it's drawn on is far bigger: kept to the pixels that are used)
	VERTEX = min(VERTEX, picture_used);
}

void fragment() {
	vec2 across = FRAGCOORD.xy / picture_used * vec2(float(picture_eyes), 1.0);
	int eye = clamp(int(across.x), 0, picture_eyes - 1);
	vec3 along = normalize(picture_way(eye, vec2(2.0 * (across.x - float(eye)) - 1.0, 1.0 - 2.0 * across.y)));
	// (an eye's picture is an even number of pixels across, so no two pixels measured by each other are two eyes')
	float pixel = max(length(dFdx(along)), length(dFdy(along)));
	vec3 from = eyes[4 * eye + 3].xyz;
	COLOR = vec4(show == 3 ? along : show == 4 ? from : marched(from, along, pixel), 1.0);
}
