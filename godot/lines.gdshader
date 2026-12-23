shader_type spatial;
render_mode unshaded, blend_premul_alpha, depth_draw_never, depth_test_disabled, cull_disabled, fog_disabled, shadows_disabled;
// Blender's Solid view's two line looks over the whole picture (the panel's View, Lines; main.gd's show_lines()), worked
// out on the screen from the solid things' normals and depth, drawn last on a quad over the view:
// - The cavity (its Screen kind): how much the surface's normal turns across a pixel, right less left and up less down.
//   Turning away from the eye (a ridge: a post's or a beam's edge) it's lighter, up to twice, turning toward it (a valley)
//   darker, down to 0.29. A few pixels' line at every edge, the same width at any distance. Within one piece alone:
//   where two meet, or one stands before another, that's the outline's.
// - The outline: a quarter of the way to black for each of a pixel's four neighbors that's of another piece, so a line
//   on both sides of where they meet: soft on a big piece's straight edge, near black on a piece a pixel or two wide.
// Which piece a pixel is of comes in its material's ROUGHNESS (the engine's numbered()), which nothing unshaded uses:
// 126 numbers, so one meeting in 126 has none. The floor's own levels aren't solid things here (they're drawn after
// them, by the stencil): Blender outlines the floor's bars where one level lies on another, this doesn't.
//
// The lines are in the fog as what they're on: only a thing's own light is made lighter or darker, not the air's in
// front of it.
//
// For the Forward+ renderer (the screen's): the Mobile one (the headset's) has no picture of the normals, and reading
// the depth there would break its pass in two.

uniform sampler2D er_depth : hint_depth_texture, filter_nearest, repeat_disable;
uniform sampler2D er_surface : hint_normal_roughness_texture, filter_nearest, repeat_disable;
#include "res://fog.gdshaderinc"

// The cavity on, and its two strengths as Blender's Ridge and Valley (1 its default, 0 none, 2 the most)
uniform bool cavity = false;
uniform float ridge = 1.0;
uniform float valley = 1.0;
uniform bool outline = false;
// How far a pixel's neighbors are: the screen's pixels a point (Blender's: 2 on a Retina display)
uniform float reach = 1.0;

// Two normals nearer than this are one: the normals' picture has 8 bits a channel, and a smooth surface's steps from one
// to the next drew contour lines on it
const float SAME = 0.012;

void vertex() {
	// The whole screen, whatever the camera
	POSITION = vec4(VERTEX.xy, 1.0, 1.0);
}

// A pixel's place in the eye's space (its depth z)
vec3 er_place(vec2 uv, float z, mat4 inv_projection) {
	vec4 at = inv_projection * vec4(uv * 2.0 - 1.0, z, 1.0);
	return at.xyz / at.w;
}

// How strongly a turn of the normal shows: rising with it, level from where it's half of 1 / control on
float er_bend(float turn, float control) {
	return turn < 0.5 / control ? turn * (1.0 - turn * control) : 0.25 / control;
}

void fragment() {
	vec2 step_uv = reach / VIEWPORT_SIZE;
	vec2 at[5] = { SCREEN_UV, SCREEN_UV + vec2(step_uv.x, 0.0), SCREEN_UV - vec2(step_uv.x, 0.0),
			SCREEN_UV - vec2(0.0, step_uv.y), SCREEN_UV + vec2(0.0, step_uv.y) };
	// Each one's normal and piece (0: nothing there): the pixel itself, right, left, up, down
	vec3 normal[5];
	int piece[5];
	for (int k = 0; k < 5; k++) {
		vec4 surface = texture(er_surface, at[k]);
		normal[k] = surface.xyz * 2.0 - 1.0;
		piece[k] = int(surface.w * 127.0 + 0.5);
	}
	float line = 0.0;
	if (outline) {
		for (int k = 1; k < 5; k++) {
			line += piece[k] != piece[0] ? 0.25 : 0.0;
		}
	}
	float light = 1.0;
	if (cavity && piece[1] == piece[2] && piece[3] == piece[4] && piece[0] != 0) {
		float turn = normal[1].x - normal[2].x + normal[3].y - normal[4].y;
		float bend = max(abs(turn) - SAME, 0.0);
		light = turn > 0.0 ? 1.0 + 2.0 * er_bend(bend, 0.5 / max(ridge * ridge, 1e-4))
				: 1.0 - 2.0 * er_bend(bend, 0.7 / max(valley * valley, 1e-4));
		light = clamp(light, 0.0, 4.0);
	}
	if (line == 0.0 && light == 1.0) {
		discard;
	}
	// What's there, own light and air: its own times light, then the outline's black, as far off as the nearest of the
	// two pieces, over it
	vec3 air = vec3(0.0);
	vec3 line_air = vec3(0.0);
	if (er_fog_in_materials && er_fog_distance > 0.0) {
		float own = texture(er_depth, at[0]).r;
		if (own > 0.0) {
			air = er_fog_at(er_place(SCREEN_UV, own, INV_PROJECTION_MATRIX), INV_VIEW_MATRIX).air;
		}
		float nearest = own;
		for (int k = 1; k < 5 && line > 0.0; k++) {
			nearest = max(nearest, texture(er_depth, at[k]).r);
		}
		line_air = er_fog_at(er_place(SCREEN_UV, nearest, INV_PROJECTION_MATRIX), INV_VIEW_MATRIX).air;
	}
	float kept = light * (1.0 - line);
	ALBEDO = air * (1.0 - light) * (1.0 - line) + line_air * line;
	ALPHA = 1.0 - kept;
}
