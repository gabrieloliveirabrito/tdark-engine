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
