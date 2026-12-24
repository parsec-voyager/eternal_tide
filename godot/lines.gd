extends CompositorEffect
## Blender's Solid view's two line looks over the whole picture (the panel's View, Lines; main.gd's show_lines()), worked
## out on the screen from the solid things' normals and depth once the picture is drawn, on the camera's compositor:
## - The cavity (its Screen kind): how much the surface's normal turns across a pixel, right less left and up less down.
##   Turning away from the eye (a ridge: a post's or a beam's edge) it's lighter, up to twice, turning toward it (a
##   valley) darker, down to 0.29. A few pixels' line at every edge, the same width at any distance. Within one piece
##   alone: where two meet, or one stands before another, that's the outline's.
## - The outline: a quarter of the way to black for each of a pixel's four neighbors that's of another piece, so a line
##   on both sides of where they meet: soft on a big piece's straight edge, near black on a piece a pixel or two wide.
## Which piece a pixel is of comes in its material's ROUGHNESS (the engine's numbered()), which nothing unshaded uses:
## 126 numbers, so one meeting in 126 has none. The floor's own levels aren't solid things here (they're drawn after
## them, by the stencil): Blender outlines the floor's bars where one level lies on another, this doesn't.
##
## The lines are in the fog as what they're on: only a thing's own light is made lighter or darker, not the air's in
## front of it.
##
## For the Forward+ renderer (the screen's): the Mobile one (the headset's) has no picture of the normals. It writes the
## pixels a line is on and leaves the rest alone, and reads the depth as it is: a material drawn over the view (as this
## was first) had Godot copy the whole depth for it and ran over every pixel's color.

const CODE := "#version 450
layout(local_size_x = 8, local_size_y = 8) in;
layout(set = 0, binding = 0) uniform sampler2D surface;
layout(set = 0, binding = 1) uniform sampler2D depth;
layout(rgba16f, set = 0, binding = 2) uniform restrict image2D picture;
layout(set = 0, binding = 3, std140) uniform Settings {
	// The view as the fog's formula takes it: turned to the world
	mat4 inv_view;
	// A pixel's place in the eye's space from its depth: across and up a unit off (z, w: the middle's shift), then what
	// the depth is made of
	vec4 across;
	vec4 deep;
	// Blender's Ridge and Valley (1 its default, 0 none, 2 the most; the cavity off, both 0), the outline's on, and how
	// far a pixel's neighbors are: the screen's pixels a point (Blender's: 2 on a Retina display)
	vec4 looks;
	// The endless rooms' (rooms/look.rs), whose things are drawn nearer than they are: how long a bend radius is drawn,
	// where their fog hides everything (bend radii), and whether the space is curved. All 0 on any other map
	vec4 bent;
FOG_FIELDS};
FOG
// Two normals nearer than this are one: the normals' picture has 8 bits a channel, and a smooth surface's steps from one
// to the next drew contour lines on it
const float SAME = 0.012;

// The number of a pixel's piece (0: nothing there), as Godot keeps a roughness: in half the channel, a moving thing's
// from the other end
int piece(vec4 at) {
	int kept = int(at.w * 255.0 + 0.5);
	return kept > 127 ? 255 - kept : kept;
}

vec3 normal(vec4 at) {
	return normalize(at.xyz * 2.0 - 1.0);
}

// How strongly a turn of the normal shows: rising with it, level from where it's half of 1 / control on
float bend(float turn, float control) {
	return turn < 0.5 / control ? turn * (1.0 - turn * control) : 0.25 / control;
}

// The air in front of what's at this depth, in the pixel at uv
vec3 air(vec2 uv, float z) {
	float off = deep.x / (z + deep.y);
	vec3 there = vec3((uv * 2.0 - 1.0 + across.zw) * across.xy, -1.0) * off;
	if (bent.y > 0.0) {
		// (as their material has it)
		float shown = length(there) / bent.x;
		float away = bent.z > 0.0 ? atanh(min(shown, 0.999999)) : shown;
		there = normalize(there) * away * away / bent.y * bent.x;
	}
	return er_fog_at(there, inv_view).air;
}

