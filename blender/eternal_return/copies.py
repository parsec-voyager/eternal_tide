"""Maps made of smaller copies of themselves, the Sierpinski tetrahedron and the Cantor Cubes: solid fractals with no
biggest piece and no smallest, that the drone flies through, dives into anywhere and climbs back out of forever.

All that's worked out is the engine's (the core's CopiesMap, in Rust: crates/engine/src/copies): where the drone is in
the map, exactly however deep, how far off the nearest wall is and whether a move meets one, and which pieces of it are
to be drawn from an eye. Here is what's Blender's: the map's object, what the flight asks, turned from the world's axes
to the map's and back, and the drawing (copies_look.py has the shaders). It's the engine the game flies the same maps
by, so a place in one is the same place in the other.

The map is one frozen shape. Nothing in it opens or closes as the drone comes near: every wall is where it is, to within
some pixels, however far off it's seen from, and coming nearer only shows that the specks a few pixels wide are made of
specks. The least a copy is seen as is its kind's "pixels" (6).

A map's world is kept in two parts, like a sphere's or a surface map's (surface.py): where the map's origin is in it, a
piece of the map and a place in that piece, exact, in the state's text; and all else in map units about the origin, in
floats. A loop makes the map a power of two bigger or smaller about its origin (loop()), so the view doesn't change; the
origin is moved to the drone once that's far from it (recenter_move()).

What's drawn, for each 3D view by itself: the pieces the engine picked for the view's eye (Shown), good until it has
gone some way; the next ones are picked on a worker before that (MARGIN), so a view waits only for its first. Nothing's
drawn in a final render (F12), which has no draw handlers, as with the sphere maps.

The map's object (an empty at the map's origin, scaled uniformly) holds:
- "copies": the map, the text of the game's own map file (JSON: spec/maps-and-hosts.md, .copies.json), of which only its
  rules, its center and its unit are read
- "copies_state": where the map's origin is in it, the engine's text
Files made before 24 December 2026 have such a map as an endless digit fractal ("endless" settings and level objects
drawn by geometry nodes, by Python that's gone since): adopt() reads it as this kind as the file is opened, the same
place in the same fractal, and hides its level objects. The file on disk is changed only if it's saved. """
import json
import math
import time

import numpy as np

# The engine in Rust (the eternal_return_core wheel's, which the add-on ships)
from eternal_return_core import _native

from . import solid_sky
from . import sphere

PROPERTY = "copies"
STATE = "copies_state"
# What a map of before had: its settings, its anchor in the lattice, and on its level objects their place in the pool
OLD, OLD_ANCHOR, OLD_LEVEL = "endless", "endless_anchor", "fractal_pool"

# How fine the drone is measured to a wall, in drone sizes
FINEST = 1.0e-4
# The map's origin is moved to the drone once that's so many of its sizes off (Blender keeps it in float32)
FAR = 512.0
# The next pieces are asked for once the eye has gone this share of how far the last are good for: the rest is for the
# time it takes
MARGIN = 0.25
# They're picked for a view this many times as far as the eye's, which grows with the drone
FARTHER = 1.25
# Past this many times as far as they're good for, the pieces are another place's (a flight started over, a view turned
# to another camera): the next are picked before anything's drawn
ELSEWHERE = 64.0
# Nothing's seen past where the fog leaves this little of it
FOGGED = 1.0 / 512.0
# Pieces drawn at once, at the most (the engine picks up to its MOST_CELLS)
MOST = 65536
# A view not drawn for so long (s) lets its pieces go
KEPT = 20.0
# A pixel's angle with no view to ask (radians)
PIXEL = 1.0e-3

map_point = sphere.map_point
world_vector = sphere.world_vector


# ----- the map's object -----

def is_copies(obj):
    return obj is not None and hasattr(obj, "get") and obj.get(PROPERTY) is not None and obj.get(STATE) is not None


def copies_objects(scene):
    return [obj for obj in scene.objects if is_copies(obj)]


_maps = {}          # map object's session_uid -> (its text, the core's CopiesMap)


