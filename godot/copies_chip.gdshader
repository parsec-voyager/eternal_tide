shader_type spatial;
render_mode unshaded, cull_disabled, skip_vertex_transform, shadows_disabled;
// The boxes of a copies map a few pixels wide (cut.rs's CHIP), most of them: two triangles square to the eye,
// as wide as the box is seen and covering as much of the view. Each pixel is of the side that's there: the two along
// the box beside each other, the one across it at its nearer end, each as much of it as there's seen of that side. An
// instance's numbers are copies_block.gdshader's, and how much shows of each of its sides.
#include "res://copies_small.gdshaderinc"

// The sides' colors: own_color, the other one along it, and the one across
varying flat vec3 other_color;
varying flat vec3 end_color;
varying flat vec3 facing;
// How far over to the other side a pixel is, and to the end
varying vec2 over;

void vertex() {
	mat3 ways = mat3(MODEL_MATRIX[0].xyz, MODEL_MATRIX[1].xyz, cross(MODEL_MATRIX[0].xyz, MODEL_MATRIX[1].xyz));
	vec3 whole = 2.0 * MODEL_MATRIX[3].xyz;
	// From the drone's camera: is it still a pixel wide?
	vec3 above = MODEL_MATRIX[2].xyz + gone * ways;
	float far = length(max(max(above, -above - whole), 0.0));
	// (all of its corners at one place: nothing)
	vec3 at = vec3(0.0);
	facing = vec3(0.0, 0.0, 1.0);
	own_color = vec3(0.0);
	other_color = vec3(0.0);
	end_color = vec3(0.0);
	over = vec2(0.0);
	if (far <= reach && box_wide(whole).x >= thin * far) {
		// Its middle from the eye the picture's drawn from, along its three ways
		above += eye_from(INV_VIEW_MATRIX, EYE_OFFSET) * ways;
		vec3 middle = -above - 0.5 * whole;
		float off = max(length(middle), TINY);
		vec3 ahead = middle / off;
		// How much of the view each of its sides across a way covers, and how long it is each way as it's seen
		vec3 covers = abs(ahead) * whole.yzx * whole.zxy;
		float covered = covers.x + covers.y + covers.z;
		vec3 long = whole * sqrt(max(1.0 - ahead * ahead, 0.0));
		int longest_way = long.x >= max(long.y, long.z) ? 0 : long.y >= long.z ? 1 : 2;
		vec3 along = vec3(0.0);
		along[longest_way] = 1.0;
		along = normalize(along - ahead[longest_way] * ahead);
		vec3 across = cross(ahead, along);
		float wide_seen = dot(whole, abs(across));
		float long_seen = covered / wide_seen;
		at = middle + (VERTEX.x - 0.5) * long_seen * along + (VERTEX.y - 0.5) * wide_seen * across;
		// (leaning away from the eye as the box does, along it and, as the sides seen do between them, across it: of
		// boxes through each other, a bar with six sides, the same one is in front from one eye to the next)
		at += (VERTEX.x - 0.5) * min(long_seen * whole[longest_way] / long[longest_way], whole[longest_way])
			* ahead[longest_way] * ahead;
		at += (VERTEX.y - 0.5) * wide_seen * dot(covers * sign(-ahead), across) / dot(covers, abs(ahead)) * ahead;
		// (as near as its sides are, halfway: what's in front of what stays so)
		at *= 1.0 - 0.5 * whole.x * whole.y * whole.z / (covered * off);
		// The sides the eye sees, out of which way each points, how much of it shows, and its color
		uint bare = uint(INSTANCE_CUSTOM.z);
		vec3 color = light_of(INSTANCE_CUSTOM.xy);
		vec3 shows;
		vec3 colors[3];
		facing = vec3(0.0);
		for (int way = 0; way < 3; way++) {
			bool low = ahead[way] < 0.0;
			vec3 out_way = low ? ways[way] : -ways[way];
			shows[way] = covers[way] * float(bare >> uint(8 * way + (low ? 0 : 4)) & 15u);
			colors[way] = er_look(color, out_way, mat4(1.0));
			facing += shows[way] * out_way;
		}
		facing = length(facing) > 0.0 ? normalize(facing) : -(ways * ahead);
		// (the one of the two along it that lies to the lower end across)
		int first = (longest_way + 1) % 3;
		int second = (longest_way + 2) % 3;
		if ((ahead[first] < 0.0) == (across[first] > 0.0)) {
			int swapped = first;
			first = second;
			second = swapped;
		}
		own_color = colors[first];
		other_color = colors[second];
		end_color = colors[longest_way];
		float beside = shows[first] + shows[second];
		float nearer = ahead[longest_way] < 0.0 ? VERTEX.x : 1.0 - VERTEX.x;
		over = vec2(VERTEX.y - shows[first] / max(beside, TINY),
			nearer - beside / max(beside + shows[longest_way], TINY));
		middle = ways * middle;
		at = mat3(VIEW_MATRIX) * (drawn_unit * (ways * at)) + EYE_OFFSET;
		CornerFog fog = fog_at(at, middle, true, INV_VIEW_MATRIX);
		tint_told = fog.over.tint;
		fog_told = fog.over.fog;
		is_told = fog.told;
	}
	VERTEX = at;
}

void fragment() {
	ErMaterialFog fog = ErMaterialFog(tint_told, fog_told);
	if (is_told < 0.5) {
		fog = er_material_fog(VERTEX, INV_VIEW_MATRIX);
	}
	// (for the screen's cavity: lines.gd)
	NORMAL = mat3(VIEW_MATRIX) * facing;
	// (over a pixel where two sides meet)
	vec2 past = clamp(0.5 + over / max(fwidth(over), vec2(TINY)), 0.0, 1.0);
	ALBEDO = mix(mix(own_color, other_color, past.x), end_color, past.y) * fog.tint;
	FOG = fog.fog;
	if (show != 0) {
		ALBEDO = er_shown(VERTEX);
		FOG = vec4(0.0);
	}
}
