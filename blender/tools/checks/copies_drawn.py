"""The maps made of copies (eternal_return/copies.py: the Sierpinski tetrahedron, the Cantor Cubes) as Blender draws
them, against what they should be. Half a minute:

    Blender -b --factory-startup --addons bl_ext.user_default.eternal_return --python-exit-code 1 \\
        --python tools/checks/copies_drawn.py [-- --out <folder> --size 480x270]

(the add-on installed by tools/install_test.sh <profile>, Blender run with BLENDER_USER_RESOURCES=<profile>; with
--gpu-backend vulkan or opengl on Linux. It draws with no window.) Both maps are the ones in this repository, each seen
from where its file starts, from far up, from beside a wall 40 doublings down and from 400 down.

- The shape: how far each pixel's ray went, against the engine's own ray through the pixel's middle (CopiesMap.seen()),
  what the flight and its clicks go by. AGREE of them are within a pixel's width; the rest pass by an edge.
- The light: the walls beside Workbench's own picture (Solid mode's studio light, in world space and the camera's, a
  MatCap, flat) and EEVEE's (the Fog_look material, its fog and the sky's light in it) of a mesh of the same whole
  pieces, its faces colored as the walls are. The middle pixel and all but one in a hundred are within TOLD of a color
  step of 255.
- The files: a map as Blender files had it until 24 December 2026 read as one of these (copies.adopt()), and written out
  by tools/export_map.py, is the same map in the same place.
--out keeps the pictures (.npy: the map's and the mesh's, linear).
Prints a COPIES DRAWN line a picture, then COPIES DRAWN PASS or FAIL."""
import argparse
import importlib
import json
import math
import os
import subprocess
import sys
import tempfile

import bpy
import numpy as np
from mathutils import Euler, Matrix, Vector

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))
REPO = os.path.dirname(os.path.dirname(os.path.dirname(HERE)))
AGREE = 0.995
# How far apart two pictures of a wall may be: the middle pixel, and all but one in a hundred (of 255, sRGB)
TOLD = (1.0, 3.0)
# A copy is whole under so many pixels, for the pictures of the light, twice as fine as those of the shape: big enough
# to see its walls, and no bigger beside how far off it is than a piece on the map is
WHOLE = 24.0
SUN = (0.9, 0.35, 0.3)

addon = "bl_ext.user_default.eternal_return."
copies, copies_look = (importlib.import_module(addon + name) for name in ("copies", "copies_look"))


def the_maps(folder):
    """(name, its file's text) of both maps"""
    with open(os.path.join(REPO, "vectors", "maps", "sierpinski.fractal.json")) as file:
        yield "sierpinski", file.read()
    path = os.path.join(folder, "cantor.copies.json")
    subprocess.run([os.environ.get("PYTHON", "python3"), os.path.join(REPO, "tools", "copies_map.py"),
                    os.path.join(REPO, "vectors", "maps", "plane_2x2_strapwork.json"), "cantor", path], check=True)
    with open(path) as file:
        yield "cantor", file.read()


def places(world):
    """(name, a state) of where to look from: the map's origin is the eye, some 8 to 16 units from the nearest wall"""
    def beside(state, share):
        """The state with its origin gone a share of the way to the nearest wall, and as big as before beside it"""
        distance, way = world.measure(state, (0.0, 0.0, 0.0), 1.0e-9)
        state = world.moved(state, tuple(share * distance * x for x in way))
        distance = world.measure(state, (0.0, 0.0, 0.0), 1.0e-9)[0]
        return world.scaled(state, 2.0 ** math.ceil(math.log2(8.0 / distance)), (0.0, 0.0, 0.0))

    # (the origin may be right on a wall)
    start = beside(world.moved(world.start, (0.31, 0.23, 0.17)), 0.0)
    yield "start", start
    state = start
    for _ in range(20):
        state = world.scaled(state, 0.5, (0.0, 0.0, 0.0))
    yield "far up", beside(state, 0.0)
    state, down = start, 0
    for goal in (40, 400):
        while down < goal:
            # (a little less than all the way, so that it's never by the same place of ever smaller copies)
            state = beside(state, 0.74 + 0.01 * (down % 5))
            down += 2
        yield f"{goal} down", state


