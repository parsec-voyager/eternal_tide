shader_type spatial;
render_mode unshaded, depth_draw_always, cull_disabled, skip_vertex_transform, shadows_disabled;
//DEFINES
#ifndef FACTOR
#define FACTOR 3
#define KEPT 0x5140145
#define EMPTY 0x92
#endif
// The pieces of a copies map's kind that's nothing but smaller copies of itself on a lattice (the engine's
// copies/cells.rs: the Cantor cubes, the Sierpinski tetrahedron). An instance is a piece some 1/20 as big as it's far,
// drawn as the few faces of its whole shape that face the eye, and each pixel's ray is followed on from there through
// the lattice inside, to the first copy too small to be seen into: that's whole. Which copies those are goes by how far
// each is from the drone's camera and by nothing else, so the picture is the same whichever pieces were picked and
// whenever, and nothing in it moves as the eye comes nearer. Nor does a gap in it open at once: a copy a few pixels
// wide is seen through at more and more pixels until it's open (er_whole_below()), and as its own copies begin to be
// then, the finest of what there is to see is always about as fine.
//
// Two pieces are never in the same place, so along any ray one is behind all of the other: the depth of a piece's face
// sorts them, and nothing's written of how deep in it the ray went.
//
// An instance's transform has the piece's axes, as long as its side is, and its middle from the batch's eye, its custom
// data whose shade each of its walls has (Cell::walls). Everything's told in the piece's own axes and sides from here
// on.
//
// (copies_cube.gdshader and copies_tetra.gdshader have the shapes. FACTOR, KEPT and EMPTY are the kind's own:
// crates/godot/src/copies/cells.rs puts them in.)
#include "res://copies.gdshaderinc"

// Each face's color, and by its digit the shade a copy's walls are multiplied by (the last: none's), all linear, and
// what those shades are on average
uniform vec3 face_colors[6];
uniform vec3 shades[32];
uniform vec3 mean_shade = vec3(1.0);
// A copy with a side of so many pixels is whole at half of its own
uniform float whole_pixels = 6.0;

// On a screen Godot draws all that's solid twice, its depth first, and nearly all of a piece's cost is its pixels' ways
// through it. So there it's drawn as what may be seen through is: once, after the solid things. Not in a map that has
// others (ALONE, crates/godot/src/copies/cells.rs): the panel's Outlines and Cavity would draw theirs over it. The
// headset's renderer draws everything once as it is
#if defined(ALONE) && CURRENT_RENDERER == RENDERER_FORWARD_PLUS
#define DRAWN_ONCE
#endif

// The most gaps a ray crosses in one piece, and the copies it's seen into there
const int STEPS = 48;
// How far on along each axis a ray is taken to be of where it is, in sides of its piece: where it comes to a gap's end
// it's past it, however its number is rounded
const float OVER = 1.0e-5;
// Farther along a ray than anything
const float NEVER = 1.0e20;
// A wall's own color comes in, from the mean of those about it, as the side of the piece whose wall it is goes from so
// many pixels to so many: specks of three colors a pixel each are what they are together, and don't sparkle
const float MEAN_BELOW = 1.0;
const float OWN_FROM = 5.0;
// No piece's number for the panel's Outlines and Cavity (lines.gd): a line is as wide as the specks, and round each gap
// just coming in it was a black dot
const float NO_LINES = 0.0;
// How far a piece reaches from its middle, in sides
const float OUT = 0.8661;

// The eye the picture's drawn from, from the drone's camera, in the batch's units
vec3 er_eye(mat4 inv_view, vec3 eye_offset) {
	return ((inv_view * vec4(eye_offset, 1.0)).xyz - drawn_from) / drawn_unit;
}

// Whether a piece with its middle there from the drone's camera isn't in the picture
bool er_out_of_view(vec3 middle, float size, vec3 eye, mat4 view, mat4 projection, vec3 eye_offset) {
	if (length(middle) - OUT * size > reach) {
		return true;
	}
	vec3 at = mat3(view) * (drawn_unit * (middle - eye)) + eye_offset;
	return past_the_view(at, at, vec2(1.001 * OUT * size * drawn_unit), projection);
}

