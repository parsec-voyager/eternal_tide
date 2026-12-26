"""How a map made of copies (copies.py) is drawn: its shaders, and the light its walls have in each of the 3D view's
modes.

A map's pieces come from the engine (the core's CopiesMap.pick()): some thousands, each about 1/20 as big as it's far
from the eye, and each a cube or a tetrahedron on the outside. Only its outside is drawn, the faces that face the eye;
every pixel's ray then goes on inside the piece, through the lattice of its copies, to the first copy too small to be
seen into, which is whole. Which copies those are goes by how far off each is and by nothing else, so nothing drawn
tells which pieces were picked, or when, and nothing in the map moves or changes shape as the drone comes nearer: a copy
a few pixels wide is seen through at more and more of its pixels until it's open, that's all.

These are the shaders the game draws the same maps by (godot/copies_cube.gdshader, copies_tetra.gdshader and
copies_cells.gdshaderinc, where each step is explained), in Blender's GLSL: a change to how a map looks belongs in both.
What's different here: every view is picked for its own eye, so the eye and the drone's camera are one; the pieces come
in a texture, 4 texels each; and the walls have the light of the view's mode (light_rows()):
- Solid: Workbench's own, worked out at a piece's corners as Workbench does at a pixel: the studio light the view has
  (World Space Lighting and its rotation too), a MatCap, or flat. Cavity and Outline aren't drawn on these walls: a line
  would be as wide as the specks they're made of.
- Rendered and Material Preview: the Fog_look materials' (tools/fog_look.py), the MatCap times the sun's light.
Rendered's fog is those materials' too, each channel fading by its own distance (solid_sky.fog_look()); Solid's is the
one Solid mode's other meshes have, what solid_sky.py's layers come to. In both the sky's light builds up in front, here
with its glow round the sun (tools/sky.py), so what's far enough is the sky. """
import math
import re

import numpy as np

from . import solid_sky

# Pieces in a row of their texture, 4 texels each
ACROSS = 256
# Corners a piece has, of either shape: three faces of four, or four of three
CORNERS = 12
# The shades a kind has room for: a digit each, and the last none's (the engine's PLAIN_WALL)
SHADES = 32
# The view's uniform rows (view_rows()), after the matrix
ROWS = ("uEye", "uRight", "uUp", "uBack", "uSun", "uSunColor", "uFog", "uExtinction", "uAirlight", "uAmbient",
        *(f"uLight{i}" for i in range(4)), *(f"uDiffuse{i}" for i in range(4)), *(f"uSpecular{i}" for i in range(4)))
# What lights the walls (uUp.w)
SOFT, STUDIO, MATCAP, FLAT = range(4)
# Workbench's roughness for a mesh colored by its color attribute, which is all of a material it has then: 0.4, whose
# square root its shaders take, kept in 5 bits
ROUGHNESS = math.floor(math.sqrt(0.4) * 31) / 31
# The share of a wall's own light left where the sun's disc starts showing through the fog, and where it's whole
DISC_FROM, DISC_WHOLE = 0.02, 0.002
# The MatCap of the Rendered look (tools/fog_look.py's)
LOOK_MATCAP = "basic_bright.exr"

HEAD = """
#define PIECE_SIDE_OUT 0.8661
#define STEPS 48
#define OVER 1.0e-5
#define NEVER 1.0e20
#define TINY 1.0e-12
#define MEAN_BELOW 1.0
#define OWN_FROM 5.0

float outPlace(vec3 x)
{
    return PIECE_SIDE_OUT * length(x);
}
"""

