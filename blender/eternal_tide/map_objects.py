"""A map's own objects: found, made, put right and taken away here, whichever module draws in them (surface.py its
floor, surface_substitution.py its levels' design, parts.py its 3D frames).

A map isn't one thing in Blender. It's the map's object (a surface map's: an empty at its origin, which holds its
settings and its world), and with it
- what's drawn of it: mesh objects, children of the map's object, each marked with its kind (KINDS). They're made as
  they're needed and filled as the drone flies.
- the collection of its frames' pieces, which those that hold the frames instance (parts.references())
- a surface map's mesh, in an object hidden everywhere (SOURCE), and its scaling config, a text
- the object it was made of, hidden while the map draws its shape (ORIGINAL; Tile Selected Object, tile_object.py)

What's drawn of a map is known by its parent and its kind. (Until 25 December 2026 it was by the map's name, which each
has written on it: a map renamed, or appended to a file that had one of its name, got new ones, and the old picture
stayed beside them for good.) The name is still written, and put right at a flight's start: repair().

remove() is the one way a map goes: Remove Map, a tiling that fails halfway, and sweep(), after a map's object is
deleted by hand (X), which used to leave its frames standing, unselectable.

A file holds a map without its levels' design, which is nearly all of its weight: before_save(), draw_left_out().
"""

import re

import bpy

from . import rig

# What's drawn of a map, by the property that marks an object as it. Its value is the map's object's name.
FLOOR = "surface_floor_of"
DESIGN = "surface_substitution_level_of"
FRAMES = "parts_of"
GIANTS = "parts_exact_of"
KINDS = (FLOOR, DESIGN, FRAMES, GIANTS)

# On the map's object:
SOURCE = "surface_source"        # the object of its mesh
ORIGINAL = "surface_original"    # the object it was made of (maps made since 25 December 2026)
CONFIG = "scaling_config"        # its scaling config's text
# (The last two are on the mesh's object too since 27 December 2026: it's what's left to tell them once Blender has
# freed a deleted map's object, left_sources())

LEFT_OUT = "er_design_left_out"  # in a file, that its levels' design was left out of it (before_save())

# On a collection: the pieces' settings it was made from (parts.references())
STAMP = "stamp"


# ----- found and made -----

_children = {}       # (map object's session_uid, kind) -> its objects of that kind (children())


def is_drawn(obj):
    """Whether obj is one that something of a map is drawn in"""
    return any(kind in obj for kind in KINDS)


def children(obj, kind):
    """The map's objects of a kind, by name. Kept once found (asked several times a tick, and Blender finds an object's
    children by going through every object in the file) while they're all there and the map's. Once one isn't, nothing
    is known of any map: something of it was drawn there, and is drawn again elsewhere at its next settle."""
    key = (obj.session_uid, kind)
    kept = _children.get(key)
    if kept is not None:
        try:
            if all(child.parent == obj for child in kept):
                return kept
        except ReferenceError:
            pass
        forget()
    kept = _children[key] = sorted((child for child in obj.children if kind in child), key=lambda child: child.name)
    return kept


def find_missing(obj):
    """At the start of a map's settle: whatever is drawn of it is drawn whole again if the user has deleted one of its
    own objects (in the Outliner; they can't be clicked). Until 25 December 2026 no flight started after that till an
    undo, and one in the air stopped with an error."""
    for kind in KINDS:
        children(obj, kind)


def in_view(obj):
    """Whether a map (flight.anchored_map()) is there to be flown: its object is in view, or something that's drawn of
    it. One that's hidden (H, the eye or the screen in the Outliner) or out of the view layer is as if it weren't in the
    scene. (A map's object alone may be hidden, for its axes: what's drawn of the map isn't then. A solid fractal has no
    other object.)"""
    return obj.visible_get() or any(child.visible_get() for kind in KINDS for child in children(obj, kind))


def make(obj, name, kind):
    """A new mesh object of a kind for the map: a child of its object, in its collections, hidden if the map is.
    Clicking it in flight selects the map (scaling_target)."""
    mine = children(obj, kind)
    hidden = not in_view(obj)
    child = bpy.data.objects.new(name, bpy.data.meshes.new(name))
    for collection in obj.users_collection:
        collection.objects.link(child)
    child.parent = obj
    if hidden and child.visible_get():
        child.hide_viewport = obj.hide_viewport
        child.hide_set(obj.hide_get())
    child[kind] = obj.name
    child["scaling_target"] = obj
    mine.append(child)
    return child