def toward_wall(obj, world, state):
    """The turn of a camera at the map's origin that looks at the nearest wall"""
    way = Vector(world.measure(state, (0.0, 0.0, 0.0), 1.0e-9)[1])
    return (obj.matrix_world.to_3x3() @ way).to_track_quat('-Z', 'Y')


class Eye:
    """The scene's camera at a turn, and a picture's matrices"""

    def __init__(self, size, turn, clip_end=4000.0):
        camera = bpy.data.objects.get("Eye")
        if camera is None:
            camera = bpy.data.objects.new("Eye", bpy.data.cameras.new("Eye"))
            bpy.context.scene.collection.objects.link(camera)
            bpy.context.scene.camera = camera
        camera.rotation_mode = 'QUATERNION'
        camera.rotation_quaternion = turn
        camera.data.angle = math.radians(80)
        camera.data.clip_start, camera.data.clip_end = 0.5, clip_end
        bpy.context.view_layer.update()
        self.size, self.clip_end = size, camera.data.clip_end
        self.view = camera.matrix_world.inverted()
        self.window = camera.calc_matrix_camera(bpy.context.evaluated_depsgraph_get(), x=size[0], y=size[1])
        self.pixel = 2.0 / (self.window[1][1] * size[1])

    def ways(self):
        """The way each pixel's middle looks (world, unit vectors; the rows from the bottom)"""
        x, y = np.meshgrid((np.arange(self.size[0]) + 0.5) / self.size[0] * 2 - 1,
                           (np.arange(self.size[1]) + 0.5) / self.size[1] * 2 - 1)
        window = np.array(self.window)
        way = np.stack([(x + window[0, 2]) / window[0, 0], (y + window[1, 2]) / window[1, 1], -np.ones_like(x)], -1)
        way = way @ np.array(self.view)[:3, :3]
        return way / np.linalg.norm(way, axis=-1, keepdims=True)


def drawn(obj, eye, shading=None):
    """The map's picture (height, width, 4) as it's drawn, 0 where there's nothing"""
    import gpu
    width, height = eye.size
    offscreen = gpu.types.GPUOffScreen(width, height, format='RGBA32F')
    with offscreen.bind():
        framebuffer = gpu.state.active_framebuffer_get()
        framebuffer.clear(color=(0.0, 0.0, 0.0, 0.0), depth=1.0)
        copies.drawing().draw_view(bpy.context.scene, obj, eye.view, eye.window, height, eye.clip_end, shading,
                                   wait=True)
        pixels = framebuffer.read_color(0, 0, width, height, 4, 0, 'FLOAT')
    pixels.dimensions = width * height * 4
    pixels = np.array(pixels, np.float32).reshape(height, width, 4)
    offscreen.free()
    return pixels


def check_shape(name, obj, world, eye):
    """How far each pixel's ray went, against the engine's"""
    state = obj[copies.STATE]
    copies.drawing().shaders.clear()
    copies.drawing().kinds.clear()
    make = copies_look.make_shader
    copies_look.make_shader = lambda shape, defines: make(shape, defines, check=True)
    try:
        told = drawn(obj, eye)[:, :, 0].astype(float)
        # (told in the pieces' own unit: map units)
        told *= next(reversed(copies.drawing().views.values())).order[5]
    finally:
        copies_look.make_shader = make
        copies.drawing().shaders.clear()
        copies.drawing().kinds.clear()
    turn = np.array(obj.matrix_world.to_3x3().normalized())
    ways = eye.ways()
    alike, off, asked, missed = 0, [], 0, [0, 0]
    # (nothing's picked past the clip end, but a piece that begins before it may end after)
    far = 0.98 * eye.clip_end / copies.size_of(obj)
    for row in range(3, eye.size[1], 7):
        for column in range(3, eye.size[0], 7):
            met = world.seen(state, (0.0, 0.0, 0.0), tuple(ways[row, column] @ turn), eye.pixel, far)
            seen = float(told[row, column])
            if seen > far:
                continue
            asked += 1
            if met is None or seen == 0.0:
                alike += met is None and seen == 0.0
                missed[seen == 0.0] += not (met is None and seen == 0.0)
                continue
            off.append(abs(seen - met) / (met * eye.pixel))
            alike += off[-1] < 1.0
    middle, most = np.percentile(off, (50, 99))
    share = alike / asked
    print(f"COPIES DRAWN {name}: {asked} rays, {len(off)} met a wall, {100 * share:.2f}% alike; off by (pixels) "
          f"{middle:.4f} in the middle, {most:.3f} at 99 in 100; drawn alone {missed[0]}, the engine's alone {missed[1]}; "
          f"triangles {triangles(obj)}")
    return share >= AGREE and len(off) > asked / 20


