// Blender's cavity and outlines (lines.gd has what they are, and draws them on a screen) drawn by a solid thing's own
// material, in the headset, whose renderer has no picture of the normals to draw them from: each of its mesh's corners
// knows how far it is from its flat face's sides and how the faces past them look (the engine's edges.rs), and a
// pixel within reach of a side has the turn from the one face to the other, as Blender finds it from the pixels
// beside. What a pixel can't know from its own piece is another piece's: the outline is drawn on the piece whose edge
// it is, not on what's behind it, and not where two pieces go through each other.

// The panel's Ridge and Valley (0 with the Cavity off), whether Outlines are on, and how many pixels from a side the
// lines reach (main.gd's show_lines())
global uniform vec4 er_edge_lines;

// A direction from the two numbers it's folded into (edges.rs's octahedron())
vec3 er_unfolded(vec2 er_folded) {
	vec3 er_way = vec3(er_folded, 1.0 - abs(er_folded.x) - abs(er_folded.y));
	float er_under = max(-er_way.z, 0.0);
	er_way.x += er_way.x >= 0.0 ? -er_under : er_under;
	er_way.y += er_way.y >= 0.0 ? -er_under : er_under;
	return er_way;
}

// How strongly a turn of the normal shows, as lines.gd has it
float er_bend(float er_turn, float er_control) {
	return er_turn < 0.5 / er_control ? er_turn * (1.0 - er_turn * er_control) : 0.25 / er_control;
}

// How a rounded face's normal (the eye's) turns from the pixel er_reach to the left to the one to the right, and from
// under it to over it, less what's too little to see (lines.gd's SAME)
float er_edge_round(vec3 normal) {
	float er_turn = 2.0 * er_edge_lines.w * (dFdx(normal.x) - dFdy(normal.y));
	return sign(er_turn) * max(abs(er_turn) - 0.012, 0.0);
}

// What the lines make of a pixel's light. Of each of four sides: off, how far off it is (in how wide the face past it
// is); beside, how squarely that face faces the eye for each of how squarely this one does (0 or less: it's turned
// away, and the piece ends there); turn_x, turn_y, how its normal differs from this one's in the eye's space;
// round, how it turns there without a side (er_edge_round(); 0 on a flat face).
float er_edge_light(vec4 off, vec4 beside, vec4 turn_x, vec4 turn_y, float round) {
	vec4 er_across = dFdx(off);
	vec4 er_up = dFdy(off);
	float er_reach = er_edge_lines.w;
	// (nowhere near one: most pixels)
	vec4 er_near = (er_reach + 0.5) * max(abs(er_across), abs(er_up));
	if (round == 0.0 && all(greaterThanEqual(off, er_near))) {
		return 1.0;
	}
	// Whether the pixel er_reach to the side, and the one over or under, is past each side of the face
	vec4 er_least = 0.01 * abs(off) + 1e-9;
	vec4 er_beside_x = clamp(er_reach + 0.5 - off / max(abs(er_across), er_least), 0.0, 1.0);
	vec4 er_beside_y = clamp(er_reach + 0.5 - off / max(abs(er_up), er_least), 0.0, 1.0);
	// ... and still on the piece: on the face there, as wide as it's seen
	vec4 er_wide = beside / max(sqrt(er_across * er_across + er_up * er_up), er_least);
	vec4 er_there = clamp(er_wide / er_reach, 0.0, 1.0);
	float er_past = dot(1.0 - er_there, er_beside_x + er_beside_y);
	float er_turn = round + dot(er_beside_x * er_there * -sign(er_across), turn_x)
			+ dot(er_beside_y * er_there * sign(er_up), turn_y);
	float er_light = er_turn > 0.0 ? 1.0 + 2.0 * er_bend(er_turn, 0.5 / max(er_edge_lines.x * er_edge_lines.x, 1e-4))
			: 1.0 - 2.0 * er_bend(-er_turn, 0.7 / max(er_edge_lines.y * er_edge_lines.y, 1e-4));
	er_light = mix(clamp(er_light, 0.0, 4.0), 1.0, min(er_past, 1.0));
	return er_light * (1.0 - er_edge_lines.z * min(0.25 * er_past, 1.0));
}