def home(context, obj):
    """The collection for a map of obj: the first of obj's that's seen in this view layer and can be changed, else the
    scene's own. (Any other hides the map, and an object that isn't in the view layer can't be selected.)"""
    def seen(layer):
        if not layer.exclude and layer.is_visible:
            yield layer.collection
        for child in layer.children:
            yield from seen(child)

    found = set(seen(context.view_layer.layer_collection))
    return next((collection for collection in obj.users_collection
                 if collection in found and collection.is_editable), context.scene.collection)


def map_of(obj):
    """The surface map that obj is, or that it draws something of; None for any other object"""
    if obj is None:
        return None
    found = obj.parent if is_drawn(obj) else obj
    return found if found is not None and found.get(SOURCE) is not None else None


# ----- put right -----

def repair(obj):
    """What's drawn of the map put right, at a flight's start.
    - Its objects of a kind that are named for the map as it's called now are its own. If there are any, the others are
      the picture it had under an older name, and go; if there are none, it has been renamed or appended since they were
      made, and they take its name. It has one floor.
    - Its floor and levels are scaled about the drone camera there is (surface_substitution.add_push_drivers()): the one
      they were made with may be deleted since, and Blender doesn't run a driver that reads an object that's gone. So a
      file saved after that (Add Drone deleted it, until 25 December 2026) is put right by its next flight. So are the
      drivers of one from before 27 December 2026."""
    from . import surface_substitution
    if obj.library is not None:
        return
    stale = []
    for kind in KINDS:
        mine = [child for child in obj.children if kind in child]
        named = [child for child in mine if child[kind] == obj.name]
        for child in mine:
            if not named:
                if child.name.startswith(child[kind]):
                    child.name = obj.name + child.name.removeprefix(child[kind])
                child[kind] = obj.name
            elif child not in named:
                stale.append(child)
        if kind == FLOOR:
            stale += (named or mine)[1:]
    if stale:
        remove_drawn(stale)
        # (what's drawn may have been in one of them: a map renamed in flight)
        forget()
    # Kept as they are now, by the names they have now. (Until 30 December 2026 they were only let go of here: one deleted
    # before anything asked for them again wasn't missed, as in a flight with another object selected, which leaves the
    # map alone. The next flight then didn't start, or a sphere's giant frames weren't drawn, till an undo or another
    # file.)
    for kind in KINDS:
        _children.pop((obj.session_uid, kind), None)
        children(obj, kind)
    camera = rig.drone_camera()
    for child in obj.children if camera is not None else ():
        if "sub_push" not in child or child.animation_data is None:
            continue
        surface_substitution.add_push_drivers(child)
        for fcurve in child.animation_data.drivers:
            for axis in "xyz":
                variable = fcurve.driver.variables.get(axis)
                if variable is not None and variable.targets[0].id != camera:
                    variable.targets[0].id = camera


# ----- taken away -----

def remove_object(obj):
    """Remove an object, and its mesh if nothing else has it"""
    data = obj.data
    bpy.data.objects.remove(obj)
    if isinstance(data, bpy.types.Mesh) and data.users == 0:
        bpy.data.meshes.remove(data)


def remove_drawn(drawn):
    """Remove these objects that something of a map is drawn in, and the collections of pieces that nothing instances
    now"""
    for child in drawn:
        remove_object(child)
    for collection in list(bpy.data.collections):
        if STAMP in collection and collection.users == 0:
            for piece in list(collection.objects):
                remove_object(piece)
            bpy.data.collections.remove(collection)


def put_pieces_away():
    """The collections of maps' pieces taken out of the scenes: they're there to be instanced. (File > Append of a
    collection with a map in it puts what's in no scene of that file into this one's. Until 27 December 2026 they stayed
    there, as loose posts and beams at the world's origin, in renders too, and after Remove Map.) Only what a map's
    frames instance, and nothing that the user has put an object of their own in."""
    from . import parts
    found = {parts.pieces_instanced(child) for child in bpy.data.objects if FRAMES in child and child.library is None}
    for collection in found - {None}:
        if STAMP not in collection or any(".parts.ref." not in obj.name for obj in collection.objects):
            continue
        for above in (*(scene.collection for scene in bpy.data.scenes), *bpy.data.collections):
            # (Blender changes no collection of a linked file's, overridden or not)
            if above.is_editable and above.override_library is None \
                    and any(child == collection for child in above.children):
                above.children.unlink(collection)