// The digit of the piece whose wall a face of this one is
int er_wall(vec2 told, int face) {
	int code = int((face < 3 ? told.x : told.y) + 0.5);
	return (code >> (5 * (face % 3))) & 31;
}

// A wall's color, own being its face's as lit and side the side of the piece it's of, how far off that is squared
vec3 er_wall_color(vec3 own, vec3 shade, vec3 mean, float side, float away) {
	return mix(mean, own * shade, smoothstep(MEAN_BELOW * MEAN_BELOW, OWN_FROM * OWN_FROM, side * side / (thin * thin * away)));
}

// Under what side a copy is whole at a pixel, squared, over how far off it is, squared, factor being how many times as
// big as its own copies it is: as it nears it's whole at fewer and fewer pixels, from all down to none, as evenly as
// one flies on. A pixel goes by the same share for all that its ray comes to, so what's there is the same however it's
// cut into pieces. (A test's picture, of how far off things are: the same side for all)
float er_whole_below(float factor, vec2 pixel) {
	float share = fract(52.9829189 * fract(dot(floor(pixel), vec2(0.06711056, 0.00583715))));
	float side = whole_pixels * thin;
	return side * side * (show == 0 ? pow(factor, 1.0 - 2.0 * share) : 1.0);
}

// The fewest levels of copies a piece is seen into by at a pixel where it isn't whole itself, whole_below being
// er_whole_below() and away how far off the piece is, squared: one level fewer is whole nowhere in it
int er_least_levels(float whole_below, float away, float factor) {
	float farthest = sqrt(away) + OUT;
	// (a hair under, so that rounding never makes it one too many: whether a copy is whole is asked of each)
	return max(int(floor(-0.5 * log(whole_below * farthest * farthest) / log(factor) - 1.0e-3)) + 1, 1);
}


const float F = float(FACTOR);

varying flat vec3 eye_in;
varying flat vec3 camera_in;
varying vec3 enters;
varying flat vec3 across;
varying flat vec2 walls;
varying flat mat3 lit_low;
varying flat mat3 lit_high;

void vertex() {
	mat3 own = mat3(MODEL_MATRIX);
	float size = length(own[0]);
	vec3 eye = er_eye(INV_VIEW_MATRIX, EYE_OFFSET);
	vec3 middle = MODEL_MATRIX[3].xyz - gone;
	mat3 axes = mat3(own[0] / size, own[1] / size, own[2] / size);
	eye_in = ((eye - middle) * axes) / size;
	camera_in = (-middle * axes) / size;
	vec3 toward = mix(vec3(-1.0), vec3(1.0), greaterThanEqual(eye_in, vec3(0.0)));
	int face = VERTEX_ID / 4;
	across = vec3(equal(ivec3(face), ivec3(0, 1, 2)));
	enters = VERTEX * toward;
	walls = INSTANCE_CUSTOM.xy;
	if (dot(abs(eye_in), across) <= 0.5 || er_out_of_view(middle, size, eye, VIEW_MATRIX, PROJECTION_MATRIX, EYE_OFFSET)) {
		VERTEX = vec3(0.0);
	} else {
		VERTEX = mat3(VIEW_MATRIX) * (drawn_unit * (middle - eye + own * enters)) + EYE_OFFSET;
	}
	VERTEX = vec3(0.0);
	for (int k = 0; k < 3; k++) {
		lit_low[k] = er_look(face_colors[2 * k], -axes[k], mat4(1.0));
		lit_high[k] = er_look(face_colors[2 * k + 1], axes[k], mat4(1.0));
	}
}

vec3 er_most(vec3 t) {
	return t.x >= t.y && t.x >= t.z ? vec3(1.0, 0.0, 0.0) : t.y >= t.z ? vec3(0.0, 1.0, 0.0) : vec3(0.0, 0.0, 1.0);
}


const int DEEPEST = 8;

void fragment() {
	if (enters.x < 10.0) { discard; }
	ALBEDO = vec3(1.0);
	ALPHA = 1.0;
}
