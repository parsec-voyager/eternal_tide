# Eternal Tide

Eternal Tide is a general-purpose FPV simulator for flying across many orders of magnitude. A major creative goal is to perform live psychedelic visuals for an audience using the drone as a VJ instrument. Keep the engine useful for other kinds of flight too.

## Flight and visual direction

- Favor fast dives with legible shapes. Use low motion blur and let the audience track a landmark across changes of scale.
- Give visual motifs time to develop. Ease yaw, pitch and roll, and avoid frequent throttle reversals. A faster freestyle maneuver works well when it carries the viewer smoothly from one target to the next.
- Deep dubstep around 140 BPM is a favorite. Try giving a transition two bars while keeping the descent moving. Trip-hop and other electronic rhythms are also welcome.
- Treat these as creative starting points. Explore tilings, 3D fractals, and new maps when the task invites experimentation.

## Working on the project

- The Rust engine is shared by Godot and Blender. See `README.md`, `spec/`, and the current TODO for architecture and active work. Check for concurrent edits before changing shared files.
- For flight experiments, distinguish recorded controller input from authored replay poses, native rendering from offline effects, and visual gates from collision geometry. Check clearance and playback where practical.
- Prior experiments live under `~/Movies/TideSessions/`. Slipstream introduced the ring course. Its peak speed and abrupt reversals made the geometry difficult to read. Pelagic explored smoother lane transfers at 140 BPM. Each experiment has an isolated Godot project in `Studio/lab/`. Check the current checkout before reusing those older copies.
