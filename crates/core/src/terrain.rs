//! Shared, content-addressed terrain tiles. Editing a vertex invalidates only its incident tiles.
use crate::scene::Terrain;
use glam::Vec3;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    hash::{Hash, Hasher},
    sync::Arc,
};

pub const TILE_CELLS: u32 = 8;
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TerrainLayer {
    pub name: String,
    pub base_color: String,
    pub normal: String,
    pub roughness: String,
    pub tint: [f32; 3],
    pub tile_meters: f32,
}
impl Default for TerrainLayer {
    fn default() -> Self {
        Self {
            name: "Solo".into(),
            base_color: String::new(),
            normal: String::new(),
            roughness: String::new(),
            tint: [0.28, 0.32, 0.16],
            tile_meters: 4.,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TerrainPaint {
    pub layers: Vec<TerrainLayer>,
    /// Sparse weights at terrain vertices. Missing samples use layer zero.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub weights: BTreeMap<u32, [u8; 4]>,
    #[serde(default = "default_bake_resolution")]
    pub bake_resolution: u32,
}
impl Default for TerrainPaint {
    fn default() -> Self {
        Self {
            layers: vec![],
            weights: BTreeMap::new(),
            bake_resolution: 256,
        }
    }
}
pub fn default_bake_resolution() -> u32 {
    256
}
impl TerrainPaint {
    pub fn is_empty(&self) -> bool {
        self.layers.is_empty()
    }
    pub fn weights_at(&self, terrain_size: u32, x: u32, z: u32) -> [u8; 4] {
        self.weights
            .get(&(z * (terrain_size + 1) + x))
            .copied()
            .unwrap_or([255, 0, 0, 0])
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SculptMode {
    #[default]
    Raise,
    Lower,
    Smooth,
    Flatten,
    Hole,
    Restore,
}
pub fn brush(terrain: &mut Terrain, center: Vec3, radius: f32, strength: f32, mode: SculptMode) {
    if radius <= 0. || !radius.is_finite() || !strength.is_finite() {
        return;
    }
    let half = terrain.size as f32 * 0.5;
    let min_x = (center.x + half - radius).floor().max(0.) as u32;
    let max_x = (center.x + half + radius).ceil().min(terrain.size as f32) as u32;
    let min_z = (center.z + half - radius).floor().max(0.) as u32;
    let max_z = (center.z + half + radius).ceil().min(terrain.size as f32) as u32;
    let old = (mode == SculptMode::Smooth).then(|| terrain.heights.clone());
    let side = terrain.size + 1;
    for z in min_z..=max_z {
        for x in min_x..=max_x {
            let distance = if matches!(mode, SculptMode::Hole | SculptMode::Restore) {
                let lower = glam::Vec2::new(x as f32 - half, z as f32 - half);
                let cursor = glam::Vec2::new(center.x, center.z);
                cursor.distance(cursor.clamp(lower, lower + glam::Vec2::ONE))
            } else {
                glam::Vec2::new(x as f32 - half - center.x, z as f32 - half - center.z).length()
            };
            if distance > radius {
                continue;
            }
            let amount = strength.max(0.) * (1. - distance / radius);
            let index = (z * side + x) as usize;
            match mode {
                SculptMode::Raise => terrain.heights[index] += amount,
                SculptMode::Lower => terrain.heights[index] -= amount,
                SculptMode::Flatten => {
                    terrain.heights[index] += (center.y - terrain.heights[index]) * amount.min(1.)
                }
                SculptMode::Smooth => {
                    let source = old.as_ref().unwrap();
                    let mut sum = 0.;
                    let mut count = 0.;
                    for nz in z.saturating_sub(1)..=(z + 1).min(terrain.size) {
                        for nx in x.saturating_sub(1)..=(x + 1).min(terrain.size) {
                            sum += source[(nz * side + nx) as usize];
                            count += 1.;
                        }
                    }
                    terrain.heights[index] +=
                        (sum / count - terrain.heights[index]) * amount.min(1.);
                }
                SculptMode::Hole if x < terrain.size && z < terrain.size => {
                    terrain.holes.insert(z * terrain.size + x);
                }
                SculptMode::Restore => {
                    terrain.holes.remove(&(z * terrain.size + x));
                }
                _ => {}
            }
        }
    }
    terrain.revision += 1;
}
pub fn paint(terrain: &mut Terrain, center: Vec3, radius: f32, strength: f32, layer: usize) {
    if layer >= terrain.paint.layers.len().min(4) || radius <= 0. {
        return;
    }
    let half = terrain.size as f32 * 0.5;
    for z in (center.z + half - radius).floor().max(0.) as u32
        ..=(center.z + half + radius).ceil().min(terrain.size as f32) as u32
    {
        for x in (center.x + half - radius).floor().max(0.) as u32
            ..=(center.x + half + radius).ceil().min(terrain.size as f32) as u32
        {
            let d =
                glam::Vec2::new(x as f32 - half - center.x, z as f32 - half - center.z).length();
            if d > radius {
                continue;
            }
            let mut w = terrain.paint.weights_at(terrain.size, x, z).map(f32::from);
            let t = (strength * (1. - d / radius)).clamp(0., 1.);
            for (i, weight) in w.iter_mut().enumerate() {
                *weight = *weight * (1. - t) + if i == layer { 255. * t } else { 0. };
            }
            terrain
                .paint
                .weights
                .insert(z * (terrain.size + 1) + x, w.map(|v| v.round() as u8));
        }
    }
    terrain.revision += 1;
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct TileId {
    pub x: u32,
    pub z: u32,
}
#[derive(Clone, Debug)]
pub struct TerrainTile {
    pub id: TileId,
    pub cells: [u32; 4],
    pub fingerprint: u64,
    pub generation: u64,
    pub vertices: Vec<[f32; 3]>,
    pub triangles: Vec<[u32; 3]>,
}
#[derive(Clone, Debug, Default)]
pub struct BakeDelta {
    pub rebuilt: Vec<TileId>,
    pub removed: Vec<TileId>,
}
impl BakeDelta {
    pub fn is_empty(&self) -> bool {
        self.rebuilt.is_empty() && self.removed.is_empty()
    }
}
#[derive(Clone, Debug, Default)]
pub struct TerrainBake {
    pub tiles: BTreeMap<TileId, Arc<TerrainTile>>,
    pub generation: u64,
}
impl TerrainBake {
    pub fn build(terrain: &Terrain) -> Self {
        let mut bake = Self::default();
        bake.update(terrain);
        bake
    }
    pub fn update(&mut self, terrain: &Terrain) -> BakeDelta {
        let count = terrain.size.div_ceil(TILE_CELLS);
        let removed = self
            .tiles
            .keys()
            .filter(|id| id.x >= count || id.z >= count)
            .copied()
            .collect();
        let mut delta = BakeDelta {
            removed,
            ..Default::default()
        };
        for id in &delta.removed {
            self.tiles.remove(id);
        }
        for z in 0..count {
            for x in 0..count {
                let id = TileId { x, z };
                let cells = [
                    x * TILE_CELLS,
                    z * TILE_CELLS,
                    ((x + 1) * TILE_CELLS).min(terrain.size),
                    ((z + 1) * TILE_CELLS).min(terrain.size),
                ];
                let fingerprint = tile_fingerprint(terrain, cells);
                if self
                    .tiles
                    .get(&id)
                    .is_some_and(|t| t.fingerprint == fingerprint)
                {
                    continue;
                }
                self.generation += 1;
                delta.rebuilt.push(id);
                let n = cells[2] - cells[0] + 1;
                let mut vertices = vec![];
                for vz in cells[1]..=cells[3] {
                    for vx in cells[0]..=cells[2] {
                        vertices.push(vertex(terrain, vx, vz).to_array());
                    }
                }
                let mut triangles = vec![];
                for cz in 0..cells[3] - cells[1] {
                    for cx in 0..cells[2] - cells[0] {
                        if terrain.is_hole(cells[0] + cx, cells[1] + cz) {
                            continue;
                        }
                        let a = cz * n + cx;
                        triangles.extend([[a + n, a + n + 1, a + 1], [a + n, a + 1, a]]);
                    }
                }
                self.tiles.insert(
                    id,
                    Arc::new(TerrainTile {
                        id,
                        cells,
                        fingerprint,
                        generation: self.generation,
                        vertices,
                        triangles,
                    }),
                );
            }
        }
        delta
    }
}
pub fn vertex(terrain: &Terrain, x: u32, z: u32) -> Vec3 {
    let half = terrain.size as f32 * 0.5;
    Vec3::new(
        x as f32 - half,
        terrain.heights[(z * (terrain.size + 1) + x) as usize],
        z as f32 - half,
    )
}
pub fn cell_triangles(terrain: &Terrain, x: u32, z: u32) -> [[Vec3; 3]; 2] {
    let a = vertex(terrain, x, z);
    let b = vertex(terrain, x + 1, z);
    let c = vertex(terrain, x, z + 1);
    let d = vertex(terrain, x + 1, z + 1);
    [[c, d, b], [c, b, a]]
}
fn tile_fingerprint(terrain: &Terrain, cells: [u32; 4]) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    terrain.size.hash(&mut h);
    cells.hash(&mut h);
    terrain.paint.layers.is_empty().hash(&mut h);
    for z in cells[1]..cells[3] {
        for x in cells[0]..cells[2] {
            terrain.is_hole(x, z).hash(&mut h);
        }
    }
    for z in cells[1]..=cells[3] {
        for x in cells[0]..=cells[2] {
            terrain.heights[(z * (terrain.size + 1) + x) as usize]
                .to_bits()
                .hash(&mut h);
        }
    }
    h.finish()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edits_reuse_unaffected_tiles_and_both_sides_of_seams() {
        let mut t = Terrain::default();
        let mut bake = TerrainBake::build(&t);
        assert_eq!(bake.tiles.len(), 16);
        let stable = bake.tiles[&TileId { x: 3, z: 3 }].clone();
        t.heights[2 * 33 + 2] = 1.;
        let delta = bake.update(&t);
        assert_eq!(delta.rebuilt, vec![TileId { x: 0, z: 0 }]);
        assert!(Arc::ptr_eq(&stable, &bake.tiles[&TileId { x: 3, z: 3 }]));
        t.heights[8 * 33 + 8] = 1.;
        let delta = bake.update(&t);
        assert_eq!(delta.rebuilt.len(), 4);
        assert!(delta.rebuilt.contains(&TileId { x: 1, z: 1 }));
        assert!(bake.update(&t).is_empty());
    }
    #[test]
    fn partial_tiles_and_resizing_remove_old_geometry() {
        let mut t = Terrain {
            size: 10,
            heights: vec![0.; 121],
            revision: 0,
            holes: Default::default(),
            paint: Default::default(),
        };
        let mut bake = TerrainBake::build(&t);
        assert_eq!(bake.tiles.len(), 4);
        assert_eq!(bake.tiles[&TileId { x: 1, z: 1 }].triangles.len(), 8);
        t.size = 4;
        t.heights = vec![0.; 25];
        let delta = bake.update(&t);
        assert_eq!(delta.removed.len(), 3);
        assert_eq!(bake.tiles.len(), 1);
    }
}
