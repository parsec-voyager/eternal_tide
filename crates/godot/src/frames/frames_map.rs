//! A map's frames as exported (tools/export_map.py's frames_of()) and loaded: the settings, the pieces' solids by
//! level color and kind, and parts.py's constants the tick uses (out of frames.rs: the code review's split of 16
//! December 2026, moved as it was).

use super::*;

/// The map's frames as exported (tools/export_map.py's frames_of()): the settings, the pieces' solids by level color
/// (phase) and kind, what the lay-out needs of them, and parts.py's constants the tick uses
pub struct FramesMap {
    pub first: i64,
    pub build: f64,
    pub ahead: f64,
    pub margin: f64,
    pub exact_from: f64,
    pub window: f64,
    pub count: usize,
    pub fade: Option<[f64; 2]>,
    pub phases: usize,
    pub solids: Solids,
    /// How far any piece's corner reaches from where its distance is measured (parts.Shape.reach's most), and each
    /// kind's (its sizes)
    pub reach: f64,
    pub reaches: [f64; 2],
    pub posts: bool,
    pub beams: bool,
    /// The hole under a beam, an arch's, to fly through (solids::opening())
    pub opening: Option<(f64, f64)>,
    /// Whether any of a kind's pieces has a side left out (a post, open below its ground): its inside shows there
    pub open: [bool; 2],
    /// Each level color's posts, then its beams (phase * 2 + kind)
    pub refs: Vec<Solid>,
    /// The giant levels' shape, and each piece's colors (a level's phase picks one)
    pub giant: GiantShape,
    pub colors: Vec<Vec<[f32; 4]>>,
    pub budget: f64,
    pub loops_stale: i64,
    pub ink: f64,
    pub lead_most: f64,
    pub cost_first: f64,
    pub rising_late: f64,
    pub global_points: f64,
    pub first_reach: f64,
    /// The giant levels' windows (parts.py's LEVEL_CELLS, CLIMB_LEAD, VIEWS_LEAST, VIEWS_MOST, SHELL_STEP;
    /// schedule.OVERBUILT)
    pub level_cells: f64,
    pub climb_lead: f64,
    pub views_least: f64,
    pub views_most: f64,
    pub shell_step: f64,
    pub overbuilt: f64,
    /// Frames are on every step-th level from the first: a substitution rule's level_step (Penrose's 2), else 1 (set
    /// by the map's loading, which knows the rule)
    pub step: i64,
}

impl FramesMap {
    /// Whether the beams bend to follow the floor (a smooth chart's, a sphere's; set by the map's loading, before the
    /// frames are made): on flat faces every beam's bend is 0
    pub fn bends(&self) -> bool {
        self.giant.shape.bend.is_some()
    }

    /// Whether a level has frames (parts.drawn()): every step-th from the first, so the same levels have them wherever
    /// the drone is and however it has looped
    pub fn drawn(&self, level: i64) -> bool {
        (level - self.first).rem_euclid(self.step) == 0
    }

    /// A level's colors (parts.level_phase()): each level with frames takes the next of its pieces' colors, so all of
    /// them still come round in turn
    pub fn phase(&self, level: i64) -> usize {
        level.div_euclid(self.step).rem_euclid(self.phases as i64) as usize
    }
}

