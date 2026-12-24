extends CompositorEffect
## What a headset's eyes are drawn, read back for a test (its frames go to its display, so a viewport's texture has none
## of them): preload it, on(viewport) puts it on the view's camera, and take() waits for the next frame's pictures, an
## Image an eye: the light as the view's own pass left it (Godot's RGBAH, linear, before it's made a screen's colors),
## the HUD's and the panel's layers not in it. The headset's system may have the view drawn in a part of the picture
## (docs/quest.md, "Dynamic resolution"), from its top left corner: the rest holds what earlier frames left there.

const COPY := "#version 450
layout(local_size_x = 8, local_size_y = 8) in;
layout(set = 0, binding = 0) uniform sampler2D light;
layout(set = 0, binding = 1, std430) writeonly buffer Copy { uvec2 pixels[]; };
void main() {
	ivec2 size = textureSize(light, 0);
	ivec2 at = ivec2(gl_GlobalInvocationID.xy);
	if (at.x < size.x && at.y < size.y) {
		vec4 c = texelFetch(light, at, 0) * vec4(vec3(BRIGHTER), 1.0);
		pixels[at.y * size.x + at.x] = uvec2(packHalf2x16(c.rg), packHalf2x16(c.ba));
	}
}"

signal taken

var wanted := false
var pictures: Array[Image] = []
## Where each eye of the pictures was, and how it looked: the place it's drawn from (the world's), and the ways that its
## picture's corners and all between them look (ways())
var places: Array[Vector3] = []
var lenses: Array[Projection] = []
var turn := Basis.IDENTITY
var offsets: Array[Vector3] = []


func _init() -> void:
	effect_callback_type = EFFECT_CALLBACK_TYPE_POST_TRANSPARENT
	access_resolved_color = true


func on(viewport: Viewport) -> void:
	var compositor := Compositor.new()
	compositor.compositor_effects = [self]
	viewport.get_camera_3d().compositor = compositor


func take() -> Array[Image]:
	wanted = true
	await taken
	return pictures


## The ways (the world's, not a unit long) that places in an eye's picture look, each -1 to 1 across and up (the
## renderer's own projection has up for down)
func ways(eye: int, at: PackedVector2Array) -> PackedVector3Array:
	var back := lenses[eye].inverse()
	var out := PackedVector3Array()
	for place in at:
		var seen := back * Vector4(place.x, -place.y, 0.5, 1.0)
		out.append(turn * (Vector3(seen.x, seen.y, seen.z) / seen.w - offsets[eye]))
	return out


func _render_callback(_type: int, data: RenderData) -> void:
	if not wanted:
		return
	wanted = false
	pictures = []
	places = []
	lenses = []
	offsets = []
	var scene := data.get_render_scene_data()
	var camera := scene.get_cam_transform()
	turn = camera.basis
	for eye in scene.get_view_count():
		offsets.append(scene.get_view_eye_offset(eye))
		lenses.append(scene.get_view_projection(eye))
		places.append(camera * offsets[eye])
	var rd := RenderingServer.get_rendering_device()
	var buffers: RenderSceneBuffersRD = data.get_render_scene_buffers()
	var size := buffers.get_internal_size()
	var source := RDShaderSource.new()
	# (the mobile renderer keeps half the light in its picture)
	var mobile := RenderingServer.get_current_rendering_method() == "mobile"
	source.source_compute = COPY.replace("BRIGHTER", "2.0" if mobile else "1.0")
	var spirv := rd.shader_compile_spirv_from_source(source)
	if spirv.compile_error_compute != "":
		push_error("eye_pictures: %s" % spirv.compile_error_compute)
	var shader := rd.shader_create_from_spirv(spirv)
	var pipeline := rd.compute_pipeline_create(shader)
	var sampler := rd.sampler_create(RDSamplerState.new())
	for eye in buffers.get_view_count():
		var pixels := rd.storage_buffer_create(size.x * size.y * 8)
		var light := RDUniform.new()
		light.uniform_type = RenderingDevice.UNIFORM_TYPE_SAMPLER_WITH_TEXTURE
		light.binding = 0
		light.add_id(sampler)
		light.add_id(buffers.get_color_layer(eye))
		var copy := RDUniform.new()
		copy.uniform_type = RenderingDevice.UNIFORM_TYPE_STORAGE_BUFFER
		copy.binding = 1
		copy.add_id(pixels)
		var uniforms := rd.uniform_set_create([light, copy], shader, 0)
		var list := rd.compute_list_begin()
		rd.compute_list_bind_compute_pipeline(list, pipeline)
		rd.compute_list_bind_uniform_set(list, uniforms, 0)
		rd.compute_list_dispatch(list, ceili(size.x / 8.0), ceili(size.y / 8.0), 1)
		rd.compute_list_end()
		pictures.append(Image.create_from_data(size.x, size.y, false, Image.FORMAT_RGBAH, rd.buffer_get_data(pixels)))
		rd.free_rid(uniforms)
		rd.free_rid(pixels)
	for made in [pipeline, sampler, shader]:
		rd.free_rid(made)
	taken.emit.call_deferred()
