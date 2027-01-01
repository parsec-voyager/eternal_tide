"""Keep the user's changes to a map when a build script rebuilds it.

A build makes the map from scratch, so anything the user changed in the file since (the Solid mode sky color, say)
was lost. So each build records a snapshot of what it saved, next to the .blend (<map>.build.json), and before the
next build compares the file as it is now with that snapshot:
- settings the user changed (snapshot_settings(): viewport shading and overlays, the world color, the fog, color
  management, EEVEE, the add-on's settings, the drone camera's lens) are applied again to the new build
  (apply_settings())
- changes to the map itself (snapshot_map(): objects added, removed, moved, hidden or recolored, their meshes, curves,
  lights, modifiers, constraints, drivers and custom properties, the materials and node trees, the scaling configs and
  other Texts) aren't merged: the build stops and lists them, so the user can be asked first

What flying changes isn't the user's (RIG, FLIGHT_PROPERTIES, MADE_IN_FLIGHT). A flight that a click changed the
add-on's settings in is: which of the two it was can't be told from the file.

Run in Blender on a file to dump its snapshot as JSON, with this repo's add-on, whose settings Blender can't read
without it:
    Blender -b <map.blend> --factory-startup --python-exit-code 1 --python user_settings.py -- --dump <out.json>
"""

import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import time

import bpy
import numpy as np

# What a snapshot holds, as a number: another one's can't be compared with it (2: 25 December 2026, all of the map)
FORMAT = 2
# Not the shading type: a 3D view saved in Rendered mode loads in Solid in a background Blender, so it can't be told
# from the file
SHADING = ("light", "studio_light", "color_type", "single_color", "background_type", "background_color",
           "show_cavity", "cavity_type", "cavity_ridge_factor", "cavity_valley_factor", "curvature_ridge_factor",
           "curvature_valley_factor", "show_object_outline", "object_outline_color", "show_xray", "xray_alpha",
           "show_shadows", "shadow_intensity", "show_specular_highlight", "use_dof", "use_scene_world",
           "use_scene_lights", "studiolight_intensity", "studiolight_background_alpha", "studiolight_rotate_z")
OVERLAY = ("show_overlays", "show_outline_selected", "show_floor", "show_axis_x", "show_axis_y", "show_axis_z",
           "show_cursor", "show_object_origins", "show_extras", "show_relationship_lines", "show_stats",
           "show_text", "show_bones", "show_wireframes", "wireframe_threshold")
VIEW = ("clip_start", "clip_end", "lens")
VIEW_SETTINGS = ("view_transform", "look", "exposure", "gamma")
EEVEE = ("taa_samples", "taa_render_samples", "use_shadows", "use_raytracing")
SCENE_PROPERTIES = ("fog_distance", "fog_color", "sun_light")
# The add-on's settings groups on a scene, but those that only hold what the drone and its controller are doing
ADDON_GROUPS = ("control_settings", "control_axes", "stick_rates", "flight_options", "drone_physics", "drone_hud")
CAMERA = ("type", "lens", "sensor_fit", "sensor_width", "sensor_height", "shift_x", "shift_y")
# Parts of the drone rig and what flying changes, which aren't the user's edits to the map: custom properties by the
# start of their names, and what the add-on makes and fills as the drone flies, by a property it has or its own name
RIG = {"Drone", "Drone_Camera", "clip_start", "clip_end"}
FLIGHT_PROPERTIES = ("endless_", "dissolve", "tiling_strips_", "mandelbrot_", "surface_state", "sphere_state",
                     "sphere_version", "copies_state", "er_")
MADE_IN_FLIGHT = {"fractal_pool", "surface_floor_of", "surface_substitution_level_of", "parts_of", "parts_exact_of",
                  "er_hud_render"}
