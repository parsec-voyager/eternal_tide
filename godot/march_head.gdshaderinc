// What the solid fractals' shaders share (march_bulb.gdshaderinc, march_folds.gdshaderinc): a fractal drawn by marching
// each pixel's ray through it, each step as long as nothing of it is nearer, over the whole view. Nothing is built and
// nothing kept: what's drawn depends on the frame's own numbers alone.
//
// Each frame the engine hands over the fractal about the drone's camera (its march module, whose docs say how a dive
// never runs out of digits, and what each was written from): balls about the camera, each SHELL_STEP times smaller than
// the one round it, each with a start of its own that the steps bigger than it are already in. A point is worked out in
// the smallest ball that holds it. The engine marches by the same numbers for the flight (View::meets()).
#include "res://tiny.gdshaderinc"
#include "res://fog.gdshaderinc"
#include "res://look.gdshaderinc"
#include "res://march_axes.gdshaderinc"

const int SHELLS = 8;
// A ray has met the fractal within this share of a pixel of it; what's finer than FINE of a pixel isn't told apart; a
// step goes RELAX times as far as it's clear, taken again without if what's clear at its end doesn't reach back to what
// was at its start; the most steps of a ray (one still under way then is all but along a surface: drawn as met). The
// engine's.
const float TOUCH = 0.5;
const float FINE = 1.0;
const float RELAX = 1.5;
const int MOST_STEPS = 160;

// Where the drone's camera is drawn (world), and how far the view goes
uniform vec3 drawn_from;
uniform float reach = 50000.0;
// The balls' starts: a point's offset turned (and moved, w) into the ball's own numbers, three rows a ball; and four
// numbers more a ball, each shader's own
uniform vec4 rows[24];
uniform vec4 shells[8];
uniform vec4 palette[4];
// A test's: 1 draws how many steps each ray took over 256, 2 the log2 of how far it went over 17 (0: it met nothing),
// each as its digits in 32nds: red, green, blue; 3 and 4, march_picture.gdshader's
uniform int show = 0;

// The smallest ball that holds a point
int shell_at(vec3 p) {
	return clamp(int(0.5 * log2(reach / max(length(p), TINY))), 0, SHELLS - 1);
}

// A place in the palette's round of colors (1: all the way round), each running into the next
vec3 palette_at(float turn) {
	float at = 4.0 * fract(turn);
	int from = int(at) & 3;
	return mix(palette[from].rgb, palette[(from + 1) & 3].rgb, smoothstep(0.0, 1.0, fract(at)));
}
