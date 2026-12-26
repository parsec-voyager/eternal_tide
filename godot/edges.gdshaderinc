// Blender's cavity and outlines (lines.gd has what they are, and draws them on a screen) drawn by a solid thing's own
// material, in the headset, whose renderer has no picture of the normals to draw them from: each of its mesh's corners
// knows how deep it is under the faces past its flat face's sides and how they look (the engine's edges.rs), and a
// pixel within reach of a side has the turn from the one face to the other, as Blender finds it from the pixels
// beside. What a pixel can't know from its own piece is another piece's: the outline is drawn on the piece whose edge
// it is, not on what's behind it, and not where two pieces go through each other.

// The panel's Ridge and Valley (0 with the Cavity off), whether Outlines are on (ER_EDGE_OUTLINES then, here: a map
// without them is spared their steps), and how many pixels from a side the lines reach (main.gd's show_lines())
global uniform vec4 er_edge_lines;

// How much lighter a turn of the normal makes a pixel (hollow: darker), as lines.gd has it
float er_edge_bent(float er_turn, bool hollow) {
	float er_control = hollow ? 0.7 / max(er_edge_lines.y * er_edge_lines.y, 1e-4)
			: 0.5 / max(er_edge_lines.x * er_edge_lines.x, 1e-4);
	float er_most = min(er_turn, 0.5 / er_control);
	return er_most * (hollow ? -2.0 : 2.0) * (1.0 - er_most * er_control);
}

// How much of a line shows on a face this wide (in the lines' reaches): the pixels near its other side, where the piece
// ends, have none, as they've no pixel of the piece beyond them. By how much light is left of it over the face's whole
// width, a pixel's own by its distance to either side.
float er_edge_narrow(float er_wide) {
	return clamp(0.71 * er_wide - 0.57, 0.0, 1.0);
}

// What a side makes of the light of the pixels at it, at a corner of the face: lighter over a ridge, darker in a hollow,
// and where the face past it is turned away, the piece's outline. way, own: how the face past it looks and how this one
// does; at: the corner (all the eye's); wide: how wide the face past it is, in the lines' reaches, if at's part along
// way is 1; shown: er_edge_narrow() of this face.
float er_edge_lit(vec3 way, vec3 own, vec3 at, float wide, float shown, bool hollow) {
	vec2 er_turn = abs(way.xy - own.xy);
	// (of a face narrower than a pixel there, its share)
	float er_there = clamp(dot(way, at) * wide, 0.0, 1.0);
	float er_light = shown * er_there * er_edge_bent(er_turn.x + er_turn.y, hollow);
#ifdef ER_EDGE_OUTLINES
	// (a quarter of the way to black for a pixel beside it past the side, another for one over or under it)
	er_light -= 0.25 * (1.0 - er_there) * (er_turn.x + er_turn.y) / max(max(er_turn.x, er_turn.y), 1e-6);
#endif
	return er_light;
}

// How far off a side is at a corner of the face, in the picture: across it or up and down, whichever is less, for each 1
// that the eye's rays spread there, times how far before the eye the corner is (so that it goes evenly over the face, as
// the GPU carries it). way, own, at: er_edge_lit()'s; deep: how deep the corner is under the face past the side (under 0:
// over it). The side is where the two faces' planes meet, and what the eye sees on it is on the plane through it and the
// eye.
float er_edge_off(vec3 way, vec3 own, vec3 at, float deep) {
	float er_own = dot(own, at);
	vec2 er_plane = abs(own.xy * (dot(way, at) + deep) - way.xy * er_own);
	return abs(deep * er_own) / max(max(er_plane.x, er_plane.y), 1e-6 * abs(deep));
}

// The same of a rounded face, whose normal (the eye's) turns from the pixel er_reach to the left to the one to the
// right, and from under it to over it, less what's too little to see (lines.gd's SAME)
float er_edge_round(vec3 normal) {
	float er_turn = 2.0 * er_edge_lines.w * (dFdx(normal.x) - dFdy(normal.y));
	return er_edge_bent(max(abs(er_turn) - 0.012, 0.0), er_turn < 0.0);
}

// What the lines make of a pixel's light. Of each of four sides: off, how far off it is, for each 1 the eye's rays
// spread; lit, er_edge_lit(). across: how far across the pixel's own ray is spread; round: er_edge_round(), 0 on a flat
// face. (Worked out for each pixel of a piece in the headset, so all that can be is worked out at its corners, and one
// thing alone is held against the pixel beside: a GPU has its texture unit do that. How far a pixel is across can't come
// from the view's size: a headset draws it smaller as it's loaded, and coarser toward its rim.)
float er_edge_light(vec4 off, float across, vec4 lit, float round) {
	vec4 er_pixels = off / abs(dFdx(across));
	float er_light = 1.0 + round + dot(clamp(er_edge_lines.w + 0.5 - er_pixels, 0.0, 1.0), lit);
	// (two ridges at a corner are no lighter than one)
	return clamp(er_light, 0.0, 1.0 + min(er_edge_lines.x * er_edge_lines.x, 3.0));
}
