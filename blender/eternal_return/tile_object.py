"""Tile Selected Object (phase 7 of the engines' plan): any object made an endless surface map from the sidebar, the map
build scripts' setup moved into the add-on. The object's shape is laid out once, now, as the map's
mesh (layout.py): as about so many quads, near square on the shape (Blender's QuadriFlow, regularized(), and on a
smooth surface fit()), or triangles, near equilateral (triangulated()), or its own faces as they are. That mesh is the
map's top level, every face splitting factor x factor forever below it (surface.py; with a face of more than 4 sides,
the top level is a quad at each corner of every face), with a floor motif on every level's cells and open frames
standing on the lattice (designs.py's looks), and a scaling config that loops and scales the drone with it. A Penrose
floor cuts the tiles in rhombs, one at each corner, each splitting by Penrose's rule (surface_substitution.py). The
object itself is hidden, not changed; Ctrl+Z takes it all back, and so does Remove Map (map_objects.remove()), any time
later.

make_map() is the whole setup, without the button: what a build script calls for the same map.
"""

import contextlib
import math
import os

import bpy
import numpy as np
from mathutils import Vector

from . import designs
from . import layout
from . import map_objects
from . import parts
from . import rig
from . import surface
from . import surface_substitution

# The map's settings ("surface") other than its factor and chart, as every surface map's
MAP_SETTINGS = {"rho": 1.0, "window": 1.25, "floor_cells": 4.0}
# The settle that draws the map before the button returns: at most this many seconds of the frames' builds
SETTLE_BUDGET = 10.0
# A face's corner this wide or wider (turned in, say) has no rhomb of a Penrose floor's: it would fold over or be flat
WIDEST_CORNER = math.radians(175.0)


def smooth_chart(sides):
    """The smooth surface (surface.py's "chart") a mesh of faces with these numbers of sides has: Catmull-Clark's for
    quads, Loop's for triangles, Stam and Loop's for both; with a face of more sides, Catmull-Clark's (every face is
    flown in quads, one at each corner)"""
    if all(s == 4 for s in sides) or max(sides) > 4:
        return "catmull_clark"
    if all(s == 3 for s in sides):
        return "loop"
    return "stam_loop"


def wind_alike(bm):
    """The faces of bm turned over that are wound against the rest of their part of it (turned inside out, as a mesh
    modeled by hand can have some): a map's floor and frames stand on the side a face looks to. A part's faces are wound
    in two ways then, and those with less area together are turned over. One wound alike stays as it is, looking in or
    out, and so does one that can't be (a band with one twist)."""
    if all(edge.is_contiguous or edge.is_boundary for edge in bm.edges):
        return
    against = {}
    for first in bm.faces:
        if first in against:
            continue
        against[first] = False
        part, twisted = [first], False
        for face in part:
            for corner in face.loops:
                beyond = corner.link_loop_radial_next
                # (Two faces wound alike go along the edge they share opposite ways)
                other = against[face] != (beyond.vert == corner.vert and beyond != corner)
                if beyond.face not in against:
                    against[beyond.face] = other
                    part.append(beyond.face)
                twisted |= against[beyond.face] != other
        areas = [0.0, 0.0]
        for face in part:
            areas[against[face]] += face.calc_area()
        if not twisted:
            for face in part:
                if against[face] == (areas[1] <= areas[0]):
                    face.normal_flip()


