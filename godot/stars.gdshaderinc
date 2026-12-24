// The stars of the Earth's skies (earth_sky.gdshader, shape_sky.gdshader): a cube's six faces each cut into cells, in
// three layers (cells across a face, the chance a cell has a star, its brightest), a star at a random place in its cell,
// drawn as a small round spot of a pixel or two.

// Radians a pixel spans (a star's spot is STAR_SIZE pixels)
uniform float pixel_angle = 0.001;
const float STAR_SIZE = 0.65;

float hash(vec3 p) {
	p = fract(p * vec3(0.1031, 0.1030, 0.0973));
	p += dot(p, p.yzx + 33.33);
	return fract((p.x + p.y) * p.z);
}

// One layer of stars along a direction d (the stars' axes): its cube face, the cell, and the star in it, if any
vec3 star_layer(vec3 d, float cells, float chance, float brightest, float layer) {
	vec3 a = abs(d);
	float face;
	vec2 uv;
	if (a.x >= a.y && a.x >= a.z) {
		face = d.x > 0.0 ? 0.0 : 1.0;
		uv = d.yz / a.x;
	} else if (a.y >= a.z) {
		face = d.y > 0.0 ? 2.0 : 3.0;
		uv = d.xz / a.y;
	} else {
		face = d.z > 0.0 ? 4.0 : 5.0;
		uv = d.xy / a.z;
	}
	vec2 g = (uv * 0.5 + 0.5) * cells;
	vec2 cell = floor(g);
	vec3 seed = vec3(cell, face * 7.0 + layer * 61.0);
	if (hash(seed) > chance) {
		return vec3(0.0);
	}
	vec2 at = cell + 0.2 + 0.6 * vec2(hash(seed + 11.0), hash(seed + 23.0));
	// The star's direction, and the angle to it in pixels: round on the sky, wherever on the cube's face it is
	vec2 st = at / cells * 2.0 - 1.0;
	vec3 star = face < 2.0 ? vec3(face < 1.0 ? 1.0 : -1.0, st) :
			face < 4.0 ? vec3(st.x, face < 3.0 ? 1.0 : -1.0, st.y) : vec3(st, face < 5.0 ? 1.0 : -1.0);
	float distance_ = length(cross(d, normalize(star))) / pixel_angle;
	float spot = exp(-0.5 * distance_ * distance_ / (STAR_SIZE * STAR_SIZE));
	float tint = hash(seed + 37.0);
	vec3 color = mix(vec3(1.0, 0.82, 0.66), vec3(0.72, 0.84, 1.0), tint);
	return color * brightest * pow(hash(seed + 51.0), 3.0) * spot;
}

// All the stars along a direction (the Earth's axes)
vec3 stars(vec3 d) {
	return star_layer(d, 96.0, 0.012, 1.0, 0.0) + star_layer(d, 192.0, 0.006, 0.55, 1.0)
			+ star_layer(d, 320.0, 0.004, 0.3, 2.0);
}
