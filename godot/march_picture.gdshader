shader_type spatial;
render_mode unshaded, cull_disabled, depth_draw_never, fog_disabled, shadows_disabled;
// A solid fractal's picture, drawn in fewer pixels than the view's (march_low.gdshaderinc), laid over the view: each
// pixel has what the picture has along its own ray, so a head that turned between the two sees nothing move. (Not by the
// pixel's place on the screen: a headset's system draws its view in a part of its picture, docs/quest.md. Nor by the
// view's own scaling_3d_scale, whose smaller picture that part doesn't fit in: Godot 4.7 then draws nothing.)
#include "res://march_axes.gdshaderinc"
#include "res://march_eyes.gdshaderinc"

uniform sampler2D picture : filter_linear, repeat_disable;
// Where the drone's camera is drawn (world)
uniform vec3 drawn_from;
// A test's: 3 draws how far the picture's ray is from the pixel's own, in the view's pixels over 16, 4 how far apart their
// eyes are, in drawn units times 10; in the red, the blue 1 to say so
uniform int show = 0;

// Where a pixel is in its eye's picture, and the way it looks (the map's axes)
varying vec3 seen;
varying vec3 way;

void vertex() {
	POSITION = vec4(VERTEX.xy, 1.0e-7, 1.0);
	way = corner_way(VERTEX.xy, INV_PROJECTION_MATRIX, INV_VIEW_MATRIX, EYE_OFFSET);
	seen = in_picture(VIEW_INDEX, way);
	if (!pictured(INV_PROJECTION_MATRIX, INV_VIEW_MATRIX, EYE_OFFSET, VIEW_INDEX)) {
		POSITION = vec4(2.0, 2.0, 2.0, 1.0);
	}
}

void fragment() {
	// (kept half of the picture's pixels in from the edge of the eye's own: past it is the other eye's)
	vec2 edge = 0.5 / vec2(textureSize(picture, 0)) * vec2(float(picture_eyes), 1.0);
	vec2 at = clamp(vec2(0.5, 0.5) + vec2(0.5, -0.5) * seen.xy / seen.z, edge, 1.0 - edge);
	vec3 light = textureLod(picture, vec2((at.x + float(VIEW_INDEX)) / float(picture_eyes), at.y), 0.0).rgb;
	if (show == 3) {
		vec3 own = normalize(way);
		light = vec3(length(light - own) / max(length(dFdx(own)), length(dFdy(own))) / 16.0, 0.0, 1.0);
	} else if (show == 4) {
		light = vec3(length(light - to_map((INV_VIEW_MATRIX * vec4(EYE_OFFSET, 1.0)).xyz - drawn_from)) * 10.0, 0.0, 1.0);
	}
	ALBEDO = light;
	ALPHA = 1.0;
}