def original_of(obj):
    """The object a map was made of, or None if it's gone or not known. A map from before 25 December 2026 has it only
    in its mesh's name: "<object> Map Source", both with a number after it if they were appended."""
    found = obj.get(ORIGINAL)
    if found is None and obj.get(SOURCE) is not None:
        named = re.fullmatch(r"(.+) Map Source(\.\d+)?", obj[SOURCE].name)
        names = (named[1] + (named[2] or ""), named[1]) if named else ()
        # (tiling hid it: any other's another object of that name, or has been shown again)
        found = next((other for other in map(bpy.data.objects.get, names) if other is not None and other.hide_render),
                     None)
    return found if found is not None and found.users_collection else None


def place_of(obj, worked_out=True):
    """An object's place in the world. Blender works it out for what's in the view layer, but for what's disabled in
    viewports, and for what those hang on; and not yet as a file opens (worked_out False). Any other's is told from the
    transforms in the file, its own and its parents'. (Until 27 December 2026 the user's object let go of by a map was
    put at the world's origin, at scale 1: what Blender has for a place it hasn't worked out.)"""
    graph = bpy.context.view_layer.depsgraph if worked_out else None
    known = graph is not None and obj.evaluated_get(graph).is_evaluated
    # (a bone's or a vertex's place is Blender's to work out)
    if known or (obj.parent is not None and obj.parent_type != 'OBJECT'):
        return obj.matrix_world.copy()
    if obj.parent is None:
        return obj.matrix_basis.copy()
    return place_of(obj.parent, worked_out) @ obj.matrix_parent_inverse @ obj.matrix_basis


def remove(obj, show=True, worked_out=True):
    """Remove a map with all that's its own: what's drawn of it, its mesh and its config. The user's own objects
    parented to it stay where they are (place_of()). The object it was made of is shown again (with show), and
    returned."""
    had = original_of(obj), obj.get(SOURCE), obj.get(CONFIG)
    drawn = [child for child in obj.children if is_drawn(child)]
    # (told while what's drawn of it is there: a map deleted by hand has a place in the view layer by that alone)
    placed = [(child, place_of(child, worked_out)) for child in obj.children if not is_drawn(child)]
    remove_drawn(drawn)
    for child, place in placed:
        child.parent = None
        child.matrix_world = place
    bpy.data.objects.remove(obj)
    forget()
    return let_go(*had, show)


def let_go(original, source, config, show):
    """What a map had that's gone: its mesh's object and its config go, and the object it was made of is shown again
    (with show), and returned. What another map has too (one duplicated from this one) stays, and so does what isn't the
    add-on's to delete: a mesh that's an object of the scene, a config from a file, or one another object has."""
    maps = [obj for obj in bpy.data.objects if obj.get(SOURCE) is not None]
    others = [obj for obj in bpy.data.objects if obj != source]
    if source is not None and is_hidden_source(source) and not any(obj[SOURCE] == source for obj in maps):
        remove_object(source)
    if isinstance(config, bpy.types.Text) and not any(obj.get(CONFIG) == config for obj in others) \
            and config.is_in_memory and re.search(r" config(\.\d+)?$", config.name):
        bpy.data.texts.remove(config)
    if original is None or not show or any(original_of(obj) == original for obj in maps):
        return None
    if original.is_editable:
        original.hide_render = False
    if original.name in bpy.context.view_layer.objects:
        original.hide_set(False)
    return original


def is_hidden_source(obj):
    """Whether obj is hidden everywhere, as the object of a map's mesh is made"""
    return obj.hide_viewport and obj.hide_render and obj.hide_select


def left_sources():
    """The objects of the meshes of maps that are gone. Blender frees a deleted map's object at once if nothing names
    it: a copy (Shift+D) before it's first drawn, any map by Delete Global or a script's bpy.data.objects.remove().
    (What was drawn of the last two stays: it has no parent then, as what the user has let go of to keep it. Until 27
    December 2026 the object a map was made of stayed hidden then, in the view and in renders.)"""
    marked = [obj for obj in bpy.data.objects
              if ORIGINAL in obj and SOURCE not in obj and obj.library is None and is_hidden_source(obj)]
    if not marked:
        return []
    had = {obj[SOURCE] for obj in bpy.data.objects if obj.get(SOURCE) is not None}
    return [obj for obj in marked if obj not in had]