MADE_IN_FLIGHT_NAME = re.compile(r"_ER_|.*\.parts\.ref(\.\d+)+$")
# Blender's own properties that aren't the map: what it works out from others, what's selected or open in its panels,
# and where a node is in its editor (and an image's pixels, which its packed file has)
NOT_THE_MAP = re.compile(r"(name|tag|pixels|dimensions|location_absolute|width|height|label|show_options|show_preview)$"
                         r"|(active|select|matrix_|bl_|open_|show_expanded|preview|use_preview|paint_|use_fake_user"
                         r"|use_extra_user|is_runtime_data|is_active|use_auto_texspace|texspace_)")


def plain(value):
    """A property value as JSON: floats rounded, so a value read back from a file compares equal"""
    if isinstance(value, bpy.types.ID):
        return value.name
    if hasattr(value, "items"):
        return {k: plain(v) for k, v in value.items()}
    if hasattr(value, "__len__") and not isinstance(value, str):
        return [plain(v) for v in value]
    if isinstance(value, float):
        return round(value, 6)
    if isinstance(value, (bool, int, str)) or value is None:
        return value
    return str(value)


def read(owner, names):
    return {name: plain(getattr(owner, name)) for name in names if hasattr(owner, name)}


def rna_properties(owner, but=None):
    """Every plain property of owner's, and the names of the datablocks it uses, but those whose names the regular
    expression but matches"""
    found = {}
    for p in owner.bl_rna.properties:
        if p.identifier == "rna_type" or p.is_readonly or (but is not None and but.match(p.identifier)):
            continue
        value = getattr(owner, p.identifier)
        if p.type in {'BOOLEAN', 'INT', 'FLOAT', 'STRING', 'ENUM'} or isinstance(value, bpy.types.ID):
            found[p.identifier] = plain(value)
    return found


def rna_defaults(owner):
    """What every plain property of an add-on's property group is until it's set"""
    return {p.identifier: plain(p.default_array if getattr(p, "is_array", False) else p.default)
            for p in owner.bl_rna.properties if p.type in {'BOOLEAN', 'INT', 'FLOAT', 'STRING', 'ENUM'}}


def views():
    """Every 3D view, as (key, space): its screen, its area's index on it, and the space's index in the area"""
    for screen in bpy.data.screens:
        for a, area in enumerate(screen.areas):
            for s, space in enumerate(area.spaces):
                if space.type == 'VIEW_3D':
                    yield f"{screen.name}/{a}/{s}", space


def snapshot_settings():
    settings = {}
    for key, space in views():
        settings[f"view|{key}"] = {**read(space, VIEW), **{"shading." + k: v for k, v in read(space.shading, SHADING).items()},
                                   **{"overlay." + k: v for k, v in read(space.overlay, OVERLAY).items()}}
    for scene in bpy.data.scenes:
        prefix = f"scene|{scene.name}|"
        settings[prefix + "display"] = read(scene.display.shading, SHADING)
        settings[prefix + "view_settings"] = read(scene.view_settings, VIEW_SETTINGS)
        settings[prefix + "render"] = {"engine": scene.render.engine, **read(scene.eevee, EEVEE)}
        settings[prefix + "properties"] = {k: plain(scene[k]) for k in SCENE_PROPERTIES if k in scene}
        settings[prefix + "world"] = {"name": scene.world.name, "color": plain(scene.world.color)} if scene.world else {}
        for group in ADDON_GROUPS:
            settings[prefix + group] = rna_properties(getattr(scene, group))
        camera = scene.drone_rig.camera
        settings[prefix + "camera"] = read(camera.data, CAMERA) if camera else {}
    return settings


class Described(dict):
    """What a datablock is made of, {path: value}, a vector's numbers one by one, without what a driver works out"""

    def __init__(self, datablock):
        super().__init__()
        self.driven = set()
        animation = getattr(datablock, "animation_data", None)
        if animation is None:
            return
        self["action"] = plain(animation.action)
        for curve in animation.drivers:
            self.driven.add((curve.data_path, curve.array_index))
            driver = curve.driver
            self[f"driver {curve.data_path}[{curve.array_index}]"] = [driver.type, driver.expression] + [
                f"{variable.name}: {plain(target.id)} {target.data_path or target.transform_type}"
                for variable in driver.variables for target in variable.targets]

    def put(self, path, value):
        if not isinstance(value, list):
            if (path, 0) not in self.driven:
                self[path] = value
            return
        for i, v in enumerate(value):
            if (path, i) not in self.driven:
                self[f"{path}[{i}]"] = v

    def put_all(self, prefix, owner):
        for name, value in rna_properties(owner, but=NOT_THE_MAP).items():
            self.put(prefix + name, value)

    def put_custom(self, owner):
        for name in owner.keys():
            if not name.startswith(FLIGHT_PROPERTIES):
                self.put(f'["{name}"]', plain(owner[name]))


