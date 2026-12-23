"""What Blender's preferences hold of the add-on (the controls Store Controls keeps, and anything else kept there), from
the extension's old name to its new one: a new id is a new extension to Blender, whose preferences start fresh, and
removing the old one drops its own. Run in Blender by mac.sh's `settings`, in the user's own profile:

    Blender -b --python-exit-code 1 --python settings.py -- save <file.json>     the old one's, read
    Blender -b --python-exit-code 1 --python settings.py -- load <file.json>     given to the new one, and saved
    Blender -b --python-exit-code 1 --python settings.py -- check <file.json>    the new one's, held to the file

Prints SETTINGS ok, with how many, or raises.
"""

import json
import sys

import addon_utils
import bpy

OLD, NEW = "eternal_return", "eternal_tide"


def preferences(name):
    """The add-on's preferences, by its extension's name, whichever repository it was installed in"""
    for module, addon in bpy.context.preferences.addons.items():
        if module == name or module.endswith("." + name):
            assert addon_utils.check(module)[1], f"{module} is on, but didn't load"
            return addon.preferences
    raise SystemExit(f"no {name} among the add-ons that are on: {list(bpy.context.preferences.addons.keys())}")


def read(group):
    """{name: value} of a settings group, its own groups' and lists' inside it"""
    values = {}
    for prop in group.bl_rna.properties:
        if prop.identifier in ("rna_type", "name", "bl_idname"):
            continue
        value = getattr(group, prop.identifier)
        if prop.type == 'POINTER':
            if isinstance(value, bpy.types.PropertyGroup):
                values[prop.identifier] = read(value)
        elif prop.type == 'COLLECTION':
            values[prop.identifier] = [read(item) for item in value]
        elif getattr(prop, "is_array", False):
            values[prop.identifier] = list(value)
        elif prop.type == 'ENUM' and prop.is_enum_flag:
            values[prop.identifier] = sorted(value)
        elif not prop.is_readonly:
            values[prop.identifier] = value
    return values


def write(group, values):
    for name, value in values.items():
        prop = group.bl_rna.properties[name]
        if prop.type == 'POINTER':
            write(getattr(group, name), value)
        elif prop.type == 'COLLECTION':
            items = getattr(group, name)
            items.clear()
            for item in value:
                write(items.add(), item)
        else:
            setattr(group, name, set(value) if prop.type == 'ENUM' and prop.is_enum_flag else value)


def count(values):
    """How many settings there are, those in groups and in lists of groups counted one by one"""
    def one(value):
        if isinstance(value, dict):
            return count(value)
        return sum(map(count, value)) if value and isinstance(value, list) and isinstance(value[0], dict) else 1

    return sum(map(one, values.values()))


what, path = sys.argv[sys.argv.index("--") + 1:]
if what == "save":
    kept = read(preferences(OLD))
    with open(path, "w") as file:
        json.dump(kept, file, indent=1)
else:
    with open(path) as file:
        kept = json.load(file)
    if what == "load":
        write(preferences(NEW), kept)
        bpy.ops.wm.save_userpref()
    now = read(preferences(NEW))
    assert now == kept, {name: (kept[name], now.get(name)) for name in kept if kept[name] != now.get(name)}
print(f"SETTINGS ok: {what}, {count(kept)} settings")
