// The solid fractals' fragment() into a picture of fewer pixels than the view's (crates/godot/src/march_low.rs), which
// march_picture.gdshader lays over the view: each eye's beside the last, its rays the engine's.
#include "res://march_ray.gdshaderinc"

const int EYE_ROWS = 4;
// An eye's four: a pixel at (x, y) of its view, each -1 to 1 and y up, looks along x times the first and y times the
// second and the third (the map's axes), from the fourth
uniform vec4 eyes[8];
uniform int eye_count = 1;

void fragment() {
	float across = SCREEN_UV.x * float(eye_count);
	int eye = clamp(int(across), 0, eye_count - 1);
	vec2 at = vec2(2.0 * (across - float(eye)) - 1.0, 1.0 - 2.0 * SCREEN_UV.y);
	int first = EYE_ROWS * eye;
	vec3 along = normalize(eyes[first].xyz * at.x + eyes[first + 1].xyz * at.y + eyes[first + 2].xyz);
	// (an eye's picture is an even number of pixels across, so no two pixels measured by each other are two eyes')
	float pixel = max(length(dFdx(along)), length(dFdy(along)));
	vec3 from = eyes[first + 3].xyz;
	COLOR = vec4(show == 3 ? along : show == 4 ? from : marched(from, along, pixel), 1.0);
}