def triangles(obj):
    each = {"cube": 6, "tetra": 4}
    world = copies.map_of(obj)
    shown = [shown for (uid, *_), shown in copies.drawing().views.items() if uid == obj.session_uid]
    return sum(each[look[0]] * count for look, (_texture, count) in zip(world.looks(), shown[-1].kinds))


# ----- the files -----

def old_object(text):
    """The Sierpinski's file as the add-on had that map until 24 December 2026: its settings and its anchor, and level
    objects (one here) whose geometry nodes drew the closed shape"""
    data = json.loads(text)
    collection = bpy.context.scene.collection
    obj = bpy.data.objects.new("Old", None)
    obj[copies.OLD], obj[copies.OLD_ANCHOR] = data["endless"], data["anchor"]
    shape = data["shapes"]["closed"]
    mesh = bpy.data.meshes.new("Closed")
    mesh.from_pydata(np.reshape(shape["positions"], (-1, 3)).tolist(), [], shape["faces"])
    tint = mesh.color_attributes.new("Col", 'FLOAT_COLOR', 'CORNER')
    tint.data.foreach_set("color", np.array([shape["tints"][face.index] for face in mesh.polygons
                                             for _corner in face.loop_indices], np.float32).ravel())
    closed = bpy.data.objects.new("Closed", mesh)
    level = bpy.data.objects.new("Level", bpy.data.meshes.new("Level"))
    level.parent, level[copies.OLD_LEVEL] = obj, True
    for made in (obj, closed, level):
        collection.objects.link(made)
    group = bpy.data.node_groups.new("Cells", 'GeometryNodeTree')
    group.interface.new_socket("Geometry", in_out='INPUT', socket_type='NodeSocketGeometry')
    socket = group.interface.new_socket("Closed", in_out='INPUT', socket_type='NodeSocketObject')
    modifier = level.modifiers.new("Cells", 'NODES')
    modifier.node_group = group
    getattr(modifier.properties.inputs, socket.identifier).value = closed
    return obj, level


def check_files(text, folder):
    obj, level = old_object(text)
    saved, exported = os.path.join(folder, "old.blend"), os.path.join(folder, "old.copies.json")
    bpy.ops.wm.save_as_mainfile(filepath=saved, copy=True)
    blender = os.environ.get("BLENDER", bpy.app.binary_path)
    export = os.path.join(REPO, "blender", "tools", "export_map.py")
    subprocess.run([blender, "-b", "--factory-startup", "--addons", addon[:-1], saved, "--python-exit-code", "1",
                    "--python", export, "--", exported], check=True, stdout=subprocess.DEVNULL)
    with open(exported) as file:
        file = file.read()
    copies.adopt(obj)
    game = copies._native.CopiesMap(text)
    passed = level.hide_viewport
    for name, told in (("opened", obj[copies.PROPERTY]), ("exported", file)):
        world = copies._native.CopiesMap(told)
        off, by = game.finds(game.start, world.start)
        alike = all(a[:2] == b[:2] and np.allclose(a[2], b[2], atol=1.0e-5) and a[4:] == b[4:]
                    for a, b in zip(game.looks(), world.looks()))
        print(f"COPIES DRAWN an older file {name}: {np.linalg.norm(off):.2g} map units off, {by:g} times as big, its "
              f"pieces {'the same' if alike else 'others'}")
        passed &= np.linalg.norm(off) < 1.0e-9 and by == 1.0 and alike
    # (all else a map file has for the flight: spec/maps-and-hosts.md)
    data = json.loads(file)
    camera = copies.map_point(obj, bpy.data.objects["Drone_Camera"].matrix_world.translation)
    passed &= data["name"] == "Old" and np.allclose(data["camera"], camera) and data["kind"] == "copies"
    passed &= all(key in data for key in ("sky", "config", "configs", "scene", "rig"))
    for other in (obj, *obj.children, bpy.data.objects["Closed"]):
        bpy.data.objects.remove(other)
    return passed


