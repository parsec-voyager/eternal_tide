"""Is the HUD in every view that looks through the drone camera, and in no other? Is a click in flight made in the view
that's flown in? And does Add Drone give a scene without a camera the drone's? A few seconds, no window:

    Blender -b --python-exit-code 1 --python tools/checks/hud_view.py

(the add-on installed by tools/install_test.sh <profile>, Blender run with BLENDER_USER_RESOURCES=<profile>). It asks
hud_draw.hud_camera(), by which the HUD is drawn, of the startup file's 3D view: through the scene's camera, through a
camera of the view's own (Local Camera), and through neither. Until 24 December 2026 only the scene's camera counted, so
a view with Local Camera on had no HUD. The click's view is the biggest looking through a camera, or else the biggest;
until 25 December 2026 it was the window's first 3D view.
Prints a HUD VIEW line a case, then HUD VIEW PASS; an assertion fails otherwise."""
import sys
from types import SimpleNamespace

import bpy


def shown(space):
    """Whether the HUD is in the 3D view"""
    context = SimpleNamespace(scene=bpy.context.scene, space_data=space, region_data=space.region_3d)
    return hud_draw.hud_camera(context) is not None


def check(case, got, wanted):
    print(f"HUD VIEW {case}: {got}")
    assert got == wanted, f"{case}: {got}, not {wanted}"


hud_draw = next(module for name, module in sys.modules.items() if name.endswith("eternal_return.hud_draw"))
scene = bpy.context.scene
view = next(area.spaces.active for area in bpy.context.window_manager.windows[0].screen.areas if area.type == 'VIEW_3D')
other = scene.camera
assert other is not None, "the startup file has no camera"

bpy.ops.er.add_to_scene()
check("Add Drone leaves the scene's own camera", scene.camera == other, True)
for obj in (scene.drone_rig.drone, scene.drone_rig.camera, other):
    bpy.data.objects.remove(obj)
other = bpy.data.objects.new("Other", bpy.data.cameras.new("Other"))
scene.collection.objects.link(other)
check("no camera once the drone is deleted", scene.camera is None, True)
bpy.ops.er.add_to_scene()
drone_camera = scene.drone_rig.camera
check("Add Drone gives the scene the drone's", scene.camera == drone_camera, True)
bpy.ops.er.add_to_scene()
check("and again in place of that drone", scene.camera == scene.drone_rig.camera, True)
drone_camera = scene.drone_rig.camera

for local, scenes, views, wanted in (
        (False, drone_camera, None, True), (False, other, None, False), (False, None, None, False),
        (True, None, drone_camera, True), (True, other, drone_camera, True), (True, drone_camera, other, False)):
    scene.camera = scenes
    view.use_local_camera = local
    if local:
        view.camera = views
    view.region_3d.view_perspective = 'CAMERA'
    name = f"HUD with the scene's camera {scenes and scenes.name}" + (f", the view's own {views.name}" if local else "")
    check(name, shown(view), wanted)
    view.region_3d.view_perspective = 'PERSP'
    check("not through a camera at all", shown(view), False)


class Bpy:
    """bpy to flight.py, but that a click only says where it's made (without a window Blender can't pick)"""
    ops = SimpleNamespace(view3d=SimpleNamespace(
        select=lambda location, deselect_all: clicks.append((bpy.context.area, bpy.context.region, location))))

    def __getattr__(self, name):
        return getattr(bpy, name)


flight = next(module for name, module in sys.modules.items() if name.endswith("eternal_return.flight"))
flight.bpy, clicks = Bpy(), []
areas = sorted(bpy.context.window_manager.windows[0].screen.areas, key=lambda area: area.width * area.height)
for area in areas:
    area.type = 'VIEW_3D'
for case, through, wanted in (("the biggest", areas, areas[-1]), ("the one through the camera", areas[:1], areas[0]),
                              ("the bigger of two through it", areas[:2], areas[1]), ("the biggest", (), areas[-1])):
    for area in areas:
        area.spaces.active.region_3d.view_perspective = 'CAMERA' if area in through else 'PERSP'
    flight.FlightFeatures.select_center(None, bpy.context)
    area, region, at = clicks.pop()
    check(f"a click with {len(through)} of {len(areas)} views through the camera is in {case}", area == wanted, True)
    check("in its middle", region.type == 'WINDOW' and at == (region.width // 2, region.height // 2), True)
print("HUD VIEW PASS")
