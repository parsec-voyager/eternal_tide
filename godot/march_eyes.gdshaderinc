// The smaller picture a solid fractal may be drawn into before the view (crates/godot/src/march_low.rs), and which way
// each place of it looks. Three shaders go by it: the one that draws it (march_low.gdshaderinc), the one that lays it over
// the view (march_picture.gdshader), and the one that marches the view's own pixels where there's none
// (march_main.gdshaderinc). The last two are both drawn each frame, and each asks pictured() in its vertex().

// Four rows for each eye: its right, its up and the way it faces (the map's axes, a unit long each), and where it is;
// and as their fourth numbers the half of what its picture shows, across and up, then the middle of that, as bent
// tangents: t / sqrt(1 + bend t^2), so that the picture's edges are coarser than its middle, as a headset's are
uniform vec4 eyes[8];
uniform float bend = 0.0;
// How many eyes have a picture, side by side; and how many of its pixels, across and down, they have for it
uniform int picture_eyes = 0;
uniform vec2 picture_used = vec2(1.0, 1.0);
// A head that turned since the picture was drawn sees this far past its edge (1: at it); a view that sees further isn't
// the picture's: another camera's
const float PAST = 1.15;

// The way a place in an eye's picture looks (-1 to 1 across and up; not a unit long)
vec3 picture_way(int eye, vec2 at) {
	vec4 right = eyes[4 * eye];
	vec4 up = eyes[4 * eye + 1];
	vec4 facing = eyes[4 * eye + 2];
	vec2 to = vec2(facing.w, eyes[4 * eye + 3].w) + vec2(right.w, up.w) * at;
	to /= sqrt(1.0 - bend * to * to);
	return right.xyz * to.x + up.xyz * to.y + facing.xyz;
}

// The place in an eye's picture that a way is at, and how far ahead of the eye it goes
vec3 in_picture(int eye, vec3 way) {
	vec4 right = eyes[4 * eye];
	vec4 up = eyes[4 * eye + 1];
	vec4 facing = eyes[4 * eye + 2];
	float ahead = dot(facing.xyz, way);
	vec2 to = vec2(dot(right.xyz, way), dot(up.xyz, way)) / ahead;
	to /= sqrt(1.0 + bend * to * to);
	return vec3((to - vec2(facing.w, eyes[4 * eye + 3].w)) / vec2(right.w, up.w), ahead);
}

// The way a view's corner looks from its eye, the map's axes
vec3 corner_way(vec2 at, mat4 inv_projection, mat4 inv_view, vec3 eye_offset) {
	vec4 corner = inv_projection * vec4(at, 1.0, 1.0);
	return to_map((inv_view * vec4(corner.xyz / corner.w - eye_offset, 0.0)).xyz);
}

bool pictured(mat4 inv_projection, mat4 inv_view, vec3 eye_offset, int eye) {
	if (eye >= picture_eyes) {
		return false;
	}
	for (int i = 0; i < 4; i++) {
		vec2 at = vec2(float(i & 1), float(i >> 1)) * 2.0 - 1.0;
		vec3 seen = in_picture(eye, corner_way(at, inv_projection, inv_view, eye_offset));
		if (seen.z <= 0.0 || max(abs(seen.x), abs(seen.y)) > PAST) {
			return false;
		}
	}
	return true;
}
