//! Shaders drawn once with their map's first picture, unseen, so nothing waits for them later. A material made with a
//! shader has it compiled (crate::warmed()), but not its pipeline: the renderer makes that at the shader's first draw,
//! and the frame waits for it, 0.1 to 0.35 s in the headset the first times a shader is drawn there: the first
//! supertiles of a dive, then the first at a face's side (the user's flights of 22 December 2026 on two tori, and a
//! test's right after an install on the 23rd). main.gd holds a new map over black till its first surface is in, so the
//! first picture's own pipelines are made behind the black, and these with them. A scene's objects change shaders as the
//! drone flies in and out of them (scene/seen.rs), and its first picture is still part of its opening.

use godot::classes::{MeshInstance3D, Node3D, Shader, ShaderMaterial, VisibleOnScreenNotifier3D};
use godot::prelude::*;

use crate::edges::Sides;
use crate::mesh_data::MeshBuilder;

/// How many pictures they're drawn in: one makes the pipelines, one to spare
const FRAMES: u32 = 2;

/// How far off a map's own mesh is drawn, which is out of any view
const AWAY: f32 = 1.0e20;
/// A box from this corner, twice as far across, is in every view
const FAR: f32 = 1.0e30;

/// The nodes that draw them: a triangle of one point each, which covers no pixel, laid out as every mesh of the map's
/// is (a pipeline goes by its mesh's layout too; a MultiMesh's is its mesh's); or one of the map's own meshes, away from
/// every view
#[derive(Default)]
pub struct FirstDraws {
    nodes: Vec<Gd<MeshInstance3D>>,
    /// Whether they've been drawn, said by the renderer: as the app starts, its first map's frames go by without a
    /// picture till the headset shows it
    drawn: Option<Gd<VisibleOnScreenNotifier3D>>,
    pictures: u32,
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
        let all = Aabb::new(Vector3::splat(-FAR), Vector3::splat(2.0 * FAR));
        node.set_custom_aabb(all);
        parent.add_child(&node);
        self.nodes.push(node);
        self.pictures = 0;
        self.drawn.get_or_insert_with(|| {
            let mut drawn = VisibleOnScreenNotifier3D::new_alloc();
            drawn.set_name("FirstDrawn");
            drawn.set_aabb(all);
            parent.add_child(&drawn);
            drawn
        });
    }

    /// A frame's tick: let go of once they've been drawn
    pub fn tick(&mut self) {
        if !self.drawn.as_ref().is_some_and(|drawn| drawn.is_on_screen()) {
            return;
        }
        self.pictures += 1;
        if self.pictures == FRAMES {
            self.nodes.drain(..).for_each(|mut node| node.queue_free());
            self.drawn.take().into_iter().for_each(|mut drawn| drawn.queue_free());
        }
    }
}