/// The map's frames, or None if it has none
pub fn load(data: &Value) -> Result<Option<FramesMap>, String> {
    let Some(frames) = data.get("frames").filter(|v| !v.is_null()) else { return Ok(None) };
    let s = field(frames, "settings")?;
    let c = field(frames, "constants")?;
    let fade = match s.get("fade").and_then(|f| f.as_array()) {
        Some(f) if f.len() >= 2 => Some([f[0].as_f64().unwrap_or(4.0), f[1].as_f64().unwrap_or(8.0)]),
        _ => None,
    };
    let (mut pieces, mut colors): (Vec<Piece>, Vec<Vec<[f32; 4]>>) = (Vec::new(), Vec::new());
    for piece in field(frames, "pieces")?.as_array().ok_or("frames' pieces: not a list")? {
        let axes = piece.get("axes").and_then(|a| a.as_str()).unwrap_or("xy");
        let axis = |ch: Option<char>| "xyz".find(ch.unwrap_or('x')).unwrap_or(0);
        let (a, b) = (axis(axes.chars().next()), axis(axes.chars().nth(1)));
        let polygon: Vec<[f64; 2]> = field(piece, "polygon")?
            .as_array()
            .ok_or("a piece's polygon: not a list")?
            .iter()
            .map(|p| [p[0].as_f64().unwrap_or(0.0), p[1].as_f64().unwrap_or(0.0)])
            .collect();
        if polygon.len() < 3 || a == b {
            return Err("a piece's polygon: under three corners, or one axis twice".into());
        }
        colors.push(
            piece
                .get("colors")
                .and_then(|c| c.as_array())
                .map(|list| list.iter().map(|c| [0, 1, 2, 3].map(|i| c[i].as_f64().unwrap_or(1.0) as f32)).collect())
                .filter(|list: &Vec<[f32; 4]>| !list.is_empty())
                .unwrap_or_else(|| vec![[0.8, 0.8, 0.8, 1.0]]),
        );
        pieces.push(Piece {
            kind: usize::from(piece.get("on").and_then(|o| o.as_str()) == Some("edge")),
            a,
            b,
            polygon,
            low: piece.get("low").and_then(|v| v.as_f64()).unwrap_or(0.0),
            high: piece.get("high").and_then(|v| v.as_f64()).unwrap_or(1.0),
            open: piece
                .get("open")
                .and_then(|o| o.as_array())
                .map(|o| o.iter().filter_map(|x| x.as_str().map(String::from)).collect())
                .unwrap_or_default(),
        });
    }
    let phases = colors.iter().map(|c| c.len()).max().unwrap_or(1).max(1);
    let measures = Measures::of(&pieces);
    // Each level color's posts, then its beams: every piece of the kind in its color at that phase
    let mut refs = Vec::new();
    for phase in 0..phases {
        for kind in 0..2 {
            let mut solid = Solid::default();
            for (piece, piece_colors) in pieces.iter().zip(&colors).filter(|(p, _)| p.kind == kind) {
                let c = piece_colors[phase % piece_colors.len()];
                // (alpha 1: an instanced piece, not a giant level's face: under_shader())
                let color = Color::from_rgba(c[0], c[1], c[2], 1.0);
                for (face, triangles) in piece.faces() {
                    let normal = newell(&face);
                    let base = solid.corners.len() as i32;
                    for p in &face {
                        solid.corners.push(Vector3::new(p[0] as f32, p[1] as f32, p[2] as f32));
                        solid.normals.push(normal);
                        solid.colors.push(color);
                    }
                    solid.indices.extend(triangles.iter().flatten().map(|&i| base + i as i32));
                }
            }
            refs.push(solid);
        }
    }
    Ok(Some(FramesMap {
        first: number(s, "first_level")? as i64,
        build: number(s, "build")?,
        ahead: number(s, "ahead")?,
        margin: number(s, "margin")?,
        exact_from: number(s, "exact_from")?,
        window: number(s, "window")?,
        count: number(s, "count")?.max(1.0) as usize,
        fade,
        phases,
        solids: measures.solids(),
        reach: measures.reach[0].max(measures.reach[1]),
        reaches: measures.reach,
        posts: pieces.iter().any(|p| p.kind == 0),
        beams: pieces.iter().any(|p| p.kind == 1),
        opening: opening(&pieces),
        open: [0, 1].map(|kind| pieces.iter().any(|p| p.kind == kind && !p.open.is_empty())),
        giant: {
            let mut giant = GiantShape::of(&pieces);
            cut_at_ground(&mut giant.shape, pieces.len());
            giant
        },
        colors,
        refs,
        budget: number(c, "build_budget")?,
        loops_stale: number(c, "loops_stale")? as i64,
        ink: number(c, "ink")?,
        lead_most: number(c, "lead_most")?,
        cost_first: number(c, "cost_first")?,
        rising_late: number(c, "rising_late")?,
        global_points: number(c, "global_points")?,
        first_reach: number(c, "first_reach")?,
        level_cells: number(c, "level_cells")?,
        climb_lead: number(c, "climb_lead")?,
        views_least: number(c, "views_least")?,
        views_most: number(c, "views_most")?,
        shell_step: number(c, "shell_step")?,
        overbuilt: number(c, "overbuilt")?,
        step: 1,
    }))
}
