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
// (copies_cube.gdshader and copies_tetra.gdshader have the shapes. What they #define is the kind's own:
// crates/godot/src/copies/cells.rs puts it in.)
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
// Pieces with their middle this near the sun, as the cosine of how far from it, are in its glow's narrow middle
const float BY_SUN = 0.95;
// What they have added to the number of their face (er_face_told())
const int BY_SUN_TOLD = 4;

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

// The fog over a piece (fog.gdshaderinc), worked out where its faces' corners are and not at each pixel, which was a
// twentieth of a frame: what it is there (ErMaterialFog's) and how much more for a ray that goes on inside for as far
// again as it is from the eye. Over a piece, 1/20 as big as it's far, that's right to within half of a color's 256
// steps; but not by the sun, whose glow is narrower than that. There each pixel works out its own (by_sun)
struct ErCornerFog {
	vec3 tint;
	vec3 tint_on;
	vec4 fog;
	vec4 fog_on;
};

ErCornerFog er_corner_fog(vec3 at, float on, vec3 eye_offset, mat4 inv_view) {
	ErMaterialFog er_here = er_material_fog(at, inv_view);
	ErMaterialFog er_there = er_material_fog(at + (at - eye_offset) * on, inv_view);
	return ErCornerFog(er_here.tint, (er_there.tint - er_here.tint) / on, er_here.fog, (er_there.fog - er_here.fog) / on);
}

bool er_by_sun(vec3 from_eye) {
	return dot(from_eye, er_sun_direction) > BY_SUN * length(from_eye) * length(er_sun_direction);
}

// Which of the piece's faces the ray comes in by, and whether the piece is by the sun, in one number
float er_face_told(int face, vec3 from_eye) {
	return float(face + (er_by_sun(from_eye) ? BY_SUN_TOLD : 0));
}

// Two colors in the place of one, each number to a two-thousandth of itself: far less than a step of a color's 256
uvec3 er_two_colors(vec3 one, vec3 other) {
	return uvec3(packHalf2x16(one.rg), packHalf2x16(vec2(one.b, other.b)), packHalf2x16(other.rg));
}

vec3 er_color_of(uvec3 two, bool first) {
	vec2 blue = unpackHalf2x16(two.y);
	return vec3(unpackHalf2x16(first ? two.x : two.z), first ? blue.x : blue.y);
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

// A pixel's share, 0 to 1, no two neighbors' alike: a copy is whole at fewer and fewer pixels as it nears, from all down
// to none, as evenly as one flies on. A pixel goes by the same share for all that its ray comes to, so what's there is
// the same however it's cut into pieces. (A test's picture, of how far off things are: the same for all, the middle)
float er_share(vec2 pixel) {
	return show == 0 ? fract(52.9829189 * fract(dot(floor(pixel), vec2(0.06711056, 0.00583715)))) : 0.5;
}

// Under what side a copy is whole at a pixel of that share, squared, over how far off it is, squared, factor being how
// many times as big as its own copies it is
float er_whole_below(float factor, float share) {
	float side = whole_pixels * thin;
	return side * side * pow(factor, 1.0 - 2.0 * share);
}

// The fewest levels of copies a piece that isn't whole itself is seen into by, wherever a ray goes in it: from
// er_seen_into(), the piece's alone, away being how far off it is, and the pixel's share
float er_seen_into(float away, float factor) {
	// (a hair under, so that rounding never makes it one too many: whether a copy is whole is asked of each)
	return 0.499 - log(whole_pixels * thin * (away + OUT)) / log(factor);
}

int er_least_levels(float seen_into, float share) {
	return max(int(floor(seen_into + share)), 1);
}