def own_faces(obj, depsgraph, rhombs=False, smooth=False):
    """obj's own faces (modifiers applied, in world coordinates) as a map's mesh, vertices and edges on no face left out
    (the map's lattice is its faces'), its faces wound alike. rhombs: for corner_rhombs(), which cuts one at each
    corner: a face of more than 4 sides with a corner too wide for one is cut into triangles. smooth: for a smooth
    surface, which takes each corner's faces one after another round it, joined by their edges: not two parts that meet
    in a corner alone."""
    import bmesh
    mesh = layout.world_mesh(obj, depsgraph)
    bm = bmesh.new()
    bm.from_mesh(mesh)
    bmesh.ops.delete(bm, geom=[v for v in bm.verts if not v.link_faces], context='VERTS')
    bmesh.ops.delete(bm, geom=[e for e in bm.edges if not e.link_faces], context='EDGES')
    if rhombs:
        fits = lambda f: all(corner.is_convex and corner.calc_angle() < WIDEST_CORNER for corner in f.loops)
        bmesh.ops.triangulate(bm, faces=[f for f in bm.faces if len(f.verts) > 4 and not fits(f)])
    wind_alike(bm)
    round_corners = all(v.is_manifold for v in bm.verts)
    bm.to_mesh(mesh)
    bm.free()
    mesh.update()
    if not len(mesh.polygons):
        bpy.data.meshes.remove(mesh)
        raise ValueError(f"{obj.name} has no faces to tile")
    if not layout.manifold(mesh):
        bpy.data.meshes.remove(mesh)
        raise ValueError(f"{obj.name}'s faces meet three or more at an edge: lay it out as quads instead")
    if smooth and not round_corners:
        bpy.data.meshes.remove(mesh)
        raise ValueError(f"{obj.name} has parts that meet in a corner alone: lay it out as quads instead, or turn "
                         "Smooth off")
    return mesh


def fitted(mesh, chart):
    """mesh's points moved so its smooth surface (chart) passes through them (layout.fit()): a subdivision surface
    shrinks inside its mesh"""
    points, _miss, _rounds = layout.fit(layout.points_of(mesh), [tuple(p.vertices) for p in mesh.polygons], chart)
    mesh.vertices.foreach_set("co", points.astype(np.float32).ravel())
    mesh.update()


def viewer_point(context):
    """Where the map is seen from: the drone camera, else the 3D view's eye, else None"""
    camera = context.scene.drone_rig.camera
    if camera is not None:
        return Vector(camera.matrix_world.translation)
    region = getattr(context, "region_data", None)
    if region is not None:
        return Vector(region.view_matrix.inverted().translation)
    return None


def make_map(context, obj, tiles_as="quads", tiles=layout.LAYOUT_FACES, smooth=True, floor="strapwork", frames=True,
             factor=2, merge=False):
    """obj made an endless surface map (see the module's docstring): its shape laid out as about tiles quads
    (tiles_as "quads") or triangles ("triangles"), or its own faces ("faces"); on its smooth surface (smooth) or its
    faces' flat ones; with the floor motif (designs.FLOORS) and the open frames (frames), each level's cells factor x
    factor of the one above's. A substitution rule's floor (designs.RULES: Penrose) cuts the tiles in its own,
    one rhomb at each tile's corner (layout.corner_rhombs()), about tiles of them, each splitting by its rule.
    Returns (the map's object, what was done: faces, corners of other than 4 faces (6 for triangles), chart). An error
    leaves the file as it was."""
    rule = floor if floor in designs.RULES else None
    factor = 2 if rule else int(factor)
    # First the map worked out, which may fail: its mesh, and the map as the engine flies it. Then the scene changed.
    mesh, flat, notes, done = laid_mesh(context, obj, tiles_as, tiles, smooth, rule, merge)
    sides = [len(p.vertices) for p in mesh.polygons]
    chart = smooth_chart(sides) if smooth else "bilinear"
    with contextlib.ExitStack() as undo:
        empty, eye = map_object(context, obj, mesh, flat, chart, floor, frames, factor)
        undo.callback(map_objects.remove, empty, show=False)
        try:
            surface.flown_of(empty)
            refused = None
        except ValueError as error:
            refused = error
        if refused is None:
            show_map(context, obj, empty, undo)
            if eye is not None and surface.drone_clip_end() > 0.0:
                # Drawn as the drone sees it now (else at the next flight's start)
                surface.settle(empty, eye)
                if frames:
                    parts.settle(empty, eye, budget=SETTLE_BUDGET)
            undo.pop_all()
    if refused is not None:
        # The engine has a smooth surface's points only at halves, quarters and so on along its open edges, and where
        # quads meet triangles: not where a rule's tiles split, nor those split in 3 or 5
        if chart == "bilinear" or not (rule or factor & (factor - 1)):
            raise refused
        empty, done = make_map(context, obj, tiles_as, tiles, False, floor, frames, factor, merge)
        what = f"a {rule.capitalize()} floor" if rule else f"Split {factor}"
        done["notes"].append(f"not smooth: {what} can't be, on a shape with open edges, or of quads and triangles")
        return empty, done
    if not obj.is_editable:
        notes.append(f"{obj.name} still renders, as it's a linked library's")
    tiles, valences = len(sides), layout.valences([tuple(p.vertices) for p in mesh.polygons])
    if max(sides) > 4:
        # (flown in a tile at each corner of every face, a face's middle a corner of as many)
        middles = np.bincount(sides, minlength=len(valences))
        tiles, valences = sum(sides), middles + np.pad(valences, (0, len(middles) - len(valences)))
    regular = 6 if all(s == 3 for s in sides) else 4
    done = {"faces": tiles, "corners": {k: int(c) for k, c in enumerate(valences) if c and k != regular},
            "notes": notes,
            "chart": chart, **{k: v for k, v in done.items() if k in ("voxels", "ring")}}
    return empty, done