# The light a face has, by the way it faces and the way to the eye (both unit vectors in the map's axes): what it sends
# back of its own color, and its highlight apart, which no copy's shade darkens
LIGHT = """
// Workbench's own reciprocal, right to a tenth
float roughRcp(float x)
{
    return intBitsToFloat(0x7eef370b - floatBitsToInt(x));
}

float wrapped(float facing, float wrap)
{
    return clamp((facing + wrap) * roughRcp((wrap + 1.0) * (wrap + 1.0)), 0.0, 1.0);
}

// One studio light's part, on a wall that sends back all of it: spread evenly (added to diffuse) and as a highlight
void studioLight(vec4 light, vec3 color, vec3 shine, vec3 n, vec3 toEye, inout vec3 diffuse, inout vec3 specular)
{
    diffuse += wrapped(dot(light.xyz, n), light.w) * color;
    float angle = clamp(dot(normalize(light.xyz + toEye), n), 0.0, 1.0);
    float sharp = exp2(10.0 * (1.0 - ROUGHNESS) * (1.0 - light.w) + 1.0);
    float spot = pow(angle, sharp) * clamp(dot(light.xyz, n), 0.0, 1.0) * (sharp * 0.125 + 1.0);
    float around = wrapped(dot(light.xyz, 2.0 * dot(toEye, n) * n - toEye), mix(light.w, 1.0, ROUGHNESS));
    specular += mix(spot, around, light.w * light.w) * shine;
}

vec3 studioLit(vec3 color, vec3 n, vec3 toEye, out vec3 shine)
{
    shine = vec3(0.0);
    vec3 diffuse = uAmbient.rgb;
    vec3 specular = uAmbient.rgb;
    studioLight(uLight0, uDiffuse0.rgb, uSpecular0.rgb, n, toEye, diffuse, specular);
    studioLight(uLight1, uDiffuse1.rgb, uSpecular1.rgb, n, toEye, diffuse, specular);
    studioLight(uLight2, uDiffuse2.rgb, uSpecular2.rgb, n, toEye, diffuse, specular);
    studioLight(uLight3, uDiffuse3.rgb, uSpecular3.rgb, n, toEye, diffuse, specular);
    if (uBack.w < 0.5) {
        return color * diffuse;
    }
    float share = mix(0.05, 1.0, exp2(-8.35 * clamp(dot(n, toEye), 0.0, 1.0)) * (1.0 - ROUGHNESS));
    shine = specular * share;
    return color * diffuse * (1.0 - share);
}

// A texel between texels: a MatCap's
vec3 smoothly(sampler2D image, vec2 uv)
{
    ivec2 size = textureSize(image, 0);
    vec2 at = clamp(uv, 0.0, 1.0) * vec2(size) - 0.5;
    ivec2 low = ivec2(floor(at));
    vec2 on = at - floor(at);
    ivec2 most = size - 1;
    vec3 a = texelFetch(image, clamp(low, ivec2(0), most), 0).rgb;
    vec3 b = texelFetch(image, clamp(low + ivec2(1, 0), ivec2(0), most), 0).rgb;
    vec3 c = texelFetch(image, clamp(low + ivec2(0, 1), ivec2(0), most), 0).rgb;
    vec3 d = texelFetch(image, clamp(low + ivec2(1, 1), ivec2(0), most), 0).rgb;
    return mix(mix(a, b, on.x), mix(c, d, on.x), on.y);
}

vec3 lit(vec3 color, vec3 n, vec3 toEye, out vec3 shine)
{
    shine = vec3(0.0);
    if (uUp.w > 2.5) {
        return color;
    }
    vec3 seen = vec3(dot(n, uRight.xyz), dot(n, uUp.xyz), dot(n, uBack.xyz));
    if (uUp.w > 1.5) {
        // (Workbench's: by the normal in a frame about the line of sight, not the camera's own axes)
        vec3 eye = vec3(dot(toEye, uRight.xyz), dot(toEye, uUp.xyz), dot(toEye, uBack.xyz));
        float a = 1.0 / (1.0 + eye.z);
        float b = -eye.x * eye.y * a;
        vec2 uv = 0.5 + 0.496 * vec2(dot(vec3(1.0 - eye.x * eye.x * a, b, -eye.x), seen),
                                     dot(vec3(b, 1.0 - eye.y * eye.y * a, -eye.y), seen));
        shine = uBack.w * smoothly(matcapSpecular, uv);
        return color * smoothly(matcapDiffuse, uv);
    }
    if (uUp.w > 0.5) {
        return studioLit(color, n, toEye, shine);
    }
    vec3 sun = 1.0 - uSun.w + 4.0 * uSun.w * max(dot(n, uSun.xyz), 0.0) * uSunColor.rgb;
    return color * smoothly(matcapDiffuse, 0.5 + 0.5 * seen.xy) * sun;
}
"""

VERTEX_HEAD = """
vec4 pieceTexel(int piece, int which)
{
    return texelFetch(pieces, ivec2(4 * (piece % ACROSS) + which, piece / ACROSS), 0);
}
"""

CUBE_VERTEX = """
void main()
{
    int piece = int(place) / CORNERS;
    int corner = int(place) % CORNERS;
    int face = corner / 4;
    int turn = corner % 4;
    vec4 x = pieceTexel(piece, 0);
    vec4 y = pieceTexel(piece, 1);
    vec4 z = pieceTexel(piece, 2);
    vec3 middle = pieceTexel(piece, 3).xyz - uEye.xyz;
    float size = length(x.xyz);
    vec3 ax = x.xyz / size;
    vec3 ay = y.xyz / size;
    vec3 az = z.xyz / size;
    eyeIn = -vec3(dot(middle, ax), dot(middle, ay), dot(middle, az)) / size;
    // Three faces of four corners: the three that face the eye
    vec3 toward = vec3(eyeIn.x >= 0.0 ? 1.0 : -1.0, eyeIn.y >= 0.0 ? 1.0 : -1.0, eyeIn.z >= 0.0 ? 1.0 : -1.0);
    float a = turn == 0 || turn == 3 ? -0.5 : 0.5;
    float b = turn < 2 ? -0.5 : 0.5;
    enters = (face == 0 ? vec3(0.5, a, b) : face == 1 ? vec3(b, 0.5, a) : vec3(a, b, 0.5)) * toward;
    float aside = face == 0 ? abs(eyeIn.x) : face == 1 ? abs(eyeIn.y) : abs(eyeIn.z);
    fromEye = middle + x.xyz * enters.x + y.xyz * enters.y + z.xyz * enters.z;
    told = vec4(x.w, y.w, seenInto(length(eyeIn), FACTOR), float(face));
    vec3 toEye = -normalize(fromEye);
    lit0 = lit(kindRow(0).rgb, -ax, toEye, shine0);
    lit1 = lit(kindRow(1).rgb, ax, toEye, shine1);
    lit2 = lit(kindRow(2).rgb, -ay, toEye, shine2);
    lit3 = lit(kindRow(3).rgb, ay, toEye, shine3);
    lit4 = lit(kindRow(4).rgb, -az, toEye, shine4);
    lit5 = lit(kindRow(5).rgb, az, toEye, shine5);
    gl_Position = uViewProjection * vec4(fromEye, 1.0);
    if (aside <= 0.5 || length(middle) - PIECE_SIDE_OUT * size > uEye.w) {
        // (all of its corners at one place: nothing)
        gl_Position = vec4(0.0, 0.0, 2.0, 1.0);
    }
}
"""

