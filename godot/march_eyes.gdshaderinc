// Whether a view has the smaller picture laid over it (march_picture.gdshader) or its own pixels marched
// (march_main.gdshaderinc): both are drawn each frame, and each asks here in its vertex().

// A way in the map's axes to where it is in an eye's picture, three rows an eye (march_low.rs); how many eyes have one
uniform vec4 to_picture[6];
uniform int picture_eyes = 0;
// A head that turned since the picture was drawn sees this far past its edge (1: at it); a view that sees further isn't
// the picture's: another camera's
const float PAST = 1.15;

vec3 in_picture(int eye, vec3 way) {
	return vec3(dot(to_picture[3 * eye].xyz, way), dot(to_picture[3 * eye + 1].xyz, way), dot(to_picture[3 * eye + 2].xyz, way));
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
		if (max(abs(seen.x), abs(seen.y)) > PAST * seen.z) {
			return false;
		}
	}
	return true;
}
