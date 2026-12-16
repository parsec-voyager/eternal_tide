extends Node
## A stamp in the frame's processing at this node's process_priority (xr_loops.gd --probe: the main thread's time between
## Godot's groups of _process callbacks, by their priorities)

var stamp := 0


func _process(_delta: float) -> void:
	stamp = Time.get_ticks_usec()