TETRA_VERTEX = """
void main()
{
    int piece = int(place) / CORNERS;
    int corner = int(place) % CORNERS;
    int face = corner / 3;
    int turn = corner % 3;
    vec4 x = pieceTexel(piece, 0);
    vec4 y = pieceTexel(piece, 1);
    vec4 z = pieceTexel(piece, 2);
    vec3 middle = pieceTexel(piece, 3).xyz - uEye.xyz;
    float size = length(x.xyz);
    vec3 ax = x.xyz / size;
    vec3 ay = y.xyz / size;
    vec3 az = z.xyz / size;
    cameraIn = -vec3(dot(middle, ax), dot(middle, ay), dot(middle, az)) / size;
    eyeIn = 0.25 + vec4(dot(cameraIn, cornerAt(0)), dot(cameraIn, cornerAt(1)), dot(cameraIn, cornerAt(2)),
                        dot(cameraIn, cornerAt(3)));
    // Each face's three corners in turn: all but the one it's across from
    int which = turn < face ? turn : turn + 1;
    vec3 at = cornerAt(which);
    enters = vec4(which == 0 ? 1.0 : 0.0, which == 1 ? 1.0 : 0.0, which == 2 ? 1.0 : 0.0, which == 3 ? 1.0 : 0.0);
    float inside = face == 0 ? eyeIn.x : face == 1 ? eyeIn.y : face == 2 ? eyeIn.z : eyeIn.w;
    fromEye = middle + x.xyz * at.x + y.xyz * at.y + z.xyz * at.z;
    told = vec4(x.w, y.w, seenInto(length(cameraIn), 2.0), float(face));
    vec3 toEye = -normalize(fromEye);
    mat3 axes = mat3(ax, ay, az);
    lit0 = lit(kindRow(0).rgb, axes * cornerAt(0) * -OUTWARD, toEye, shine0);
    lit1 = lit(kindRow(1).rgb, axes * cornerAt(1) * -OUTWARD, toEye, shine1);
    lit2 = lit(kindRow(2).rgb, axes * cornerAt(2) * -OUTWARD, toEye, shine2);
    lit3 = lit(kindRow(3).rgb, axes * cornerAt(3) * -OUTWARD, toEye, shine3);
    gl_Position = uViewProjection * vec4(fromEye, 1.0);
    if (inside >= 0.0 || length(middle) - PIECE_SIDE_OUT * size > uEye.w) {
        gl_Position = vec4(0.0, 0.0, 2.0, 1.0);
    }
}
"""

# What both shapes' pieces are seen by: how big a copy is on screen, and which are whole
SEEN = """
// The fewest levels of copies a piece is seen into by, wherever a ray goes in it, less a pixel's share: away, how far
// off it is in its sides. (A hair under, so that rounding never makes it one too many: whether a copy is whole is asked
// of each)
float seenInto(float away, float factor)
{
    return 0.499 - log(WHOLE_PIXELS * uRight.w * (away + PIECE_SIDE_OUT)) / log(factor);
}
"""

FRAGMENT_HEAD = """
// A pixel's share, 0 to 1, no two neighbors' alike: a copy is whole at fewer and fewer of its pixels as it nears
float pixelShare()
{
#if CHECK
    return 0.5;
#else
    return fract(52.9829189 * fract(dot(floor(gl_FragCoord.xy), vec2(0.06711056, 0.00583715))));
#endif
}

// Under what side a copy is whole at a pixel of that share, squared, over how far off it is, squared
float wholeBelow(float factor, float share)
{
    float side = WHOLE_PIXELS * uRight.w;
    return side * side * pow(factor, 1.0 - 2.0 * share);
}

int leastLevels(float into, float share)
{
    return max(int(floor(into + share)), 1);
}

// The digit of the piece whose wall a face of this one is
int wallOf(int face)
{
    int code = int((face < 3 ? told.x : told.y) + 0.5);
    return (code >> (5 * (face % 3))) & 31;
}

// A wall's color: its own from a few pixels on, below that what those about it are together, which doesn't sparkle.
// side: that of the piece whose wall it is; away: how far off that is, squared
vec3 wallColor(vec3 own, vec3 mean, float side, float away)
{
    float pixels = side * side / (uRight.w * uRight.w * away);
    return mix(mean, own, smoothstep(MEAN_BELOW * MEAN_BELOW, OWN_FROM * OWN_FROM, pixels));
}

// A linear color as an add-on has to draw it for the screen to show it as it does a mesh: Blender lays what add-ons
// draw over its own picture by a plain power of 2.2, which is up to 6 of 255 off sRGB where it's dark
vec3 overlaid(vec3 color)
{
    vec3 x = max(color, 0.0);
    vec3 screen = mix(12.92 * x, 1.055 * pow(x, vec3(1.0 / 2.4)) - 0.055, step(0.0031308, x));
    return pow(screen, vec3(2.2));
}

// A color at from the eye, through the fog, as the screen takes it. uAmbient.w: the distance all three channels fade at
// in Solid mode, 0 for each at its own
vec3 fogged(vec3 color, vec3 at)
{
    if (!(uFog.w > 0.0)) {
        return overlaid(color);
    }
    float d = length(at);
    vec3 left = exp(-d / (uExtinction.rgb * uFog.w));
    vec3 sky = uFog.rgb;
    if (uSunColor.w > 0.5) {
        float f = dot(at, uSun.xyz) / max(d, TINY);
        float seen = max(left.r, max(left.g, left.b));
        float disc = smoothstep(uExtinction.w, uAirlight.w, f) * smoothstep(-DISC_FROM, -DISC_WHOLE, -seen);
        sky += (GLOW_SUM + SUN_BRIGHTNESS * disc) * uSunColor.rgb;
    }
    sky *= 1.0 - exp(-d / (uAirlight.rgb * uFog.w));
    if (uAmbient.w > 0.0) {
        // (as the overlay's layers: solid_sky.fog_layers(). None gives more light than it covers)
        float faded = exp(-d / (uAmbient.w * uFog.w));
        return overlaid(color) * faded + min(MEAN_SURFACE * max(left - faded, 0.0) + sky, 1.0 - faded);
    }
    return overlaid(color * left + sky);
}
"""