def described_object(obj):
    found = Described(obj)
    found["type"] = obj.type
    found["collections"] = sorted(c.name for c in obj.users_collection)
    found["materials"] = [plain(slot.material) for slot in obj.material_slots]
    found["vertex groups"] = [group.name for group in obj.vertex_groups]
    found.put_all("", obj)
    found.put_custom(obj)
    for kind in ("modifiers", "constraints"):
        items = getattr(obj, kind)
        found[kind] = [item.name for item in items]
        for item in items:
            path = f'{kind}["{item.name}"]'
            found[path] = item.type
            found.put_all(path + ".", item)
            # A geometry nodes modifier's inputs
            inputs = getattr(getattr(item, "properties", None), "inputs", None)
            for name in inputs.bl_rna.properties.keys() if inputs is not None else ():
                if hasattr(getattr(inputs, name), "value"):
                    found.put(f"{path}.properties.inputs.{name}.value", plain(getattr(inputs, name).value))
    return found


def described_data(data):
    """A material's, a light's, a curve's, a camera's own settings"""
    found = Described(data)
    found.put_all("", data)
    return found


def shape_digest(data):
    """A mesh's, a curve's or other object data's points, faces and attributes, or an image's file, as a short text
    that's another one if any of them is"""
    digest = hashlib.sha256()

    def add(items, names=None):
        """Every number (or those named) and choice of each of a collection's items"""
        digest.update(f"{len(items)}".encode())
        for p in items[0].bl_rna.properties if len(items) else ():
            name = p.identifier
            if name not in names if names is not None else p.is_readonly or NOT_THE_MAP.match(name):
                continue
            digest.update(name.encode())
            if p.type in {'BOOLEAN', 'INT', 'FLOAT'}:
                numbers = np.empty(len(items) * max(1, p.array_length),
                                   {'BOOLEAN': bool, 'INT': np.int32, 'FLOAT': np.float32}[p.type])
                items.foreach_get(name, numbers)
                digest.update(numbers.tobytes())
            elif p.type in {'STRING', 'ENUM'}:
                digest.update(repr([getattr(item, name) for item in items]).encode())

    if isinstance(data, bpy.types.Mesh):
        add(data.edges, {"vertices"})
        add(data.loops, {"vertex_index"})
        add(data.polygons, {"loop_start"})
        for attribute in sorted(data.attributes, key=lambda attribute: attribute.name):
            # (a name with a dot is what's selected or hidden in Edit Mode, or the edges and corners above)
            if not attribute.name.startswith("."):
                digest.update(f"{attribute.name} {attribute.domain} {attribute.data_type}".encode())
                add(attribute.data, {"value", "vector", "color"})
    if getattr(data, "packed_file", None) is not None:
        digest.update(data.packed_file.data)
    for name in ("splines", "elements", "points"):
        if hasattr(data, name):
            add(getattr(data, name))
    for spline in getattr(data, "splines", ()):
        add(spline.points)
        add(spline.bezier_points)
    keys = getattr(data, "shape_keys", None)
    for key in keys.key_blocks if keys is not None else ():
        digest.update(f"{key.name} {key.value}".encode())
        add(key.data, {"co"})
    return digest.hexdigest()[:16]