def laid_mesh(context, obj, tiles_as, tiles, smooth, rule, merge):
    """The mesh of a map of obj (make_map()'s settings, rule: the floor's substitution rule or None), its corners where
    the map's surface passes through the shape: (the mesh, the vertices that are no special point of a rule's, notes for
    the user, what layout.laid_out() did)"""
    notes = []
    if rule and tiles_as == "triangles":
        # A triangle's corner rhombs have corners of 3 and 6 rhombs (its middle, its corners): every one is an
        # irregular face of the smooth surface, a point at a time to work out (an icosphere's took 13 s to draw where
        # a quad layout's take 1), and its stars of rhombs are three times as many
        tiles_as = "quads"
        notes.append(f"{rule.capitalize()} laid out as quads")
    laid = tiles_as in ("quads", "triangles")
    if laid:
        triangles = tiles_as == "triangles"
        smooth_kind = "loop" if triangles else "catmull_clark"
        # (A rule's rhombs: one at each corner of a quad, 4 of them)
        count = int(tiles) // 4 if rule else int(tiles)
        # (... and on a smooth surface its holes filled: the monkey's eye sockets are open)
        mesh, done = layout.laid_out(obj, max(count, 1), chart=smooth_kind if smooth else "bilinear", merge=merge,
                                     triangles=triangles, fill=bool(rule) and smooth)
        if done.get("ring"):
            notes.append("one hole: laid out conformally, every corner regular")
    else:
        mesh, done = own_faces(obj, context.evaluated_depsgraph_get(), rhombs=bool(rule), smooth=smooth), {}
    flat = None
    if rule:
        # Laid out as smooth quads, the rhombs take Catmull-Clark's first split's points: their surface is the
        # layout's (fit to the shape already); from its own faces, their own corners and middles, fit below
        exact = laid and smooth
        rhombs, flat = layout.corner_rhombs(mesh, smooth=exact)
        bpy.data.meshes.remove(mesh)
        mesh, laid = rhombs, exact
    chart = smooth_chart([len(p.vertices) for p in mesh.polygons]) if smooth else "bilinear"
    if chart != "bilinear" and not laid:
        # (laid_out() fit its faces already)
        fitted(mesh, chart)
    designs.face_tones(mesh)
    return mesh, flat, notes, done