def deleted_maps():
    """The maps whose object was deleted by hand, with something of them still in the file. Blender keeps a deleted
    object, in no collection, as long as others name it: its children, for their parent."""
    found = {obj.parent for obj in bpy.data.objects if obj.parent is not None and is_drawn(obj)}
    found.update(obj for obj in bpy.data.objects if obj.get(SOURCE) is not None)
    return [obj for obj in found if obj.library is None and not obj.users_collection]


def sweep(loading=False):
    """What's left of maps deleted by hand removed, the objects they were made of shown again (but as a file opens,
    which has them as they're to be). A deleted object that a map was made of is let go of, or every save would hold
    it. It comes after the Delete's undo step, and is in none: before_undo()."""
    global _swept
    for obj in deleted_maps():
        remove(obj, not loading, not loading)
        _swept = True
    for source in left_sources():
        let_go(original_of(source), source, source.get(CONFIG), not loading)
        _swept = True
    for obj in bpy.data.objects:
        original = obj.get(ORIGINAL)
        if original is not None and obj.library is None and not original.users_collection:
            del obj[ORIGINAL]
            _swept = True


# ----- undone -----

# The first Blender whose undo doesn't mix data-blocks up (before_undo())
MENDED = (5, 4, 0)

# The tool settings that a step of a mesh's Edit Mode has its own of
MESH_STEPS = {"mesh_select_mode", "uv_select_mode", "uv_sticky_select_mode", "use_uv_select_sync", "use_uv_select_island"}

# Since the file was opened: whether sweep() has changed it, the data-blocks that Blender has read, by their session_uid
# (None: not known, as the add-on was switched on since), and whether one of them is gone
_swept, _read, _lost = False, None, False
# While an undo is made: the data-blocks there were before it, and for one that reads the whole file the preferences set
# aside and each scene's cursor and tool settings
_before, _preferences, _tools = set(), None, {}


def there():
    """The session_uid of every data-block in the file"""
    kinds = (getattr(bpy.data, kind.identifier) for kind in bpy.data.bl_rna.properties if kind.type == 'COLLECTION')
    return {block.session_uid for blocks in kinds for block in blocks}


def settings(owner):
    """What can be set of owner (a scene's cursor or its tool settings) and of what it holds, by name, but for the
    data-blocks it names (a brush, a palette)"""
    found = {}
    for kind in owner.bl_rna.properties:
        # (the cursor's matrix is told by the rest)
        if kind.identifier in {"rna_type", "matrix"}:
            continue
        value = getattr(owner, kind.identifier)
        if kind.type == 'POINTER' and value is not None and not isinstance(value, bpy.types.ID):
            found[kind.identifier] = settings(value)
        elif kind.type not in {'POINTER', 'COLLECTION'} and not kind.is_readonly:
            found[kind.identifier] = value[:] if getattr(kind, "is_array", False) else value
    return found


def set_again(owner, wanted):
    """Whatever isn't as settings() found it, set so"""
    now = settings(owner)
    for name, value in wanted.items():
        if name in now and now[name] != value:
            if isinstance(value, dict):
                set_again(getattr(owner, name), value)
                continue
            try:
                setattr(owner, name, value)
            except TypeError:
                # (one that this step's file doesn't have: the weight tool of hair that's not there yet)
                pass