CUBE_FRAGMENT = """
#define F float(FACTOR)
#define ALONG float(CELLS)

float many(int level)
{
    return level == 0 ? 1.0 : level == 1 ? F : level == 2 ? F * F : level == 3 ? F * F * F : F * F * F * F;
}

// Which of three is the most, as a 1 there
vec3 mostOf(vec3 t)
{
    return t.x >= t.y && t.x >= t.z ? vec3(1.0, 0.0, 0.0) : t.y >= t.z ? vec3(0.0, 1.0, 0.0) : vec3(0.0, 0.0, 1.0);
}

// The cells along each axis that aren't in a gap, a bit each, for a ray that goes up those axes (1 there)
uvec3 thereAt(int level, vec3 up)
{
    uvec3 high = THERE_UP;
    uvec3 low = THERE_DOWN;
    return uvec3(up.x > 0.5 ? high.x : low.x, up.y > 0.5 ? high.y : low.y, up.z > 0.5 ? high.z : low.z);
}

// Which place in the copy that holds it a copy is at that's one of so many along the piece's side: its digit
int placeOf(vec3 at, vec3 toward, float count)
{
    vec3 index = floor(((at - 0.5) * toward + 0.5) * count);
    vec3 digit = index - F * floor((index + 0.5) / F);
    return int(dot(digit, vec3(F * F, F, 1.0)) + 0.5);
}

void main()
{
    // The ray: from where it comes in, by so many times as far as that is from the eye. From here on each axis is taken
    // the way the ray goes along it, from the end it comes from (0) to the other (1)
    int face = int(told.w + 0.5);
    vec3 across = vec3(face == 0 ? 1.0 : 0.0, face == 1 ? 1.0 : 0.0, face == 2 ? 1.0 : 0.0);
    vec3 start = mix(enters, sign(enters) * 0.5, across);
    vec3 way = start - eyeIn;
    vec3 up = vec3(way.x >= 0.0 ? 1.0 : 0.0, way.y >= 0.0 ? 1.0 : 0.0, way.z >= 0.0 ? 1.0 : 0.0);
    vec3 toward = 2.0 * up - 1.0;
    vec3 speed = max(abs(way), vec3(TINY));
    vec3 slope = 1.0 / speed;
    vec3 from = start * toward + 0.5;
    vec3 eye = eyeIn * toward + 0.5;
    // How far along it is, that place (a hair on: OVER), and across which axis it came there (a 1 there)
    float along = 0.0;
    vec3 at = from + OVER;
    vec3 axis = across;
    // How far off the copy it's in is, squared
    float away = dot(eyeIn, eyeIn);
    float share = pixelShare();
    float below = wholeBelow(F, share);
    bool whole = 1.0 < below * away;
    if (!whole) {
        // How many levels of copies it's seen into there
        int least = min(leastLevels(told.z, share), LEVELS);
        int level = least;
        uvec3 there = thereAt(level, up);
        // Where it's out of the copy that's seen into by more levels than that, and across which axis
        float until = NEVER;
        vec3 untilAxis = across;
        for (int i = 0; i < STEPS; i++) {
            at = from + OVER + along * speed;
            if (max(at.x, max(at.y, at.z)) >= 1.0) {
                break;
            }
            uvec3 cell = uvec3(at * ALONG);
            // (one at a time: Blender's Metal has findLSB of a number alone)
            uvec3 ahead = there >> cell;
            uvec3 gaps = uvec3(findLSB(ahead.x), findLSB(ahead.y), findLSB(ahead.z));
            bool through = (gaps.x | gaps.y | gaps.z) != 0u;
            vec3 outBy = axis;
            float next = along;
            if (through) {
                // In gaps: on to the end of the last of them
                vec3 gap = vec3(gaps.x != 0u ? 1.0 : 0.0, gaps.y != 0u ? 1.0 : 0.0, gaps.z != 0u ? 1.0 : 0.0);
                vec3 ends = (vec3(cell + gaps) / ALONG - from) * slope * gap;
                outBy = mostOf(ends);
                next = max(along, dot(ends, outBy));
            }
#ifdef HOLES
            // (or in a place there's nothing at, though there is in its slabs: out of the biggest such)
            for (int k = 1; k <= level && !through; k++) {
                if (((KEPT >> placeOf(at, toward, many(k))) & 1) == 0) {
                    vec3 ends = ((floor(at * many(k)) + 1.0) / many(k) - from) * slope;
                    outBy = mostOf(-ends);
                    next = max(along, dot(ends, outBy));
                    through = true;
                }
            }
#endif
            if (through) {
                along = next;
                axis = outBy;
                if (along > until) {
                    along = until;
                    axis = untilAxis;
                    until = NEVER;
                    level = least;
                    there = thereAt(level, up);
                }
                continue;
            }
            // In a copy, that's whole or seen into by a level more
            float count = many(level);
            vec3 low = floor(at * count);
            vec3 middle = (low + 0.5) / count - eye;
            away = dot(middle, middle);
            whole = level == LEVELS || 1.0 < below * away * count * count;
            if (whole) {
                break;
            }
            vec3 ends = ((low + 1.0) / count - from) * slope;
            untilAxis = mostOf(-ends);
            until = dot(ends, untilAxis);
            level++;
            there = thereAt(level, up);
        }
    }
    if (!whole) {
        discard;
        return;
    }
    // Whose wall it met: that of the biggest copy that begins there, by its side and digit; or the piece's own
    float begins = floor(dot(at, axis) * ALONG);
    int wallLevel = LEVELS;
    bool on = true;
    for (int k = 0; k < LEVELS; k++) {
        begins /= F;
        on = on && fract(begins + 0.01) < 0.1;
        wallLevel -= on ? 1 : 0;
    }
    int wall = wallOf(int(dot(axis, vec3(0.0, 2.0, 4.0)) + 0.5) + (dot(toward, axis) > 0.0 ? 0 : 1));
    float wallSide = 1.0;
    if (wallLevel > 0) {
        wall = placeOf(at, toward, many(wallLevel));
        wallSide = 1.0 / many(wallLevel);
    }
    // The faces it can meet, and what they are together along it
    vec3 litX = up.x > 0.5 ? lit0 : lit1;
    vec3 litY = up.y > 0.5 ? lit2 : lit3;
    vec3 litZ = up.z > 0.5 ? lit4 : lit5;
    vec3 shineX = up.x > 0.5 ? shine0 : shine1;
    vec3 shineY = up.y > 0.5 ? shine2 : shine3;
    vec3 shineZ = up.z > 0.5 ? shine4 : shine5;
    vec3 weights = speed / dot(speed, vec3(1.0));
    vec3 mean = (litX * weights.x + litY * weights.y + litZ * weights.z) * MEAN_SHADE
        + shineX * weights.x + shineY * weights.y + shineZ * weights.z;
    vec3 own = (litX * axis.x + litY * axis.y + litZ * axis.z) * kindRow(6 + wall).rgb
        + shineX * axis.x + shineY * axis.y + shineZ * axis.z;
    vec3 seen = fromEye * (1.0 + along);
#if CHECK
    fragColor = vec4(length(seen), 0.0, 0.0, 1.0);
#else
    fragColor = vec4(fogged(wallColor(own, mean, wallSide, away), seen), 1.0);
#endif
}
"""