def described_tree(tree):
    """A node tree: its nodes with their settings, their sockets' values, their color ramps and curves, and the links"""
    found = Described(tree)
    for node in tree.nodes:
        path = f'nodes["{node.name}"]'
        found[path] = node.bl_idname
        found.put_all(path + ".", node)
        for side in ("inputs", "outputs"):
            for i, socket in enumerate(getattr(node, side)):
                if hasattr(socket, "default_value"):
                    found.put(f"{path}.{side}[{i}].default_value", plain(socket.default_value))
        if hasattr(node, "color_ramp"):
            found[path + " ramp"] = [[plain(e.position), plain(e.color)] for e in node.color_ramp.elements]
        if hasattr(node, "mapping") and hasattr(node.mapping, "curves"):
            found[path + " curves"] = [[plain(point.location) for point in curve.points]
                                       for curve in node.mapping.curves]
    found["links"] = sorted(f"{link.from_node.name}.{link.from_socket.identifier} to "
                            f"{link.to_node.name}.{link.to_socket.identifier}" for link in tree.links)
    return found


def text_file(text):
    """Where a Text's own file is, or None: not one outside the map's folder, which a build leaves alone"""
    if not text.filepath:
        return None
    path = os.path.normpath(bpy.path.abspath(text.filepath))
    return path if os.path.dirname(path) == os.path.dirname(os.path.abspath(bpy.data.filepath)) else None


def snapshot_map():
    """The map as the user could change it, {what: its description}: not the drone rig, and not what flying changes"""
    found = {}
    for obj in bpy.data.objects:
        if obj.name not in RIG and MADE_IN_FLIGHT.isdisjoint(obj.keys()) and not MADE_IN_FLIGHT_NAME.match(obj.name):
            found[f"object {obj.name}"] = described_object(obj)
            # (once, as many objects may have the same one)
            what = f"{obj.data.id_type.lower()} {obj.data.name}" if obj.data is not None else None
            if what is not None and what not in found:
                found[what] = {**(described_data(obj.data) if obj.type != 'MESH' else {}),
                               "shape": shape_digest(obj.data)}
    # (what nothing uses isn't saved again)
    materials, worlds, groups = (
        [datablock for datablock in datablocks if datablock.users and not MADE_IN_FLIGHT_NAME.match(datablock.name)]
        for datablocks in (bpy.data.materials, bpy.data.worlds, bpy.data.node_groups))
    for material in materials:
        found[f"material {material.name}"] = described_data(material)
    for kind, owners in (("material", materials), ("world", worlds)):
        for owner in owners:
            if owner.node_tree is not None:
                found[f"nodes of the {kind} {owner.name}"] = described_tree(owner.node_tree)
    for tree in groups:
        found[f"node group {tree.name}"] = described_tree(tree)
    for text in bpy.data.texts:
        if not text.filepath or text_file(text):
            found[f"text {text.name}"] = {"its lines": text.as_string()}
    return found


def snapshot_files():
    """The files of the map's Texts, {name: what's in it}, which a build writes again. They're in the map's folder."""
    return {os.path.basename(path): file_text(path) for path in map(text_file, bpy.data.texts) if path}


def file_text(path):
    """What's in a text file, None if it isn't there"""
    if not os.path.exists(path):
        return None
    with open(path, encoding="utf-8", errors="replace") as f:
        return f.read()


def snapshot():
    scene = bpy.data.scenes[0]
    return {"format": FORMAT, "settings": snapshot_settings(), "map": snapshot_map(), "files": snapshot_files(),
            "defaults": {group: rna_defaults(getattr(scene, group)) for group in ADDON_GROUPS}}


def differences(before, after):
    """{section: {key: (before, after)}} for everything that differs between two snapshots' settings"""
    changed = {}
    for section in set(before) | set(after):
        a, b = before.get(section, {}), after.get(section, {})
        keys = {k for k in set(a) | set(b) if a.get(k) != b.get(k)}
        if keys:
            changed[section] = {k: (a.get(k), b.get(k)) for k in sorted(keys)}
    return changed


def short(value):
    """A value for a line, cut off if it's long"""
    text = "none" if value is None else str(value)
    return text if len(text) <= 60 else text[:57] + "..."