def map_of(obj):
    """The map as the engine flies it, made the first time and when its text changes. ValueError for one that can't be
    flown."""
    text = obj[PROPERTY]
    kept = _maps.get(obj.session_uid)
    if kept is None or kept[0] != text:
        try:
            kept = _maps[obj.session_uid] = (text, _native.CopiesMap(text))
        except ValueError as error:
            raise ValueError(f"{obj.name}: {error}") from None
    return kept[1]


def set_map(obj, text):
    """Makes obj the map of a file's text, where that starts"""
    start = _native.CopiesMap(text).start
    obj[PROPERTY], obj[STATE] = text, start


def is_old(obj):
    """Whether obj is such a map as files had it before (adopt())"""
    settings = obj.get(OLD) if obj is not None and hasattr(obj, "get") else None
    return settings is not None and hasattr(settings, "keys") and "fractal" in settings.keys()


def closed_shape(obj):
    """An old map's cells' closed shape, its mesh's object: what its level objects' geometry nodes drew"""
    for level in obj.children:
        for modifier in level.modifiers if OLD_LEVEL in level else ():
            if modifier.type != 'NODES' or modifier.node_group is None:
                continue
            for item in modifier.node_group.interface.items_tree:
                if item.item_type == 'SOCKET' and item.in_out == 'INPUT' and item.name == "Closed":
                    return getattr(modifier.properties.inputs, item.identifier).value
    return None


def old_text(obj):
    """An old map as the engine reads it (crates/engine/src/copies/digits.rs): its settings, its anchor, and its closed
    shape's corners, faces and each face's color"""
    closed = closed_shape(obj)
    if closed is None:
        raise ValueError(f"{obj.name}: an endless fractal without the shape its cells are drawn as")
    mesh = closed.data
    tint = mesh.color_attributes.get("Col")
    settings = obj[OLD].to_dict()
    # (the eye is an object, of no use here)
    settings["fractal"] = {key: value for key, value in settings["fractal"].items() if key != "eye"}
    return json.dumps({
        "format": 1, "kind": "fractal", "name": obj.name, "endless": settings, "anchor": obj.get(OLD_ANCHOR, ""),
        "shapes": {"closed": {
            "positions": [float(x) for vertex in mesh.vertices for x in vertex.co],
            "faces": [list(face.vertices) for face in mesh.polygons],
            "tints": [list(tint.data[face.loop_start].color) if tint is not None else [1.0] * 4
                      for face in mesh.polygons]}}}, default=list)


def adopt(obj):
    """A map as files had it before (is_old()) made one of these, where it is, its level objects hidden; else nothing"""
    if not is_old(obj) or is_copies(obj):
        return False
    old = _native.CopiesMap(old_text(obj))
    set_map(obj, old.file(old.start))
    for level in obj.children:
        if OLD_LEVEL in level:
            level.hide_viewport = level.hide_render = True
    return True


def adopt_all(_dummy=None):
    """Every old map in the file (adopt()): as a file loads, as the add-on is turned on, as a flight starts"""
    import bpy
    for obj in bpy.data.objects:
        try:
            adopt(obj)
        except ValueError as error:
            print(f"Eternal Return: {error}")


# ----- what the flight asks (ER_OT_Fly) -----

def size_of(obj):
    """How long a map unit is in the world"""
    return float(np.linalg.norm(world_vector(obj, (1.0, 0.0, 0.0))))


def drone_size(obj):
    """How big the drone is, in map units"""
    import bpy
    camera = bpy.data.objects.get("Drone_Camera")
    return (camera.matrix_world.to_scale().x if camera is not None else 1.0) / size_of(obj)


def surface_vector(obj, camera_world):
    """From a camera (world space) to the nearest point of the nearest wall (world space; 0 on one): what auto scale
    measures to, with or without its Mesh setting, as the map has no place of its own to measure to (its origin moves
    with the drone)"""
    found = map_of(obj).measure(obj[STATE], map_point(obj, camera_world), FINEST * drone_size(obj))
    return world_vector(obj, (0.0, 0.0, 0.0) if found is None else np.array(found[1]) * found[0])


