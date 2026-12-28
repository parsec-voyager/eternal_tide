//! Eternal Tide's Earth: OGC 3D Tiles (for Earth, Google's Photorealistic 3D Tiles) streamed, selected for a view
//! and measured for the flight, for both hosts. Godot's is in float64: tiles stay where they are (ECEF meters), up is
//! the ellipsoid's normal and heights are over the ellipsoid. The Blender add-on's Earth is a sphere map: its tiles are
//! moved onto the sphere as they load (geo::Globe). An Earth wrapped onto another shape has them moved onto that.
//!
//! - geo: WGS84 and small vector arithmetic.
//! - shape: a closed shape the whole Earth is wrapped onto, keeping its angles.
//! - records: a tileset's JSON flattened, its links resolved.
//! - content: a tile's model (glb) and texture (JPEG) decoded.
//! - loader: the threads that fetch and decode.
//! - session: when a tileset's root is asked for, the request Google bills: kept for the run, counted, and held to a limit.
//! - google: where Google's tiles are asked for, the player's key, and why Google says no.
//! - pace: how many requests go at once, by what the line carries.
//! - ground: a tile's triangles, searched straight down and for their nearest point.
//! - tileset: the tree, what a view draws of it (the selection), what's loaded and dropped, the ground.
//! - flight: the ground's height, the valley level auto scale measures over, the floor that holds the drone off.
//! - synthetic: a small tileset written to a folder, for tests.
//! - made_up: a whole made-up planet, its tiles worked out as they're asked for.
//! - threads: the ones nobody here waits for, for a host to see them end.

pub mod content;
pub mod flight;
pub mod geo;
pub mod google;
pub mod ground;
pub mod loader;
pub mod made_up;
pub mod pace;
pub mod records;
pub mod session;
pub mod shape;
pub mod synthetic;
pub mod threads;
pub mod tileset;