@bpy.app.handlers.persistent
def before_undo(_scene=None, _depsgraph=None):
    """An undo or a redo is Blender's own, which reads what differs between its two steps, or it reads all of the file:
    - Once a data-block that was read, from a file or by an undo, is gone. Before 5.4 Blender's own then mixes some up
      now and then, or crashes: it reads each at some place in memory, and has what names that place name the one it has
      read. But that may be where the step still has the one that's gone, so whatever named it now names itself, or
      nothing. (Blender's #167406, mended on 3 December 2026 for 5.4 alone. Until 30 December 2026, in a file opened from
      disk: after Ctrl+Z a constraint to a deleted object was to its own, or a collection fell out of the scene. One made
      since the file was opened lies where nothing is read to, so an undo past it is safe.)
    - After sweep(). Blender's own leaves the rest as it finds it: as sweep() made it, which is in neither step. (Until
      27 December 2026, after a map's Delete and Ctrl+Z, an object parented to the map had no parent, a constraint to it
      no target, the object it was made of was rendered inside it, and a map in another collection than its parts wasn't
      seen.)
    So does every one after that until another file is opened, as one that read it all has put everything elsewhere. What
    it costs: a simulation that isn't baked starts anew at each, slow modifiers are worked out again, and one in a heavy
    file (10 million points) takes half a second in place of a sixth. Blender's own keeps the 3D cursor and the tool
    settings as they are now, so here they're put back after it, but for what's been picked or drawn since the step for
    painting (brushes, palettes and their colors, images) and the curves among them."""
    global _before, _preferences, _lost
    preferences = bpy.context.preferences
    view, experimental = preferences.view, preferences.experimental
    _before = there()
    _lost = _lost or _read is None or not _read <= _before
    whole = _swept or _lost and bpy.app.version < MENDED
    if whole and _preferences is None and hasattr(experimental, "use_undo_legacy"):
        _preferences = view.show_developer_ui, experimental.use_undo_legacy, preferences.is_dirty
        # (an experimental one counts only with Developer Extras on)
        view.show_developer_ui = experimental.use_undo_legacy = True
        _tools.update((scene.session_uid, (settings(scene.cursor), settings(scene.tool_settings)))
                      for scene in bpy.data.scenes)


@bpy.app.handlers.persistent
def after_undo(_scene=None, _depsgraph=None):
    """After an undo or a redo the file's objects are others than those drawn in, some of them gone. (Until 25 December
    2026, after an undo that went back past a flight, no flight started till another file was loaded.) Back at a
    Delete's step, what it left of a map is swept again, and once more a moment later, as Adjust Last Operation deletes
    it anew after the undo: Blender doesn't say what has changed after one that read the whole file (after_update())."""
    global _preferences
    preferences = bpy.context.preferences
    whole = _preferences is not None
    if whole:
        preferences.view.show_developer_ui, preferences.experimental.use_undo_legacy, dirty = _preferences
        preferences.is_dirty, _preferences = dirty, None
    if _read is not None:
        _read.update(there() - _before)
    forget()
    # (after one that read the whole file no object has its place in the world yet, and the operator of an Adjust Last
    # Operation may ask for it)
    if whole or deleted_maps() or left_sources():
        bpy.context.view_layer.update()
        sweep()
    if not bpy.app.timers.is_registered(sweep):
        bpy.app.timers.register(sweep)
    draw_soon()
    for scene in bpy.data.scenes if whole else ():
        if scene.session_uid in _tools and scene.library is None:
            cursor, tools = _tools[scene.session_uid]
            if bpy.context.mode == 'EDIT_MESH':
                tools = {name: value for name, value in tools.items() if name not in MESH_STEPS}
            # (twice: one may change another, as which way the cursor's turn is told in does the turn)
            for owner, wanted in ((scene.cursor, cursor), (scene.tool_settings, tools)) * 2:
                set_again(owner, wanted)
    _tools.clear()


# ----- saved without its weight -----

# What's put back once a file is written: the maps marked, and the levels' objects with their meshes and those that
# stand in for them
_marked, _aside = [], []


@bpy.app.handlers.persistent
def before_save(_path=None):
    """The levels' design left out of the file that's about to be written: one tiled Suzanne weighed 9 MB with it, 30
    after a dive, and weighs 1 and 2 without. A map is drawn whole again as its file opens (draw_left_out()). Its floor
    and its frames are kept, so it still shows its shape in the file's thumbnail, linked to another file, and in a
    Blender without the add-on. (Blender writes no mesh that no object has, so an empty one takes each one's place and
    name while it writes.)"""
    from . import sphere, surface
    after_save()
    if rig.drone_camera() is None or sphere.drone_clip_end() <= 0.0:
        return
    for obj in surface.surface_objects(bpy.context.scene):
        levels = [child for child in children(obj, DESIGN) if len(child.data.vertices) and child.mode == 'OBJECT']
        if not levels or obj.library is not None:
            continue
        try:
            surface.flown_of(obj)
        except ValueError:
            # (nothing could draw it again)
            continue
        obj[LEFT_OUT] = True
        _marked.append(obj)
        for child in levels:
            mesh, name = child.data, child.data.name
            empty = bpy.data.meshes.new(name)
            for material in mesh.materials:
                empty.materials.append(material)
            mesh.name = f"{name} (drawn)"
            empty.name = name
            child.data = empty
            _aside.append((child, mesh, empty, name))


