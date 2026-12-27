"""The add-on's registration: the settings groups, operators and panels (controls.py, operators.py, flight.py,
panels.py), the scene attributes the settings are kept under, and the add-on's own modules' handlers and draw handlers."""
import bpy

from . import airborne
from . import bridge
from . import controls
from . import copies
from . import design
from . import flight
from . import hud
from . import hud_draw
from . import hud_render
from . import mandelbrot
from . import map_objects
from . import operators
from . import panels
from . import physics
from . import solid_sky
from . import sphere
from . import takes
from . import tile_object
from . import world_origin

# Every settings group by the scene attribute it's kept under
SCENE_GROUPS = {**controls.SCENE_GROUPS, **operators.SCENE_GROUPS}

# Settings groups first, before anything that points to them (each other's pointers, the preferences), panels last,
# in their order on screen
CLASSES = (
    *SCENE_GROUPS.values(),
    *operators.OPERATORS,
    *tile_object.OPERATORS,
    flight.ER_OT_ResetScale,
    flight.ER_OT_ResetLocations,
    flight.ER_OT_ResetCamera,
    flight.ER_OT_ResetLensClip,
    flight.ER_OT_ResetMinScale,
    flight.ER_OT_ResetMaxScale,
    operators.EternalReturnPreferences,
    *design.CLASSES,
    *bridge.CLASSES,
    *panels.PANELS,
)

# The add-on's own modules with draw handlers, load handlers or properties of their own, registered after the settings
# they read; solid_sky before the maps' own draw handlers (mandelbrot, sphere, copies), so they draw over its fog
# layers; takes after airborne, whose handler lands a flight before an undo.
MODULES = (takes, world_origin, solid_sky, mandelbrot, sphere, copies, map_objects, hud_draw, design, bridge)


def register():
    for cls in CLASSES:
        bpy.utils.register_class(cls)
    physics.register()
    hud.register()
    hud_render.register()
    airborne.register()

    for name, group in SCENE_GROUPS.items():
        setattr(bpy.types.Scene, name, bpy.props.PointerProperty(type=group))
    # On the window manager, so it's never saved into a file: a file saved mid-flight doesn't open "flying"
    bpy.types.WindowManager.er_fly_modal_running = bpy.props.BoolProperty(
        name="Flying", description="The Fly operator is running", default=False)

    for module in MODULES:
        module.register()


def unregister():
    # (first: a flight in the air lands)
    airborne.unregister()
    for module in reversed(MODULES):
        module.unregister()

    del bpy.types.WindowManager.er_fly_modal_running
    for name in reversed(SCENE_GROUPS):
        delattr(bpy.types.Scene, name)

    hud_render.unregister()
    hud.unregister()
    physics.unregister()
    for cls in reversed(CLASSES):
        bpy.utils.unregister_class(cls)