def map_object(context, obj, mesh, flat, chart, floor, frames, factor):
    """The object of a map of obj with this mesh (laid_mesh()), its settings and its config, in no collection yet:
    (the object, where it's seen from)"""
    rule = floor if floor in designs.RULES else None
    name = obj.name + " Map"
    mesh.name = name + " Source"
    source = bpy.data.objects.new(mesh.name, mesh)
    # (nothing asks for it but the map; its marks are the add-on's to delete it by, map_objects.remove())
    source.hide_viewport = source.hide_render = source.hide_select = True

    # The anchor, where the map is exact from: the vertex nearest where it's seen from (on a rule's rhombs, one that
    # isn't a special point if there are any: diving at one is diving at a star of 4 or 6 rhombs)
    points = layout.points_of(mesh)
    eye = viewer_point(context)
    choices = np.array(flat if flat else range(len(points)), dtype=np.int64)
    vertex = int(choices[np.argmin(np.linalg.norm(points[choices] - np.array(eye), axis=1))]) if eye is not None \
        else int(choices[0])
    empty = bpy.data.objects.new(name, None)
    empty.empty_display_type = 'PLAIN_AXES'
    # Drawn as nothing: the drone's clicks select the map, and its cross showed in the selection's orange
    empty.empty_display_size = 0.0
    empty[surface.PROPERTY] = {**MAP_SETTINGS, "factor": factor, "chart": chart, **({"rule": rule} if rule else {})}
    empty[map_objects.SOURCE] = source
    empty[map_objects.ORIGINAL] = obj
    # The map's origin is its anchor's point (on a smooth chart the vertex's limit position)
    empty.location = Vector(layout.surface_points(mesh, chart)[vertex])
    empty[surface.STATE] = surface.top_state(vertex)
    if frames:
        empty[parts.PROPERTY] = designs.frames_settings(rule=rule or "square")
    motif = designs.floor_settings(floor, triangles=all(len(p.vertices) == 3 for p in mesh.polygons))
    if motif is not None:
        empty[surface_substitution.PROPERTY] = motif

    config = bpy.data.texts.new(name + " config")
    config.write(designs.scaling_config(factor))
    empty[map_objects.CONFIG] = config
    source[map_objects.ORIGINAL], source[map_objects.CONFIG] = obj, config
    return empty, eye


def show_map(context, obj, empty, undo):
    """obj's map (map_object()) put in the scene in its place, and selected; undo: what takes that back"""
    collection = map_objects.home(context, obj)
    collection.objects.link(empty[map_objects.SOURCE])
    collection.objects.link(empty)
    if "default_config" not in bpy.data.texts:
        # What the drone goes back to when it lets go of the map (flight.py applies it on deselecting)
        with open(os.path.join(os.path.dirname(__file__), "default_config.json")) as f:
            default = bpy.data.texts.new("default_config")
            default.write(f.read())
        undo.callback(bpy.data.texts.remove, default)

    layer = context.view_layer
    undo.callback(setattr, layer.objects, "active", layer.objects.active)
    for other in context.selected_objects:
        undo.callback(other.select_set, True)
        other.select_set(False)
    # The original hidden, as it's drawn and as it renders: the map draws its shape now. (One of a linked library can be
    # hidden only in this view layer, and still renders.)
    undo.callback(obj.hide_set, obj.hide_get())
    obj.hide_set(True)
    if obj.is_editable:
        undo.callback(setattr, obj, "hide_render", obj.hide_render)
        obj.hide_render = True
    empty.select_set(True)
    layer.objects.active = empty
    layer.update()


def tileable(obj):
    """Whether obj has a shape to tile, and isn't a map already or a part of one"""
    return (obj is not None and obj.type in {'MESH', 'CURVE', 'SURFACE', 'META', 'FONT'}
            and not surface.is_surface(obj) and not map_objects.is_drawn(obj)
            and not rig.is_drone(obj))