# The tetrahedron's corners, each as far from the middle as a unit cube's
TETRA_CORNERS = """
#define OUTWARD 1.1547005383792515

vec3 cornerAt(int k)
{
    return k == 0 ? vec3(-0.5, -0.5, -0.5) : k == 1 ? vec3(0.5, 0.5, -0.5)
        : k == 2 ? vec3(0.5, -0.5, 0.5) : vec3(-0.5, 0.5, 0.5);
}
"""

TETRA_FRAGMENT = """
// Which of four is the least
int leastOf(vec4 t)
{
    int a = t.x <= t.y ? 0 : 1;
    int b = t.z <= t.w ? 2 : 3;
    return min(t.x, t.y) <= min(t.z, t.w) ? a : b;
}

float partOf(vec4 v, int k)
{
    return k == 0 ? v.x : k == 1 ? v.y : k == 2 ? v.z : v.w;
}

void main()
{
    // A place in a tetrahedron is told by four numbers that come to 1, how much of it is each corner's. The copy at a
    // corner is where that's over a half, so in twos the first digit of one of the four is 1 there and the others' are
    // 0; in the copy at one of its own corners the second digits are so, and on. Where all four have a 0 is a gap. The
    // ray: from where it comes into the piece, by so many times as far as that is from the eye
    int face = int(told.w + 0.5);
    vec4 start = vec4(face == 0 ? 0.0 : enters.x, face == 1 ? 0.0 : enters.y, face == 2 ? 0.0 : enters.z,
                      face == 3 ? 0.0 : enters.w);
    vec4 way = start - eyeIn;
    vec4 on = vec4(way.x > 0.0 ? 1.0 : 0.0, way.y > 0.0 ? 1.0 : 0.0, way.z > 0.0 ? 1.0 : 0.0, way.w > 0.0 ? 1.0 : 0.0);
    vec4 slope = 1.0 / max(abs(way), vec4(TINY));
    vec4 from = start + (2.0 * on - 1.0) * OVER;
    // How far along it is (face: the one it came there by), and whose wall that is: its side and corner
    float along = 0.0;
    int wall = wallOf(face);
    float wallSide = 1.0;
    // How far off the copy it's in is, squared
    float away = dot(cameraIn, cameraIn);
    float share = pixelShare();
    float below = wholeBelow(2.0, share);
    bool whole = 1.0 < below * away;
    if (!whole) {
        // How many copies fit along a side at the last level it's seen into there
        int least = 1 << leastLevels(told.z, share);
        int count = least;
        // Where it's out of the copy that's seen into by more levels than that, and by which face
        float until = NEVER;
        int untilFace = face;
        for (int i = 0; i < STEPS; i++) {
            vec4 at = from + along * way;
            if (min(min(at.x, at.y), min(at.z, at.w)) < 0.0) {
                break;
            }
            // All the levels at once, a digit each: the first at which none of the four has a 1
            ivec4 places = ivec4(at * float(count));
            int gap = ~(places.x | places.y | places.z | places.w) & (count - 1);
            bool through = gap != 0;
#if KEPT != 15
            // (or where the one that has it is a corner there's nothing at, if that's sooner: out of that copy)
            int nothing = (places.x * (~KEPT & 1) | places.y * ((~KEPT >> 1) & 1) | places.z * ((~KEPT >> 2) & 1)
                           | places.w * ((~KEPT >> 3) & 1)) & (count - 1);
            through = through && gap > nothing;
            gap = max(gap, nothing);
#endif
            int digit = gap == 0 ? 0 : findMSB(gap);
            float side = float(1 << digit) / float(count);
            vec4 low = vec4(places.x >> digit, places.y >> digit, places.z >> digit, places.w >> digit) * side;
            if (gap == 0) {
                // In a copy, that's whole or seen into by a level more
                vec3 middle = low.x * cornerAt(0) + low.y * cornerAt(1) + low.z * cornerAt(2) + low.w * cornerAt(3)
                    - cameraIn;
                away = dot(middle, middle);
                whole = side * side < below * away;
                if (whole) {
                    break;
                }
            }
            // Out of it by a face; or if it's a gap, into the copy at a corner by its face there
            vec4 ahead = through ? low + side - at : vec4(NEVER);
            vec4 ends = (mix(at - low, ahead, on) + OVER) * slope;
            int outBy = leastOf(ends);
            float next = along + partOf(ends, outBy);
            if (gap == 0) {
                until = next;
                untilFace = outBy;
                count *= 2;
                continue;
            }
            along = min(next, until);
            face = next > until ? untilFace : outBy;
            if (next > until) {
                until = NEVER;
                count = least;
            } else if (partOf(on, face) > 0.5) {
                wall = face;
                wallSide = side;
            }
        }
    }
    if (!whole) {
        discard;
        return;
    }
    // (what the faces it can meet are together along it)
    vec4 weights = max(way, vec4(0.0));
    weights /= max(dot(weights, vec4(1.0)), TINY);
    vec3 mean = (lit0 * weights.x + lit1 * weights.y + lit2 * weights.z + lit3 * weights.w) * MEAN_SHADE
        + shine0 * weights.x + shine1 * weights.y + shine2 * weights.z + shine3 * weights.w;
    vec3 own = (face == 0 ? lit0 : face == 1 ? lit1 : face == 2 ? lit2 : lit3) * kindRow(6 + wall).rgb
        + (face == 0 ? shine0 : face == 1 ? shine1 : face == 2 ? shine2 : shine3);
    vec3 seen = fromEye * (1.0 + along);
#if CHECK
    fragColor = vec4(length(seen), 0.0, 0.0, 1.0);
#else
    fragColor = vec4(fogged(wallColor(own, mean, wallSide, away), seen), 1.0);
#endif
}
"""