# ----- the light -----

# Each shape's faces (the low and the high along each axis; across from each corner), counterclockwise from outside
CUBE = np.array([(x, y, z) for x in (-0.5, 0.5) for y in (-0.5, 0.5) for z in (-0.5, 0.5)])
CUBE_FACES = ((0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3))
TETRA = np.array([(-0.5, -0.5, -0.5), (0.5, 0.5, -0.5), (0.5, -0.5, 0.5), (-0.5, 0.5, 0.5)])
TETRA_FACES = ((1, 3, 2), (0, 2, 3), (0, 3, 1), (0, 1, 2))


def whole_copies(world, state, eye, reach):
    """The copies that are whole from the map's origin, by the rule alone (copies/cells.rs): (their middles, their three
    axes as long as their sides, each face's color), from the pieces the engine picked"""
    thin = eye.pixel
    kinds = world.pick(state, (0.0, 0.0, 0.0), reach, thin, 0.01, 1.0)[0]
    for (shape, _defines, colors, shades, pixels, factor), numbers in zip(world.looks(), kinds):
        cube = shape == "cube"
        for piece in np.frombuffer(numbers, np.float32).reshape(-1, 4, 4).astype(float):
            codes = [int(piece[axis, 3]) >> 5 * i & 31 for axis in (0, 1) for i in range(3)]
            todo = [(piece[3, :3], piece[:3, :3], codes)]
            while todo:
                middle, axes, walls = todo.pop()
                side = np.linalg.norm(axes[0])
                if side < pixels * thin * np.linalg.norm(middle):
                    yield cube, middle, axes, [np.array(color) * (shades[wall] if wall < len(shades) else (1, 1, 1))
                                               for color, wall in zip(colors, walls)]
                    continue
                for digit, shade in enumerate(shades):
                    if shade is None:
                        continue
                    if cube:
                        place = [digit // factor ** k % factor for k in (2, 1, 0)]
                        at = (np.array(place) + 0.5) / factor - 0.5
                        # (a copy's wall is the biggest's that begins there)
                        own = [walls[2 * k + high] if place[k] == high * (factor - 1) else digit
                               for k in range(3) for high in (0, 1)]
                    else:
                        at = 0.5 * TETRA[digit]
                        own = [walls[face] if face != digit else digit for face in range(4)]
                    todo.append((middle + at @ axes, axes / factor, own))


def mesh_of(obj, world, state, eye):
    """A mesh of the map's whole copies as they're seen from its origin, where the map is"""
    points, faces, tints = [], [], []
    for cube, middle, axes, colors in whole_copies(world, state, eye, eye.clip_end / copies.size_of(obj)):
        first = len(points)
        points.extend(middle + (CUBE if cube else TETRA) @ axes)
        for face, color in zip(CUBE_FACES if cube else TETRA_FACES, colors):
            faces.append([first + i for i in face])
            tints.extend([(*color, 1.0)] * len(face))
    mesh = bpy.data.meshes.new("Whole")
    mesh.from_pydata(points, [], faces)
    tint = mesh.color_attributes.new("Col", 'FLOAT_COLOR', 'CORNER')
    tint.data.foreach_set("color", np.array(tints, np.float32).ravel())
    mesh.color_attributes.active_color = tint
    made = bpy.data.objects.new("Whole", mesh)
    made.matrix_world = obj.matrix_world
    bpy.context.scene.collection.objects.link(made)
    return made


def rendered(path, eye):
    """The scene as its render engine has it (height, width, 4), linear, the rows from the bottom"""
    import OpenImageIO
    scene = bpy.context.scene
    scene.render.resolution_x, scene.render.resolution_y = eye.size
    scene.render.resolution_percentage = 100
    scene.render.film_transparent = True
    scene.render.image_settings.file_format = 'OPEN_EXR'
    scene.render.image_settings.color_mode = 'RGBA'
    scene.render.image_settings.color_depth = '32'
    scene.render.filepath = path
    bpy.ops.render.render(write_still=True)
    image = OpenImageIO.ImageInput.open(path)
    pixels = np.array(image.read_image(0, 0, 0, 4, "float")).reshape(eye.size[1], eye.size[0], 4)
    image.close()
    return pixels[::-1]


def shown(overlay):
    """What's drawn by an add-on as the screen has it, linear (copies_look.py, overlaid())"""
    x = np.maximum(overlay, 0.0) ** (1 / 2.2)
    return np.where(x <= 0.04045, x / 12.92, ((x + 0.055) / 1.055) ** 2.4)


def steps(linear):
    """Of 255, as a screen has it"""
    x = np.clip(linear, 0.0, 1.0)
    return 255.0 * np.where(x <= 0.0031308, 12.92 * x, 1.055 * np.maximum(x, 1.0e-9) ** (1 / 2.4) - 0.055)


def check_light(name, obj, eye, shading, folder, keep):
    path = os.path.join(folder, name.replace(" ", "_").replace(",", ""))
    ours, theirs = shown(drawn(obj, eye, shading)), rendered(path + ".exr", eye)
    if keep:
        np.save(path + ".npy", np.stack([ours, theirs]))
    both = (ours[:, :, 3] > 0.5) & (theirs[:, :, 3] > 0.999)
    seen = (ours[:, :, 3] > 0.5) | (theirs[:, :, 3] > 0.5)
    # Inside a wall: the mesh's own four neighbors look the same (an edge's pixels are either's)
    inner = both.copy()
    for axis, by in ((0, 1), (0, -1), (1, 1), (1, -1)):
        inner &= np.abs(steps(theirs) - steps(np.roll(theirs, by, axis)))[:, :, :3].max(-1) < 3.0
    off = np.abs(steps(ours) - steps(theirs))[:, :, :3].max(-1)[inner]
    middle, most = np.percentile(off, (50, 99))
    share = 100 * both.sum() / max(1, seen.sum())
    print(f"COPIES DRAWN {name}: {inner.sum()} pixels inside walls, {share:.2f}% of what's seen in both; off by "
          f"{middle:.2f} of 255 in the middle, {most:.2f} at 99 in 100")
    return middle <= TOLD[0] and most <= TOLD[1] and both.sum() > 0.98 * seen.sum() and inner.sum() > 1000


def lights(shading):
    """Solid mode's lights, one after the other: (name, set)"""
    shading.color_type, shading.show_cavity, shading.show_object_outline = 'VERTEX', False, False
    shading.show_shadows = shading.show_xray = False
    shading.light, shading.studio_light = 'STUDIO', 'outdoor.sl'
    shading.use_world_space_lighting, shading.studiolight_rotate_z, shading.show_specular_highlight = True, 1.1, True
    yield "studio light in the world"
    shading.use_world_space_lighting, shading.studio_light = False, 'Default'
    yield "studio light by the camera"
    shading.show_specular_highlight = False
    yield "studio light, no highlights"
    shading.light, shading.studio_light = 'MATCAP', 'pearl.exr'
    yield "MatCap"
    shading.show_specular_highlight = True
    yield "MatCap with highlights"
    shading.light = 'FLAT'
    yield "flat"


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--out")
    parser.add_argument("--size", default="480x270")
    args = parser.parse_args(sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else [])
    size = tuple(int(x) for x in args.size.split("x"))
    folder = args.out or tempfile.mkdtemp()
    os.makedirs(folder, exist_ok=True)
    import fog_look
    import gpu
    import sky
    gpu.init()
    print("COPIES DRAWN by", gpu.platform.backend_type_get(), gpu.platform.renderer_get())
    for obj in list(bpy.data.objects):
        bpy.data.objects.remove(obj)
    bpy.ops.er.add_to_scene()       # the drone and its camera, whose size the fog goes by
    scene = bpy.context.scene
    scene.view_settings.view_transform = 'Standard'
    scene.display.render_aa = scene.display.viewport_aa = 'OFF'
    scene.eevee.taa_render_samples = 1
    scene.render.filter_size = 0.0
    passed = True
    for name, text in the_maps(folder):
        if name == "sierpinski":
            passed &= check_files(text, folder)
        obj = bpy.data.objects.new(name, None)
        scene.collection.objects.link(obj)
        # (turned and sized as a map might be)
        obj.matrix_world = Matrix.LocRotScale(None, Euler((0.3, -0.2, 1.0)), (1.7,) * 3)
        copies.set_map(obj, text)
        world = copies.map_of(obj)
        found = list(places(world))
        for i, (place, state) in enumerate(found):
            obj[copies.STATE] = state
            aside = Euler((0.2 - 0.1 * i, 0.3 * i - 0.4, 0.5 * i)).to_quaternion()
            eye = Eye(size, toward_wall(obj, world, state) @ aside)
            passed &= check_shape(f"{name}, {place}", obj, world, eye)

        # Its copies big enough to see their walls, beside a mesh of them
        file = json.loads(world.file(world.start))
        for kind in file["rules"]["kinds"].values():
            kind["whole"]["pixels"] = WHOLE
        copies.set_map(obj, json.dumps(file))
        world = copies.map_of(obj)
        state = obj[copies.STATE] = next(places(world))[1]
        # (no farther than the fog lets anything be seen: Rendered's picture has the sky's color there, not nothing)
        eye = Eye((2 * size[0], 2 * size[1]), toward_wall(obj, world, state) @ Euler((0.5, 0.4, 0.0)).to_quaternion(),
                  900.0)
        whole = mesh_of(obj, world, state, eye)
        head = copies_look.FRAGMENT_HEAD
        # (a copy is whole at all its pixels at once here, as the mesh's are)
        copies_look.FRAGMENT_HEAD = head.replace("#if CHECK", "#if 1", 1)
        copies.drawing().shaders.clear()
        copies.drawing().kinds.clear()
        scene.render.engine = 'BLENDER_WORKBENCH'
        shading = scene.display.shading
        for light in lights(shading):
            passed &= check_light(f"{name}, {light}", obj, eye, shading, folder, args.out)
        # Rendered: the maps' look, by the tools that give it to a map; its fog from the nearest walls on
        sun = bpy.data.objects.new("Sun", bpy.data.lights.new("Sun", 'SUN'))
        sun.data.color = (1.0, 0.8, 0.5)
        sun.matrix_world = Euler(SUN).to_matrix().to_4x4()
        scene.collection.objects.link(sun)
        fog_look.ensure_fog_look(scene, [whole])
        sky.apply(scene)
        scene["fog_distance"] = 60.0
        bpy.data.objects["Drone"].hide_render = True
        scene.update_tag()
        scene.render.engine = 'BLENDER_EEVEE'
        shading.type = 'RENDERED'
        passed &= check_light(f"{name}, Rendered", obj, eye, shading, folder, args.out)
        # The sun's glow and disc in the fog: from the same place, whose pieces are the same whichever way it's looked
        eye = Eye(eye.size, Vector(copies_look.sun_of(scene)[0]).to_track_quat('-Z', 'Y'), eye.clip_end)
        passed &= check_light(f"{name}, Rendered, toward the sun", obj, eye, shading, folder, args.out)
        shading.type = 'SOLID'
        copies_look.FRAGMENT_HEAD = head
        copies.forget()
        for other in (obj, whole, sun):
            bpy.data.objects.remove(other)
        for group in list(bpy.data.node_groups):
            bpy.data.node_groups.remove(group)
    print("COPIES DRAWN", "PASS" if passed else "FAIL")
    if not passed:
        sys.exit(1)


main()