@bpy.app.handlers.persistent
def after_save(_path=None):
    """What before_save() left out put back, whether the file was written or not"""
    while _aside:
        child, mesh, empty, name = _aside.pop()
        child.data = mesh
        bpy.data.meshes.remove(empty)
        mesh.name = name
    while _marked:
        _marked.pop().pop(LEFT_OUT, None)


def draw_soon():
    """draw_left_out() once Blender has worked the scene out: a file just opened has no object's place yet, nor has one
    after an undo. (Nor does it say when: it calls no handler of its dependency graph's then.)"""
    if not bpy.app.timers.is_registered(draw_left_out):
        bpy.app.timers.register(draw_left_out)


@bpy.app.handlers.persistent
def draw_left_out(_scene=None, _depsgraph=None):
    """The maps of the scene that came from a file without their levels' design drawn whole, as a flight's start draws
    them. (Before a render too: a Blender without a window runs no timers.)"""
    from . import parts, sphere, surface
    found = [obj for obj in bpy.context.scene.objects if LEFT_OUT in obj and obj.library is None]
    camera = rig.drone_camera()
    if not found or camera is None or sphere.drone_clip_end() <= 0.0:
        return
    bpy.context.view_layer.update()
    for obj in found:
        del obj[LEFT_OUT]
        try:
            surface.settle(obj, camera.matrix_world.translation)
            if parts.is_parts(obj):
                parts.settle(obj, camera.matrix_world.translation)
        except ValueError as error:
            print(f"{obj.name} can't be drawn: {error}")


# ----- forgotten -----

def forget():
    """Nothing known of any map, nor of what's drawn of it: each is read, found and built again at its next settle"""
    from . import parts, surface, surface_substitution
    _children.clear()
    surface.forget()
    surface_substitution.forget()
    parts.forget()


@bpy.app.handlers.persistent
def after_load(_path=None):
    """Another file's maps don't apply. What an older version left of maps deleted or appended in this one goes; the
    objects they were made of stay as the file has them."""
    global _swept, _read, _lost
    forget()
    put_pieces_away()
    sweep(loading=True)
    _swept, _read, _lost = False, there(), False
    draw_soon()


@bpy.app.handlers.persistent
def after_import(_context=None):
    """Maps appended from another file are drawn whole, and by their pieces' instances alone"""
    if _read is not None:
        _read.update(there())
    put_pieces_away()
    draw_soon()


@bpy.app.handlers.persistent
def after_update(_scene, depsgraph=None):
    """An object deleted leaves a collection, so nothing's looked for after any other change. (While the timeline plays,
    it's a frame's change that Blender works that out in.)"""
    if depsgraph is not None and depsgraph.mode == 'VIEWPORT' and depsgraph.id_type_updated('COLLECTION'):
        sweep()


HANDLERS = (("load_post", after_load), ("undo_pre", before_undo), ("redo_pre", before_undo),
            ("undo_post", after_undo), ("redo_post", after_undo),
            ("blend_import_post", after_import), ("depsgraph_update_post", after_update),
            ("frame_change_post", after_update), ("save_pre", before_save), ("save_post", after_save),
            ("save_post_fail", after_save), ("render_init", draw_left_out))


def is_ours(handler):
    """Whether a handler is one of this module's, from before a reload too"""
    return getattr(handler, "__module__", "") == __name__


def register():
    global _read
    unregister()
    # (what's been read since it was switched off isn't known)
    _read = None
    for name, handler in HANDLERS:
        getattr(bpy.app.handlers, name).append(handler)


def unregister():
    for name, _handler in HANDLERS:
        handlers = getattr(bpy.app.handlers, name)
        for handler in filter(is_ours, list(handlers)):
            handlers.remove(handler)
    for timer in (draw_left_out, sweep):
        if bpy.app.timers.is_registered(timer):
            bpy.app.timers.unregister(timer)