def lattice(defines):
    """A kind's lattice, the engine's #defines for the game's shader (Whole::defines()), as pairs for this one's: the
    slabs that are there at each level (UP and DOWN), arrays there, are a choice by the level here, as a constant array
    outside a function isn't something Blender's Metal takes"""
    pairs = []
    for line in defines.splitlines():
        _define, name, *value = line.split(None, 2)
        value = value[0] if value else ""
        if name in ("UP", "DOWN"):
            levels = re.findall(r"uvec3\([^)]*\)", value)
            value = "".join(f"level == {i} ? {level} : " for i, level in enumerate(levels[:-1])) + levels[-1]
            name = "THERE_" + name
        pairs.append((name, value))
    return pairs


def make_shader(shape, defines, check=False):
    """The shader of a kind of this shape ("cube" or "tetra") with that lattice (the core's CopiesMap.looks()). check:
    how far off what it meets is, in place of its color, every copy whole at the same size (a test's)"""
    import gpu
    cube = shape == "cube"
    info = gpu.types.GPUShaderCreateInfo()
    for name, value in lattice(defines):
        info.define(name, value)
    info.define("CHECK", "1" if check else "0")
    info.define("ACROSS", str(ACROSS))
    info.define("CORNERS", str(CORNERS))
    info.define("ROUGHNESS", repr(ROUGHNESS))
    info.define("DISC_FROM", repr(DISC_FROM))
    info.define("DISC_WHOLE", repr(DISC_WHOLE))
    info.define("MEAN_SURFACE", repr(solid_sky.MEAN_SURFACE))
    info.define("SUN_BRIGHTNESS", repr(solid_sky.SUN_BRIGHTNESS))
    info.define("GLOW_SUM", "(" + " + ".join(f"{s!r} * exp((f - 1.0) / {w!r})" for s, w in solid_sky.GLOW) + ")")
    # The kind's rows: its faces' colors, its copies' shades, and what those are on average, with the size on screen a
    # copy is whole under
    info.typedef_source(f"struct CopiesView {{ mat4 clip; vec4 rows[{len(ROWS)}]; }};\n"
                        f"struct CopiesKind {{ vec4 rows[{6 + SHADES + 1}]; }};")
    info.uniform_buf(0, "CopiesView", "copiesView")
    info.uniform_buf(1, "CopiesKind", "copiesKind")
    info.define("uViewProjection", "copiesView.clip")
    for i, name in enumerate(ROWS):
        info.define(name, f"copiesView.rows[{i}]")
    info.define("kindRow(k)", "copiesKind.rows[k]")
    info.define("MEAN_SHADE", f"copiesKind.rows[{6 + SHADES}].rgb")
    info.define("WHOLE_PIXELS", f"copiesKind.rows[{6 + SHADES}].w")
    info.sampler(0, 'FLOAT_2D', "pieces")
    info.sampler(1, 'FLOAT_2D', "matcapDiffuse")
    info.sampler(2, 'FLOAT_2D', "matcapSpecular")
    info.vertex_in(0, 'UINT', "place")
    interface = gpu.types.GPUStageInterfaceInfo(f"copies_{shape}_interface")
    if cube:
        interface.flat('VEC3', "eyeIn")
        interface.smooth('VEC3', "enters")
    else:
        interface.flat('VEC4', "eyeIn")
        interface.flat('VEC3', "cameraIn")
        interface.smooth('VEC4', "enters")
    interface.smooth('VEC3', "fromEye")
    interface.flat('VEC4', "told")
    # (a highlight moves with the way to the eye: worked out at a piece's corners, it's smooth over a wall of many)
    for i in range(6 if cube else 4):
        interface.smooth('VEC3', f"lit{i}")
        interface.smooth('VEC3', f"shine{i}")
    info.vertex_out(interface)
    info.fragment_out(0, 'VEC4', "fragColor")
    corners = "" if cube else TETRA_CORNERS
    info.vertex_source(HEAD + LIGHT + VERTEX_HEAD + SEEN + corners + (CUBE_VERTEX if cube else TETRA_VERTEX))
    info.fragment_source(HEAD + FRAGMENT_HEAD + corners + (CUBE_FRAGMENT if cube else TETRA_FRAGMENT))
    return gpu.shader.create_from_info(info)


