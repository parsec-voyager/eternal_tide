//! Shaders drawn once with their map's first picture, unseen, so nothing waits for them later. A material made with a
//! shader has it compiled (crate::warmed()), but not its pipeline: the renderer makes that at the shader's first draw,
//! and the frame waits for it, 0.1 to 0.35 s in the headset the first times a shader is drawn there: the first
//! supertiles of a dive, then the first at a face's side (the user's flights of 22 December 2026 on two tori, and a
//! test's right after an install on the 23rd). main.gd holds a new map over black till its first surface is in, so the
//! first picture's own pipelines are made behind the black, and these with them. A scene's objects change shaders as the
//! drone flies in and out of them (scene/seen.rs), and its first picture is still part of its opening.

use godot::classes::{MeshInstance3D, Node3D, Shader, ShaderMaterial};
use godot::prelude::*;

use crate::edges::Sides;
use crate::mesh_data::MeshBuilder;

/// How many frames of the map in view they're drawn in: one makes the pipelines, one to spare
const FRAMES: u32 = 2;

/// How far off a map's own mesh is drawn, which is out of any view
const AWAY: f32 = 1.0e20;

/// The nodes that draw them: a triangle of one point each, which covers no pixel, laid out as every mesh of the map's
/// is (a pipeline goes by its mesh's layout too; a MultiMesh's is its mesh's); or one of the map's own meshes, away from
/// every view
#[derive(Default)]
pub struct FirstDraws {
    nodes: Vec<Gd<MeshInstance3D>>,
    drawn: u32,
}

impl FirstDraws {
    /// The shader drawn with the first picture, under `parent` (the map's own node); lines: the shader's of a mesh
    /// whose corners know their faces' sides (edges.rs)
    pub fn add(&mut self, parent: &mut Gd<Node3D>, shader: &Gd<Shader>, lines: bool) {
        let (up, black) = (Vector3::new(0.0, 0.0, 1.0), Color::from_rgba(0.0, 0.0, 0.0, 1.0));
        let mut mesh = if lines { MeshBuilder::sided() } else { MeshBuilder::default() };
        if lines {
            mesh.polygon_sided([[0.0; 3]; 3], &[Sides::default(); 3], up, black);
        } else {
            mesh.polygon([[0.0; 3]; 3], up, black);
        }
        let mut material = ShaderMaterial::new_gd();
        material.set_shader(shader);
        let mut node = MeshInstance3D::new_alloc();
        node.set_mesh(&mesh.finish().mesh());
        node.set_material_override(&material);
        self.draw(parent, node);
    }

    /// A mesh of the map's with its materials, drawn with the first picture as it's laid out, mirrored or not (faces
    /// are drawn from their other side then: a pipeline of its own)
    pub fn add_own(&mut self, parent: &mut Gd<Node3D>, mut node: Gd<MeshInstance3D>, mirrored: bool) {
        let across = if mirrored { Vector3::LEFT } else { Vector3::RIGHT };
        let axes = Basis::from_cols(across, Vector3::UP, Vector3::BACK);
        node.set_transform(Transform3D::new(axes, Vector3::splat(AWAY)));
        self.draw(parent, node);
    }

    fn draw(&mut self, parent: &mut Gd<Node3D>, mut node: Gd<MeshInstance3D>) {
        node.set_name("FirstDraw");
        // (never culled: out of the view it wouldn't be drawn)
        node.set_custom_aabb(Aabb::new(Vector3::splat(-1.0e30), Vector3::splat(2.0e30)));
        parent.add_child(&node);
        self.nodes.push(node);
        self.drawn = 0;
    }

    /// A frame's tick: let go of once they've been drawn (`shown`: the map is in view, so this frame draws them)
    pub fn tick(&mut self, shown: bool) {
        if self.nodes.is_empty() || !shown {
            return;
        }
        if self.drawn == FRAMES {
            for mut node in self.nodes.drain(..) {
                node.queue_free();
            }
        }
        self.drawn += 1;
    }
}
