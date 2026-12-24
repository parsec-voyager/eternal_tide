// The map's axes (z up) and Godot's
vec3 to_map(vec3 v) {
	return vec3(v.x, -v.z, v.y);
}

vec3 to_world(vec3 v) {
	return vec3(v.x, v.z, -v.y);
}