def map_differences(before, after):
    """Lines describing how the map changed between two snapshots"""
    lines = []
    for what in sorted(set(before) | set(after)):
        if what not in before or what not in after:
            lines.append(f"{'added' if what in after else 'removed'}: {what}")
            continue
        changes, whole = [], None
        for path, (old, new) in differences({"": before[what]}, {"": after[what]}).get("", {}).items():
            # (what's added or removed whole, a modifier say, is named without all it's made of)
            if whole is not None and path.startswith(whole):
                continue
            missing = path not in before[what] or path not in after[what]
            whole = path if missing else None
            if missing:
                changes.append(f"{path} {'added' if path in after[what] else 'removed'}")
            elif path in {"shape", "its lines"}:
                changes.append(path)
            else:
                changes.append(f"{path} {short(old)} -> {short(new)}")
        if changes:
            more = f", and {len(changes) - 6} more" if len(changes) > 6 else ""
            lines.append(f"changed: {what}: {', '.join(changes[:6])}{more}")
    return lines


def setting_owner(kind, key, rest, name, spaces):
    """(What a setting is set on, its name there) in the open file, or None if it isn't in it"""
    if kind == "view":
        if key not in spaces:
            return None
        part, _dot, attr = name.rpartition(".")
        return (getattr(spaces[key], part) if part else spaces[key]), attr
    scene = bpy.data.scenes.get(key)
    if scene is None:
        return None
    part = rest[0]
    if part == "render":
        return (scene.render if name == "engine" else scene.eevee), name
    if part == "world":
        return (scene, "world") if name == "name" else (scene.world, name)
    if part == "camera":
        camera = scene.drone_rig.camera
        return (camera.data, name) if camera else None
    owners = {"display": scene.display.shading, "properties": scene}
    return owners.get(part) or getattr(scene, part), name


def apply_settings(changes):
    """Set the user's values (the "after" side of differences()) in the open file, where it has the same view, scene or
    property and another value. Returns the lines it applied."""
    applied = []
    spaces = dict(views())
    # Which studio lights there are depends on the light, and the background color only shows with its type
    first = ("shading.light", "light", "shading.background_type", "background_type")
    for section, values in changes.items():
        kind, key, *rest = section.split("|")
        for name, (_old, new) in sorted(values.items(), key=lambda item: item[0] not in first):
            if new is None:
                continue
            try:
                found = setting_owner(kind, key, rest, name, spaces)
                if found is None:
                    continue
                owner, attr = found
                custom = rest == ["properties"]
                if plain(owner.get(attr) if custom else getattr(owner, attr)) == new:
                    continue
                if custom:
                    owner[attr] = new
                else:
                    setattr(owner, attr, bpy.data.worlds[new] if attr == "world" else new)
                applied.append(f"{section}: {name} = {new}")
            except (AttributeError, KeyError, TypeError, ValueError) as error:
                applied.append(f"{section}: {name} NOT APPLIED ({error})")
    return applied


def state_path(blend_path):
    return os.path.splitext(blend_path)[0] + ".build.json"


def dump_file(blend_path):
    """The snapshot of a .blend on disk, from a separate Blender, since this one has the build open"""
    out = os.path.join(bpy.app.tempdir or "/tmp", f"user_settings_{os.getpid()}.json")
    # (Nix's Blender finds its Python packages by the environment, which a Blender only reads if it's told to)
    environment = [] if sys.flags.ignore_environment else ["--python-use-system-env"]
    ran = subprocess.run([bpy.app.binary_path, "-b", blend_path, "--factory-startup", *environment,
                          "--python-exit-code", "1", "--python", os.path.realpath(__file__), "--", "--dump", out],
                         capture_output=True, text=True)
    if ran.returncode != 0 or not os.path.exists(out):
        raise RuntimeError(f"what's in {blend_path} couldn't be read:\n" + (ran.stdout + ran.stderr)[-3000:])
    with open(out) as f:
        result = json.load(f)
    os.remove(out)
    return result


def untouched(blend_path, built):
    """Whether a map is as its build left it: the file not saved since, nor its Texts' own files changed"""
    folder = os.path.dirname(blend_path)
    return (abs(os.path.getmtime(blend_path) - built["saved"]) < 1.0
            and all(file_text(os.path.join(folder, name)) == held for name, held in built.get("files", {}).items()))


