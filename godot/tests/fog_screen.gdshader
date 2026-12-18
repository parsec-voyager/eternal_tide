// The scene's fog drawn over the whole screen from the depth buffer (fog.gdshaderinc's, which says how it goes): the
// Mac's till 17 December 2026, now tests/fog_match.gd's alone, which holds each material's own fog (the same include's
// er_material_fog()) against it. Of the picture's solid things: what's drawn after them (the floor's levels) isn't in the
// screen's texture, so the test draws this last, over them.
shader_type spatial;
render_mode unshaded, depth_draw_never, depth_test_disabled, cull_disabled, fog_disabled, shadows_disabled;

uniform sampler2D screen : hint_screen_texture, filter_nearest;
uniform sampler2D depth : hint_depth_texture, filter_nearest;
#include "res://fog.gdshaderinc"

void vertex() {
	// The whole screen, whatever the camera
	POSITION = vec4(VERTEX.xy, 1.0, 1.0);
}

void fragment() {
	vec3 surface = texture(screen, SCREEN_UV).rgb;
	float z = texture(depth, SCREEN_UV).r;
	if (z <= 0.0) {
		// Nothing drawn there (the depth is reversed: 0 is the far plane): the sky, as it is
		ALBEDO = surface;
	} else {
		vec4 view = INV_PROJECTION_MATRIX * vec4(SCREEN_UV * 2.0 - 1.0, z, 1.0);
		ErFog fog = er_fog_at(view.xyz / view.w, INV_VIEW_MATRIX);
		ALBEDO = surface * fog.left + fog.air;
	}
}