void main() {
	ivec2 at = ivec2(gl_GlobalInvocationID.xy);
	ivec2 most = textureSize(surface, 0) - 1;
	if (any(greaterThan(at, most))) {
		return;
	}
	int reach = int(looks.w);
	ivec2 next[4] = { min(at + ivec2(reach, 0), most), max(at - ivec2(reach, 0), ivec2(0)),
			max(at - ivec2(0, reach), ivec2(0)), min(at + ivec2(0, reach), most) };
	// The pixel itself, and its neighbors: right, left, up, down
	vec4 own = texelFetch(surface, at, 0);
	vec4 right = texelFetch(surface, next[0], 0);
	vec4 left = texelFetch(surface, next[1], 0);
	vec4 up = texelFetch(surface, next[2], 0);
	vec4 down = texelFetch(surface, next[3], 0);
	// (most of the picture: all five the same)
	if (own == right && own == left && own == up && own == down) {
		return;
	}
	int here = piece(own);
	ivec4 there = ivec4(piece(right), piece(left), piece(up), piece(down));
	float line = looks.z * dot(vec4(notEqual(there, ivec4(here))), vec4(0.25));
	float light = 1.0;
	if (looks.x + looks.y > 0.0 && here != 0 && there.x == there.y && there.z == there.w) {
		float turn = normal(right).x - normal(left).x + normal(up).y - normal(down).y;
		float turned = max(abs(turn) - SAME, 0.0);
		light = turn > 0.0 ? 1.0 + 2.0 * bend(turned, 0.5 / max(looks.x * looks.x, 1e-4))
				: 1.0 - 2.0 * bend(turned, 0.7 / max(looks.y * looks.y, 1e-4));
		light = clamp(light, 0.0, 4.0);
	}
	if (line == 0.0 && light == 1.0) {
		return;
	}
	// What's there, own light and air: its own times light, then the outline's black, as far off as the nearest of the
	// two pieces, over it
	vec3 before = vec3(0.0);
	vec3 line_air = vec3(0.0);
	if (er_fog_in_materials && er_fog_distance > 0.0) {
		vec2 uv = (vec2(at) + 0.5) / vec2(most + 1);
		float nearest = texelFetch(depth, at, 0).r;
		if (nearest > 0.0) {
			before = air(uv, nearest);
		}
		for (int k = 0; k < 4 && line > 0.0; k++) {
			nearest = max(nearest, texelFetch(depth, next[k], 0).r);
		}
		line_air = air(uv, nearest);
	}
	vec4 drawn = imageLoad(picture, at);
	drawn.rgb = drawn.rgb * light * (1.0 - line) + before * (1.0 - light) * (1.0 - line) + line_air * line;
	imageStore(picture, at, drawn);
}"

## The panel's settings (main.gd's show_lines()): Ridge and Valley, 0 with the cavity off
var ridge := 0.0
var valley := 0.0
var outline := false
var reach := 1
## How the endless rooms' things are drawn nearer than they are (the shader's bent; main.gd's, each frame)
var bent := Vector3.ZERO
## The fog's global uniforms by their names, as main.gd last set them (a shader of Godot's own reads them itself)
var fog := {}
## The fog's uniforms the shader has, in their order in its settings
var fog_names := PackedStringArray()
var shader := RID()
var pipeline := RID()
var sampler := RID()
var settings := RID()


func _init() -> void:
	effect_callback_type = EFFECT_CALLBACK_TYPE_POST_TRANSPARENT
	needs_normal_roughness = true
	RenderingServer.call_on_render_thread(build)


func _notification(what: int) -> void:
	if what == NOTIFICATION_PREDELETE:
		var device := RenderingServer.get_rendering_device()
		# (the pipeline goes with its shader)
		for made in [shader, sampler, settings]:
			if made.is_valid():
				device.free_rid(made)