def center_vector(obj, camera_world):
    """The map has no center: zoom and orbit go about the nearest wall (core_flight.map_pivot())"""
    return np.full(3, math.inf)


def crossing(obj, start_world, end_world):
    """If a move from start to end (world space) meets a wall, how far each of its ends is from there along it (world
    units, the end's past it under 0), else None (see Surroundings.crossing())"""
    found = map_of(obj).crossing(obj[STATE], map_point(obj, start_world), map_point(obj, end_world),
                                 FINEST * drone_size(obj))
    return None if found is None else tuple(x * size_of(obj) for x in found)


def loop_factor(obj, scale):
    """The loop the map makes for a loop by scale: the nearest power of two that's no more of one, and at least one
    doubling or halving. (No more: a map three times the same, as the Cantor Cubes are, has a drone that grows and
    shrinks within a range of three, which a loop by four would be past at its other end.)"""
    if scale == 1.0:
        return 1.0
    power = max(1, math.floor(abs(math.log2(scale)) + 1.0e-6))
    return 2.0 ** (power if scale > 1.0 else -power)


def loop(obj, scale, camera_world):
    """A loop by scale (loop_factor()) about the map's origin. None: the origin doesn't move"""
    obj[STATE] = map_of(obj).scaled(obj[STATE], scale, map_point(obj, camera_world) * scale)
    return None


def at_top(obj):
    """Whether there's nothing coarser to climb into: never"""
    return False


def recenter_move(obj, camera_world):
    """The map's origin moved to the camera if that's far from it (FAR): the move in world units (the drone moves by
    minus it), or None"""
    at = map_point(obj, camera_world)
    if not float(np.linalg.norm(at)) > FAR * drone_size(obj):
        return None
    obj[STATE] = map_of(obj).moved(obj[STATE], at)
    return world_vector(obj, at)


def select_if_looking_at_it(scene, camera, rig_names=("Drone", "Drone_Camera", "clip_end")):
    """As sphere.select_if_looking_at_it(): if the click selected nothing (but the drone rig) and the drone camera's
    view center meets a map within the clip end, as it's drawn, that map is selected, the nearest one"""
    import bpy
    if camera is None or any(o.name not in rig_names for o in bpy.context.selected_objects):
        return
    ahead = -np.array(camera.matrix_world.to_3x3(), dtype=np.float64)[:, 2]
    thin = _drawing.drone_pixel if _drawing is not None else PIXEL

    def distance(obj):
        """How far ahead the map is, in world units (inf: not ahead)"""
        way = sphere.map_vector(obj, ahead)
        size = size_of(obj)
        seen = map_of(obj).seen(obj[STATE], map_point(obj, camera.matrix_world.translation),
                                way / np.linalg.norm(way), thin, camera.data.clip_end / size)
        return math.inf if seen is None else seen * size

    there = {obj: distance(obj) for obj in copies_objects(scene) if obj.visible_get() and not obj.hide_select}
    nearest = min(there, key=there.get, default=None)
    if nearest is None or not math.isfinite(there[nearest]):
        return
    for obj in bpy.context.selected_objects:
        obj.select_set(False)
    nearest.select_set(True)
    bpy.context.view_layer.objects.active = nearest


# ----- what's drawn -----