def kind_rows(colors, shades, pixels):
    """A kind's uniform rows (make_shader()), of the core's CopiesMap.looks()"""
    rows = np.ones((6 + SHADES + 1, 4), np.float32)
    rows[:len(colors), :3] = colors
    there = [(i, shade) for i, shade in enumerate(shades) if shade is not None]
    for i, shade in there:
        rows[6 + i, :3] = shade
    rows[-1, :3] = np.mean([shade for _i, shade in there], axis=0)
    rows[-1, 3] = pixels
    return rows


# ----- the light -----

_matcaps = {}       # a MatCap's path -> its (diffuse, specular) layers as GPU textures


def matcap_textures(path):
    """A MatCap's diffuse and specular layers (none: black) as GPU textures, its rows from the bottom. Read from its
    file and not by bpy.data.images, which nothing may change while Blender draws"""
    found = _matcaps.get(path)
    if found is not None:
        return found
    import OpenImageIO
    layers = {}
    image = OpenImageIO.ImageInput.open(path) if path else None
    if image is not None:
        part = 0
        while image.seek_subimage(part, 0):
            spec = image.spec()
            pixels = np.asarray(image.read_image(part, 0, 0, spec.nchannels, "float"), np.float32)
            pixels = pixels.reshape(spec.height, spec.width, spec.nchannels)
            # (channels like "diffuse.R", in one part or in two; or a plain picture's R, G and B, the diffuse alone)
            groups = {}
            for i, channel in enumerate(spec.channelnames):
                layer, _dot, name = channel.rpartition(".")
                groups.setdefault(layer.lower(), {})[name.upper()] = i
            for layer, names in groups.items():
                if {"R", "G", "B"} <= set(names):
                    shiny = "specular" in layer or "specular" in str(spec.getattribute("name")).lower()
                    kind = "specular" if shiny else "diffuse"
                    layers[kind] = pixels[:, :, [names[c] for c in "RGB"]]
            part += 1
        image.close()
    found = _matcaps[path] = tuple(rgb_texture(layers.get(kind), blank)
                                   for kind, blank in (("diffuse", 0.8), ("specular", 0.0)))
    return found


def rgb_texture(pixels, blank):
    """Pixels (rows from the top, linear) as a GPU texture, or a single one of that brightness without any"""
    import gpu
    if pixels is None:
        pixels = np.full((1, 1, 3), blank, np.float32)
    height, width = pixels.shape[:2]
    data = np.ones((height, width, 4), np.float32)
    data[:, :, :3] = pixels[::-1]
    return gpu.types.GPUTexture((width, height), format='RGBA16F',
                                data=gpu.types.Buffer('FLOAT', data.size, data.ravel()))


def studio_light(name, kind):
    """The preferences' studio light or MatCap of that name (kind: 'STUDIO' or 'MATCAP'), or None"""
    import bpy
    return next((light for light in bpy.context.preferences.studio_lights
                 if light.name == name and light.type == kind), None)