## The shader, the fog's formula in it as the materials have it (fog.gdshaderinc): its uniforms become fields of the
## shader's settings, four numbers each
func build() -> void:
	var device := RenderingServer.get_rendering_device()
	var formula: String = load("res://fog.gdshaderinc").code
	var uniform := RegEx.create_from_string("global uniform (\\w+) (\\w+);")
	var parts := {"vec3": ".xyz", "float": ".x", "bool": ".x != 0.0"}
	var fields := ""
	var names := ""
	for found in uniform.search_all(formula):
		fog_names.append(found.get_string(2))
		fields += "	vec4 of_%s;\n" % found.get_string(2)
		names += "#define %s (of_%s%s)\n" % [found.get_string(2), found.get_string(2), parts[found.get_string(1)]]
	var source := RDShaderSource.new()
	source.source_compute = CODE.replace("FOG_FIELDS", fields).replace("FOG\n", names + uniform.sub(formula, "", true) + "\n")
	var compiled := device.shader_compile_spirv_from_source(source)
	if compiled.compile_error_compute != "":
		push_error("lines.gd: %s" % compiled.compile_error_compute)
		return
	shader = device.shader_create_from_spirv(compiled)
	pipeline = device.compute_pipeline_create(shader)
	sampler = device.sampler_create(RDSamplerState.new())
	settings = device.uniform_buffer_create(packed(Projection.IDENTITY, Transform3D.IDENTITY).size() * 4)


## The shader's settings as its buffer has them, for a view's lens and place
func packed(lens: Projection, eye: Transform3D, share := 1.0) -> PackedFloat32Array:
	var out := PackedFloat32Array()
	for column in [eye.basis.x, eye.basis.y, eye.basis.z]:
		out.append_array([column.x, column.y, column.z, 0.0])
	out.append_array([0.0, 0.0, 0.0, 1.0])
	# (the lens is as the card has it: down the picture its y, and its depth, 1 at the clip start and 0 at its end,
	# deep.x / off - deep.y at off along the view)
	out.append_array([1.0 / lens.x.x, 1.0 / lens.y.y, lens.z.x, lens.z.y])
	out.append_array([lens.w.z, lens.z.z, 0.0, 0.0])
	# (a pixel of a picture drawn in a share of the view's, resolution.gd's, is that much wider)
	out.append_array([ridge, valley, 1.0 if outline else 0.0, maxf(1.0, roundf(reach * share))])
	out.append_array([bent.x, bent.y, bent.z, 0.0])
	for name in fog_names:
		var value = fog.get(name, 0.0)
		if value is Vector3:
			out.append_array([value.x, value.y, value.z, 0.0])
		else:
			out.append_array([float(value), 0.0, 0.0, 0.0])
	return out


func _render_callback(_type: int, data: RenderData) -> void:
	var buffers: RenderSceneBuffersRD = data.get_render_scene_buffers()
	if not pipeline.is_valid() or not buffers.has_texture("forward_clustered", "normal_roughness"):
		return
	var device := RenderingServer.get_rendering_device()
	var scene := data.get_render_scene_data()
	var share := float(buffers.get_internal_size().y) / buffers.get_target_size().y
	var values := packed(scene.get_cam_projection(), scene.get_cam_transform(), share).to_byte_array()
	device.buffer_update(settings, 0, values.size(), values)
	var bound: Array[RDUniform] = []
	for picture in [buffers.get_texture("forward_clustered", "normal_roughness"), buffers.get_depth_layer(0)]:
		var read := RDUniform.new()
		read.uniform_type = RenderingDevice.UNIFORM_TYPE_SAMPLER_WITH_TEXTURE
		read.binding = bound.size()
		read.add_id(sampler)
		read.add_id(picture)
		bound.append(read)
	for kind in [[RenderingDevice.UNIFORM_TYPE_IMAGE, buffers.get_color_layer(0)], [RenderingDevice.UNIFORM_TYPE_UNIFORM_BUFFER, settings]]:
		var given := RDUniform.new()
		given.uniform_type = kind[0]
		given.binding = bound.size()
		given.add_id(kind[1])
		bound.append(given)
	var size := buffers.get_internal_size()
	var list := device.compute_list_begin()
	device.compute_list_bind_compute_pipeline(list, pipeline)
	device.compute_list_bind_uniform_set(list, UniformSetCacheRD.get_cache(shader, 0, bound), 0)
	device.compute_list_dispatch(list, ceili(size.x / 8.0), ceili(size.y / 8.0), 1)
	device.compute_list_end()