class ER_OT_TileObject(bpy.types.Operator):
    """Make the selected object an endless map: its surface tiled, every tile splitting forever, with a floor motif and
    3D frames at every level. The object is hidden, not changed"""
    bl_idname = "er.tile_object"
    bl_label = "Tile Selected Object"
    bl_options = {'REGISTER', 'UNDO'}

    layout_kind: bpy.props.EnumProperty(
        name="Tiles", description="What the map's biggest tiles are",
        items=(('QUADS', "Laid Out Quads", "About so many quads laid over the shape, near square everywhere on it"),
               ('TRIANGLES', "Laid Out Triangles", "About so many triangles laid over the shape, near equilateral "
                "everywhere on it"),
               ('FACES', "Own Faces", "The object's own faces as they are (with any of more than 4 sides, "
                "every face is cut into a tile at each corner)")),
        default='QUADS')
    tiles: bpy.props.IntProperty(name="Tile Count", description="About how many tiles to lay the shape out in: fewer "
                                 "make bigger tiles, and the surface follows the shape less closely",
                                 default=layout.LAYOUT_FACES, min=50, soft_max=5000)
    smooth: bpy.props.BoolProperty(name="Smooth", description="Fly over the faces' smooth subdivision surface, not "
                                   "their flat ones", default=True)
    merge: bpy.props.BoolProperty(name="Merge Parts", description="Make overlapping parts one surface first (slower; "
                                  "a shape that isn't one closed surface is merged anyway)", default=False)
    floor: bpy.props.EnumProperty(name="Floor", description="The motif drawn on every level's tiles",
                                  items=designs.FLOORS, default="strapwork")
    frames: bpy.props.BoolProperty(name="Frames", description="Open 3D frames, posts and beams, standing on "
                                   "every level's tiles", default=True)
    factor: bpy.props.IntProperty(name="Split", description="How many ways each level's tiles split along a side "
                                  "at the next (the map loops by its powers)", default=2, min=2, max=5)

    @classmethod
    def poll(cls, context):
        return (context.mode == 'OBJECT' and tileable(context.active_object)
                and not getattr(context.window_manager, "er_fly_modal_running", False))

    def invoke(self, context, event):
        return context.window_manager.invoke_props_dialog(self, width=320)

    def draw(self, context):
        column = self.layout.column()
        column.use_property_split = True
        column.prop(self, "layout_kind")
        if self.layout_kind != 'FACES':
            column.prop(self, "tiles")
            column.prop(self, "merge")
        column.prop(self, "smooth")
        column.prop(self, "floor")
        column.prop(self, "frames")
        if self.floor not in designs.RULES:
            # (A rule's tiles split by its own ratio: Penrose's by phi)
            column.prop(self, "factor")

    def execute(self, context):
        obj = context.active_object
        wm = context.window_manager
        wm.progress_begin(0, 1)
        try:
            empty, done = make_map(context, obj, tiles_as=self.layout_kind.lower(), tiles=self.tiles,
                                   smooth=self.smooth, floor=self.floor, frames=self.frames, factor=self.factor,
                                   merge=self.merge)
        except (ValueError, RuntimeError) as error:
            self.report({'ERROR'}, str(error))
            return {'CANCELLED'}
        finally:
            wm.progress_end()
        odd = ", ".join(f"{count} of {k}" for k, count in sorted(done["corners"].items()))
        message = (f"{empty.name}: {done['faces']} tiles" + (f", corners {odd}" if odd else "")
                   + "".join(f"; {note}" for note in done["notes"]) + f"; {obj.name} hidden")
        space = context.space_data
        if (space is not None and space.type == 'VIEW_3D' and space.shading.type == 'SOLID'
                and space.shading.color_type != 'VERTEX'):
            # The map's colors are its meshes' "Col" attributes, which Solid mode shows colored by Attribute (by
            # Material, the whole map is its one material's color)
            space.shading.color_type = 'VERTEX'
            message += "; Solid view colored by Attribute"
        self.report({'INFO'}, message)
        return {'FINISHED'}


class ER_OT_RemoveMap(bpy.types.Operator):
    """Remove the selected map, with everything made for it, and show the object it was made of again"""
    bl_idname = "er.remove_map"
    bl_label = "Remove Map"
    bl_options = {'REGISTER', 'UNDO'}

    @classmethod
    def poll(cls, context):
        return (context.mode == 'OBJECT' and map_objects.map_of(context.active_object) is not None
                and not getattr(context.window_manager, "er_fly_modal_running", False))

    def execute(self, context):
        empty = map_objects.map_of(context.active_object)
        name = empty.name
        original = map_objects.remove(empty)
        message = f"{name} removed"
        if original is not None:
            message += f"; {original.name} shown again"
            if original.name in context.view_layer.objects:
                original.select_set(True)
                context.view_layer.objects.active = original
        self.report({'INFO'}, message)
        return {'FINISHED'}


OPERATORS = (ER_OT_TileObject, ER_OT_RemoveMap)