def sun_of(scene):
    """The scene's sun as the maps' look has it: the way to it (a unit vector: its lamp's compass direction,
    solid_sky.SUN_HEIGHT degrees up) and its lamp's color, or None"""
    sun = solid_sky.sun_object(scene)
    if sun is None:
        return None
    toward = sun.matrix_world.to_3x3().col[2]
    azimuth, height = math.atan2(toward.y, toward.x), math.radians(solid_sky.SUN_HEIGHT)
    return ((math.cos(height) * math.cos(azimuth), math.cos(height) * math.sin(azimuth), math.sin(height)),
            tuple(sun.data.color))


def has_glow(solid):
    """Whether the sky has the sun's disc and glow in it in the view's mode, not the fog color alone (tools/sky.py)"""
    import bpy
    if solid:
        collection = bpy.data.collections.get(solid_sky.COLLECTION)
        return collection is not None and not collection.hide_viewport
    return bpy.data.node_groups.get("Sky") is not None


def light_of(shading, solid, view):
    """What lights the walls in a view: (SOFT, STUDIO, MATCAP or FLAT; its MatCap's path; whether walls have highlights;
    the studio light's ambient color and its lights, each (the way to it in the world, wrap, color, highlight's color)).
    shading: the view's; view: the world's turn into the camera's axes (3 x 3)"""
    if not solid:
        light = studio_light(LOOK_MATCAP, 'MATCAP')
        return SOFT, light.path if light is not None else None, False, (0.0,) * 3, ()
    if shading.light == 'FLAT':
        return FLAT, None, False, (0.0,) * 3, ()
    light = studio_light(shading.studio_light, shading.light)
    shiny = shading.show_specular_highlight
    if shading.light == 'MATCAP':
        # (one with no highlights of its own has a black layer for them: matcap_textures())
        return MATCAP, light.path if light is not None else None, shiny, (0.0,) * 3, ()
    if light is None:
        return FLAT, None, False, (0.0,) * 3, ()
    if shading.use_world_space_lighting:
        # A studio light's own axes have y up; its rotation turns it about the world's z the other way
        c, s = math.cos(shading.studiolight_rotate_z), math.sin(shading.studiolight_rotate_z)
        turn = np.array(((c, s, 0.0), (-s, c, 0.0), (0.0, 0.0, 1.0))) @ np.array(((1, 0, 0), (0, 0, -1), (0, 1, 0)))
    else:
        turn = view.T
    lights = [(tuple(turn @ np.array(one.direction)), one.smooth, tuple(one.diffuse_color), tuple(one.specular_color))
              for one in light.solid_lights if one.use]
    return STUDIO, None, shiny, tuple(light.light_ambient), lights


def look_of(scene, shading):
    """The fog a view of the scene has in its mode, as solid_sky.fog_look(), or None"""
    if shading is not None and shading.type in {'SOLID', 'WIREFRAME'} and not scene.control_settings.solid_fog:
        return None
    return solid_sky.fog_look(scene)


def view_rows(scene, shading, view, to_axes, unit, gone, reach, thin, fog, distance):
    """The view's uniform rows (ROWS), and its MatCap's path. view: the world's turn into the camera's axes (3 x 3);
    to_axes: the world's into the map's; unit: a batch unit's length in the world; gone, reach and thin: where the eye
    is from where the pieces were picked for (batch units, the map's axes), how far it sees, and a pixel's angle; fog:
    the look's (look_of()), distance its fog distance (world units)"""
    solid = shading is None or shading.type in {'SOLID', 'WIREFRAME'}
    kind, path, shiny, ambient, lights = light_of(shading, solid, view) if shading is not None else (
        SOFT, None, False, (0.0,) * 3, ())
    rows = {name: (0.0, 0.0, 0.0, 0.0) for name in ROWS}
    axes = (to_axes @ view.T).T             # the camera's own axes, in the map's
    rows["uEye"] = (*gone, reach)
    rows["uRight"] = (*axes[0], thin)
    rows["uUp"] = (*axes[1], kind)
    rows["uBack"] = (*axes[2], 1.0 if shiny else 0.0)
    rows["uAmbient"] = (*ambient, solid_sky.mean(fog[0]) if solid and fog is not None else 0.0)
    for i in range(4):
        # (none: from anywhere, giving nothing)
        way, wrap, color, shine = lights[i] if i < len(lights) else ((1.0, 0.0, 0.0), 0.0, (0.0,) * 3, (0.0,) * 3)
        rows[f"uLight{i}"] = (*(to_axes @ np.array(way)), wrap)
        rows[f"uDiffuse{i}"], rows[f"uSpecular{i}"] = (*color, 0.0), (*shine, 0.0)
    sun = sun_of(scene)
    radius, edge = math.radians(solid_sky.SUN_RADIUS), math.radians(solid_sky.SUN_EDGE)
    if sun is not None:
        rows["uSun"] = (*(to_axes @ np.array(sun[0])), float(scene.get("sun_light", 0.0)))
        rows["uSunColor"] = (*sun[1], 1.0 if has_glow(solid) else 0.0)
    if fog is not None:
        rows["uFog"] = (*tuple(scene["fog_color"])[:3], distance / unit)
        rows["uExtinction"] = (*fog[0], math.cos(radius + edge))
        rows["uAirlight"] = (*fog[1], math.cos(radius - edge))
    return np.array([rows[name] for name in ROWS], np.float32), path


def forget():
    _matcaps.clear()
