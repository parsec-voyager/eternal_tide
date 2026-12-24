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

// The most copies looked at along a ray in one piece
const int STEPS = 48;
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