def back_up(blend_path, files):
    """A copy of the user's file, and of its Texts' own files, in the backups folder beside it. Returns its path."""
    folder = os.path.dirname(blend_path)
    backups = os.path.join(folder, "backups")
    os.makedirs(backups, exist_ok=True)
    there = [path for path in (blend_path, *(os.path.join(folder, name) for name in files)) if os.path.exists(path)]
    stamp = time.strftime("%Y-%m-%d_%H%M%S", time.localtime(max(map(os.path.getmtime, there))))
    copy = os.path.join(backups, f"{os.path.splitext(os.path.basename(blend_path))[0]}_{stamp}")
    for path in there:
        shutil.copy2(path, copy + (".blend" if path == blend_path else "_" + os.path.basename(path)))
    return copy + ".blend"


def user_changes(blend_path, allow_map_changes=False):
    """Before rebuilding blend_path: the settings the user changed since the last build, to apply to the new one with
    apply_settings(). If the user changed the map itself, or the last build left no snapshot that tells whether they
    did, it raises, unless allow_map_changes. Either way, a file changed since the last build is copied to a backups
    folder first. Nothing to keep if there's no file yet."""
    if not os.path.exists(blend_path):
        return {}
    state_file = state_path(blend_path)
    built = json.load(open(state_file)) if os.path.exists(state_file) else None
    if built and untouched(blend_path, built):
        return {}
    now = dump_file(blend_path)
    backup = back_up(blend_path, now["files"])
    print("USER CHANGES: the map was changed after the last build; copied it to", backup)
    if built is None or built.get("format") != FORMAT:
        # Built before this kept snapshots, or ones of all of the map: there's no telling the user's changes from the
        # last build's
        if not allow_map_changes:
            raise RuntimeError(f"{blend_path} has no snapshot of its last build that holds all of the map, so the "
                               f"user's changes to it can't be told apart and would be lost: ask first (their file is "
                               f"backed up at {backup})")
        if built is None:
            return {}
        map_changes = []
    else:
        map_changes = map_differences(built["map"], now["map"])
        map_changes += [f"changed: the file {name}" for name, held in now["files"].items()
                        if held != built["files"].get(name)]
    if map_changes and not allow_map_changes:
        raise RuntimeError("the user changed the map itself since the last build, which a rebuild would lose:\n  "
                           + "\n  ".join(map_changes) + f"\n(their file is backed up at {backup})")
    for line in map_changes:
        print("USER CHANGES (map, not kept):", line)
    # A setting the add-on hadn't yet at the last build, or that its snapshot didn't hold, was as it is until it's set
    before = dict(built["settings"])
    for section in now["settings"]:
        group = section.split("|")[-1]
        if group in ADDON_GROUPS:
            before[section] = {**now["defaults"][group], **before.get(section, {})}
    return differences(before, now["settings"])


def record_build(blend_path, extra=None):
    """After a build saves blend_path: the snapshot to compare the next build with. Read back from the saved file, as
    the next build reads the user's: a 3D view in Rendered mode loads in Solid, so a snapshot of what was in memory
    differed from the file itself, which read as the user's change. extra: what else the build wants to find next
    time (read it back with build_record())."""
    found = {"saved": os.path.getmtime(blend_path), "extra": extra or {}, **dump_file(blend_path)}
    with open(state_path(blend_path), "w") as f:
        json.dump(found, f, indent=1)


def build_record(blend_path):
    """What the last build of blend_path recorded as extra, or {}"""
    path = state_path(blend_path)
    return json.load(open(path)).get("extra", {}) if os.path.exists(path) else {}


if __name__ == "__main__" and "--dump" in sys.argv:
    # tools/, through a link to this script too
    sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.realpath(__file__))))
    import make_template
    make_template.register_addon()
    with open(sys.argv[sys.argv.index("--dump") + 1], "w") as f:
        json.dump(snapshot(), f)