class Shown:
    """What a 3D view draws of a map: the pieces last picked for it, where its eye was then (map units at that state),
    and how far that's good for"""

    def __init__(self, number):
        self.number = number        # the view's, for the worker's picks
        self.order = None           # what was asked for: (state, eye, reach, thin, least, size)
        self.asked = None           # what's on its way
        self.kinds = []             # each kind's pieces: (their texture, how many)
        self.slack = self.thin = 0.0
        self.found = (None, None)   # a state, and where in it these pieces are: (their state's origin, its unit)
        self.last = 0.0             # when the view was last drawn

    def take(self, order, pieces):
        """The pieces picked for an order (the core's CopiesMap.pick())"""
        import gpu
        from . import copies_look
        kinds, self.slack, self.thin, _nearest = pieces
        self.order, self.found = order, (None, None)
        self.kinds = []
        for numbers in kinds:
            numbers = np.frombuffer(numbers, np.float32)
            count = min(len(numbers) // 16, MOST)
            rows = max(1, -(-count // copies_look.ACROSS))
            texels = np.zeros(rows * copies_look.ACROSS * 16, np.float32)
            texels[:count * 16] = numbers[:count * 16]
            texture = gpu.types.GPUTexture((4 * copies_look.ACROSS, rows), format='RGBA32F',
                                           data=gpu.types.Buffer('FLOAT', len(texels), texels))
            self.kinds.append((texture, count))

    def place(self, world, state):
        """Where the eye these were picked for is, in map units at a state, and how many of those a unit of theirs is"""
        if self.found[0] != state:
            self.found = (state, world.finds(state, self.order[0]))
        origin, by = self.found[1]
        return np.array(origin) + by * np.array(self.order[1]), by


class Drawing:
    """Draws the scene's maps in every 3D view: the shaders, the corners they're drawn with, and each view's pieces"""

    def __init__(self):
        self.shaders = {}           # (shape, its lattice) -> its shader
        self.corners = None         # every piece's corners' numbers, and each shape's triangles
        self.kinds = {}             # a map's text -> each of its kinds' (shader, batch, triangles a piece, uniform rows)
        self.views = {}             # (the map's session_uid, its text, the view) -> its Shown
        self.numbers = 0
        self.values = []            # this draw's uniform buffers, kept until the next draw, past their use
        self.drone_pixel = PIXEL    # the view's looking through the drone camera, for a click
        self.waiting = False
        self.waits = 0              # how many times a view had to wait for its pieces

    def batch(self, shape):
        """The batch all of a shape's pieces are drawn with, as many as are asked for: a corner's only a number"""
        import gpu
        from . import copies_look
        if self.corners is None:
            form = gpu.types.GPUVertFormat()
            form.attr_add(id="place", comp_type='U32', len=1, fetch_mode='INT')
            self.corners = gpu.types.GPUVertBuf(form, MOST * copies_look.CORNERS)
            self.corners.attr_fill("place", np.arange(MOST * copies_look.CORNERS, dtype=np.uint32))
        if shape == "cube":
            piece = np.array([[4 * face + k for k in turn] for face in range(3) for turn in ((0, 1, 2), (0, 2, 3))])
        else:
            piece = np.arange(copies_look.CORNERS).reshape(4, 3)
        triangles = piece[None] + np.arange(MOST)[:, None, None] * copies_look.CORNERS
        index = gpu.types.GPUIndexBuf(type='TRIS', seq=triangles.reshape(-1, 3).astype(np.uint32))
        return gpu.types.GPUBatch(type='TRIS', buf=self.corners, elem=index), len(piece)

    def kinds_of(self, text, world):
        """A map's kinds, ready to draw"""
        import gpu
        from . import copies_look
        found = self.kinds.get(text)
        if found is None:
            found = []
            for shape, defines, colors, shades, pixels, _factor in world.looks():
                key = (shape, defines)
                if key not in self.shaders:
                    self.shaders[key] = (copies_look.make_shader(shape, defines), *self.batch(shape))
                rows = gpu.types.GPUUniformBuf(copies_look.kind_rows(colors, shades, pixels))
                found.append((*self.shaders[key], rows))
            self.kinds[text] = found
        return found

    def draw(self, context, obj):
        """From the draw handler: this view's matrices and size, and the clip end it has"""
        import bpy
        region_data = context.region_data
        if not region_data.is_perspective:
            return
        camera = bpy.data.objects.get("Drone_Camera")
        through = region_data.view_perspective == 'CAMERA' and context.scene.camera is not None
        clip_end = context.scene.camera.data.clip_end if through else context.space_data.clip_end
        if through and context.scene.camera == camera:
            self.drone_pixel = 2.0 / (region_data.window_matrix[1][1] * context.region.height)
        self.draw_view(context.scene, obj, region_data.view_matrix, region_data.window_matrix, context.region.height,
                       clip_end, context.space_data.shading, region_data.as_pointer())

    def draw_view(self, scene, obj, view_matrix, window_matrix, height, clip_end, shading=None, key=0, wait=False):
        """Draws the map into the bound framebuffer, for a view of these matrices so many pixels high. key: the view's
        own; wait: with the pieces for just this eye, not those of a moment ago (tests)"""
        from . import copies_look
        view = np.array(view_matrix, dtype=np.float64)
        window = np.array(window_matrix, dtype=np.float64)
        eye_world = np.linalg.inv(view)[:3, 3]
        size = size_of(obj)
        eye = map_point(obj, eye_world)
        pixel = 2.0 / (window[1][1] * height)
        near = window[2][3] / (window[2][2] - 1.0)
        fog = copies_look.look_of(scene, shading)
        distance = solid_sky.fog_distance(scene) if fog is not None else 0.0
        reach = clip_end
        if distance > 0.0:
            reach = min(reach, -math.log(FOGGED) * max(*fog[0], *fog[1]) * distance)
        if not (pixel > 0.0 and near > 0.0 and reach > near and np.isfinite(eye).all()):
            return
        text, state = obj[PROPERTY], obj[STATE]
        world = map_of(obj)
        shown = self.shown_for(obj, text, key)
        self.pick(shown, world, state, eye, reach / size, pixel, near / size, wait)
        if shown.order is None:
            return
        self.show(scene, obj, shown, world, text, state, eye, view, window, reach / size, pixel, shading, fog,
                  distance)

    def shown_for(self, obj, text, key):
        now = time.perf_counter()
        name = (obj.session_uid, text, key)
        shown = self.views.get(name)
        if shown is None:
            self.views = {k: v for k, v in self.views.items() if now - v.last < KEPT}
            self.numbers += 1
            shown = self.views[name] = Shown(self.numbers)
        shown.last = now
        return shown

    def pick(self, shown, world, state, eye, reach, thin, least, wait):
        """The pieces that are done taken to be drawn, and the next asked for when they're due (map units)"""
        self.finish(world)
        gone = math.inf
        if shown.order is not None:
            _state, _eye, had_reach, had_thin, _least, _size = shown.order
            at, by = shown.place(world, state)
            gone = float(np.linalg.norm(eye - at)) / (by * shown.slack) if by > 0.0 and shown.slack > 0.0 else math.inf
            # (picked for a view that ends nearer, or a finer or a coarser one)
            if had_reach * by < reach or not 0.9 * thin <= had_thin <= 1.01 * thin:
                gone = max(gone, 1.0)
        due = gone > 0.0 if wait else gone >= MARGIN
        if not due:
            return
        order = (state, tuple(eye.tolist()), FARTHER * reach, thin, least, 1.0e-5 * reach)
        if wait or not gone < ELSEWHERE:
            self.waits += 1
            shown.take(order, world.pick(*order))
        elif shown.asked is None and world.pick_later(shown.number, *order):
            shown.asked = order
            self.watch()

    def finish(self, world):
        """What the workers have picked, given to the views that asked for it"""
        for number, pieces in world.finished():
            for shown in self.views.values():
                if shown.number == number and shown.asked is not None:
                    order, shown.asked = shown.asked, None
                    shown.take(order, pieces)

    def watch(self):
        """Has the 3D views drawn again once the pieces on their way are there: in a still view nothing else may"""
        import bpy
        if not self.waiting and not bpy.app.background:
            self.waiting = True
            bpy.app.timers.register(self.redraw_when_done, first_interval=0.01)

    def redraw_when_done(self):
        import bpy
        worlds = [world for _text, world in _maps.values()]
        asked = [shown.number for shown in self.views.values() if shown.asked is not None]
        if any(world.picking(number) for world in worlds for number in asked):
            return 0.01
        self.waiting = False
        window_manager = bpy.context.window_manager
        for window in window_manager.windows if window_manager is not None else ():
            for area in window.screen.areas:
                if area.type == 'VIEW_3D':
                    area.tag_redraw()
        return None

    def show(self, scene, obj, shown, world, text, state, eye, view, window, reach, thin, shading, fog, distance):
        import gpu
        from . import copies_look
        at, by = shown.place(world, state)
        # A unit of the pieces', in map units and in the world
        unit = by * shown.order[5]
        _origin, linear, _inverse = sphere.to_map(obj)
        length = size_of(obj)
        turn = linear / length
        # (with too many pieces for so fine a view, what's drawn is as fine as they are)
        if shown.thin > shown.order[3]:
            thin = shown.thin
        rows, matcap = copies_look.view_rows(scene, shading, view[:3, :3], turn.T, unit * length, (eye - at) / unit,
                                             reach / unit, thin, fog, distance)
        clip = np.eye(4)
        clip[:3, :3] = view[:3, :3] @ turn * (unit * length)
        clip = window @ clip
        values = np.zeros(16 + rows.size, np.float32)
        values[:16] = clip.T.ravel()         # GLSL keeps matrices by columns
        values[16:] = rows.ravel()
        values = gpu.types.GPUUniformBuf(values)
        self.values = self.values[-8:] + [values]
        diffuse, specular = copies_look.matcap_textures(matcap)
        gpu.state.depth_test_set('LESS_EQUAL')
        gpu.state.depth_mask_set(True)
        gpu.state.blend_set('NONE')
        gpu.state.face_culling_set('NONE')
        for (shader, batch, triangles, kind), (texture, count) in zip(self.kinds_of(text, world), shown.kinds):
            if count == 0:
                continue
            shader.bind()
            shader.uniform_block("copiesView", values)
            shader.uniform_block("copiesKind", kind)
            shader.uniform_sampler("pieces", texture)
            shader.uniform_sampler("matcapDiffuse", diffuse)
            shader.uniform_sampler("matcapSpecular", specular)
            batch.draw_range(shader, elem_start=0, elem_count=3 * triangles * count)
        gpu.state.depth_mask_set(False)
        gpu.state.depth_test_set('NONE')


_drawing = None


def drawing():
    global _drawing
    if _drawing is None:
        _drawing = Drawing()
    return _drawing


def draw_maps():
    import bpy
    context = bpy.context
    if context.region_data is None:
        return
    for obj in copies_objects(context.scene):
        if obj.visible_get():
            drawing().draw(context, obj)


def forget(_dummy=None):
    """After loading a file: another file's maps don't apply"""
    global _drawing
    from . import copies_look
    _maps.clear()
    copies_look.forget()
    _drawing = None


def opened(_dummy=None):
    """load_post: the last file's maps let go, this one's old ones made this kind"""
    forget()
    adopt_all()


_handles = []


def register():
    import bpy
    # After solid_sky's handler, whose fog is for the meshes: these maps have their own, drawn over it
    _handles.append(bpy.types.SpaceView3D.draw_handler_add(draw_maps, (), 'WINDOW', 'POST_VIEW'))
    handler = bpy.app.handlers.persistent(opened)
    if not any(getattr(h, "__name__", "") == "opened" and getattr(h, "__module__", "") == __name__
               for h in bpy.app.handlers.load_post):
        bpy.app.handlers.load_post.append(handler)
    # (the file that's open as the add-on is turned on: not now, when Blender lets nothing be changed)
    bpy.app.timers.register(adopt_all, first_interval=0.0)


def unregister():
    import bpy
    while _handles:
        bpy.types.SpaceView3D.draw_handler_remove(_handles.pop(), 'WINDOW')
    if bpy.app.timers.is_registered(adopt_all):
        bpy.app.timers.unregister(adopt_all)
    for h in list(bpy.app.handlers.load_post):
        if getattr(h, "__name__", "") == "opened" and getattr(h, "__module__", "") == __name__:
            bpy.app.handlers.load_post.remove(h)
    forget()
