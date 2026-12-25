"""Eternal Tide drone flight core: drone physics and stick rates, from the compiled ``_native`` module (which has the
endless-map engine too: ``from eternal_return_core import _native``)."""

__all__ = [
    "DroneState", "Commands", "DroneParams", "step", "euler_xyz", "quat_from_euler_xyz",
    "Sticks", "StickSettings", "sticks_to_commands", "actual_rate", "flight_mode_params",
]

from ._native import (
    Commands,
    DroneParams,
    DroneState,
    Sticks,
    StickSettings,
    actual_rate,
    euler_xyz,
    flight_mode_params,
    quat_from_euler_xyz,
    step,
    sticks_to_commands,
)
