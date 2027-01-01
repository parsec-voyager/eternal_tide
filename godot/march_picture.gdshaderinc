// A solid fractal's picture, drawn in fewer pixels than the view's (march_low.gdshaderinc), laid over the view: each
// pixel has what the picture has along its own ray, so a head that turned between the two sees nothing move. (Not by the
// pixel's place on the screen: a headset's system draws its view in a part of its picture, docs/quest.md. Nor by the
// view's own scaling_3d_scale, whose smaller picture that part doesn't fit in: Godot 4.7 then draws nothing.)
#include "res://march_axes.gdshaderinc"
#include "res://march_eyes.gdshaderinc"

uniform sampler2D picture : filter_linear, repeat_disable;
#ifdef SMOOTH
// The corners between its pixels (march_corners.gdshaderinc): the view has the mean of the two
uniform sampler2D corners : filter_linear, repeat_disable;
#endif
// Where the drone's camera is drawn (world)
uniform vec3 drawn_from;
// A test's: 3 draws how far the picture's ray is from the pixel's own, in the view's pixels over 16, 4 how far apart their
// eyes are, in drawn units times 10; in the red, the blue 1 to say so
uniform int show = 0;

// The way a pixel looks (the map's axes)
varying vec3 way;

void vertex() {
	POSITION = vec4(VERTEX.xy, 1.0e-7, 1.0);
	way = corner_way(VERTEX.xy, INV_PROJECTION_MATRIX, INV_VIEW_MATRIX, EYE_OFFSET);
	if (!pictured(INV_PROJECTION_MATRIX, INV_VIEW_MATRIX, EYE_OFFSET, VIEW_INDEX)) {
		POSITION = vec4(2.0, 2.0, 2.0, 1.0);
	}
}

void fragment() {
	// (kept half a pixel in from the edge of the eye's own part of the picture: past it is the other eye's)
	vec2 each = picture_used / vec2(float(picture_eyes), 1.0);
	vec2 place = (0.5 + vec2(0.5, -0.5) * in_picture(VIEW_INDEX, way).xy) * each;
	vec2 at = clamp(place, vec2(0.5), each - 0.5);
	at.x += each.x * float(VIEW_INDEX);
	vec3 light = textureLod(picture, at / vec2(textureSize(picture, 0)), 0.0).rgb;
#ifdef SMOOTH
	// (past the outermost corners there's the picture alone)
	at = clamp(place - 0.5, vec2(0.5), each - 0.5);
	bool between = at == place - 0.5;
	at.x += each.x * float(VIEW_INDEX);
	vec3 beside = between ? textureLod(corners, at / vec2(textureSize(corners, 0)), 0.0).rgb : light;
#else
	vec3 beside = light;
#endif
	if (show == 3) {
		vec3 own = normalize(way);
		float off = max(length(light - own), length(beside - own));
		light = vec3(off / max(length(dFdx(own)), length(dFdy(own))) / 16.0, 0.0, 1.0);
	} else if (show == 4) {
		vec3 own = to_map((INV_VIEW_MATRIX * vec4(EYE_OFFSET, 1.0)).xyz - drawn_from);
		light = vec3(max(length(light - own), length(beside - own)) * 10.0, 0.0, 1.0);
	}
#ifdef SMOOTH
	else if (show == 0) {
		light = 0.5 * (light + beside);
	}
#endif
	ALBEDO = light;
	ALPHA = 1.0;
}
