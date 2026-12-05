use crate::scene::{Primitive, Terrain};
use glam::{Vec2, Vec3};
use std::{collections::HashMap, sync::Arc};
#[derive(Clone, Debug, Default)]
pub struct MeshData {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub tangents: Vec<[f32; 4]>,
    pub colors: Vec<[f32; 4]>,
    pub indices: Vec<u32>,
}
impl MeshData {
    fn vertex(&mut self, p: Vec3, n: Vec3, uv: Vec2, color: [f32; 4]) -> u32 {
        let i = self.positions.len() as u32;
        self.positions.push(p.to_array());
        self.normals.push(n.to_array());
        self.uvs.push(uv.to_array());
        let t = if n.y.abs() > 0.99 {
            Vec3::X
        } else {
            Vec3::Y.cross(n).normalize_or_zero()
        };
        self.tangents.push([t.x, t.y, t.z, 1.]);
        self.colors.push(color);
        i
    }
    fn quad(&mut self, points: [Vec3; 4], normal: Vec3, color: [f32; 4]) {
        let b = self.positions.len() as u32;
        for (p, uv) in points
            .into_iter()
            .zip([Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y])
        {
            self.vertex(p, normal, uv, color);
        }
        self.indices.extend([b, b + 1, b + 2, b, b + 2, b + 3]);
    }
    pub fn primitive(kind: Primitive, tessellation: u32) -> Self {
        let mut m = Self::default();
        let white = [1.; 4];
        if kind == Primitive::Cube {
            for (n, u, v) in [
                (Vec3::X, -Vec3::Z, Vec3::Y),
                (-Vec3::X, Vec3::Z, Vec3::Y),
                (Vec3::Y, Vec3::X, -Vec3::Z),
                (-Vec3::Y, Vec3::X, Vec3::Z),
                (Vec3::Z, Vec3::X, Vec3::Y),
                (-Vec3::Z, -Vec3::X, Vec3::Y),
            ] {
                m.quad(
                    [
                        (n - u - v) * 0.5,
                        (n + u - v) * 0.5,
                        (n + u + v) * 0.5,
                        (n - u + v) * 0.5,
                    ],
                    n,
                    white,
                );
            }
            return m;
        }
        if kind == Primitive::Plane {
            m.quad(
                [
                    Vec3::new(-0.5, 0., 0.5),
                    Vec3::new(0.5, 0., 0.5),
                    Vec3::new(0.5, 0., -0.5),
                    Vec3::new(-0.5, 0., -0.5),
                ],
                Vec3::Y,
                white,
            );
            return m;
        }
        let segments = tessellation.clamp(8, 128);
        let rings = if matches!(kind, Primitive::Sphere | Primitive::Capsule) {
            segments / 2
        } else {
            1
        };
        for j in 0..=rings {
            let t = j as f32 / rings as f32;
            for i in 0..=segments {
                let a = i as f32 / segments as f32 * std::f32::consts::TAU;
                let radial = Vec3::new(a.cos(), 0., a.sin());
                let (p, n) = match kind {
                    Primitive::Sphere => {
                        let angle = t * std::f32::consts::PI;
                        let n = radial * angle.sin() + Vec3::Y * angle.cos();
                        (n * 0.5, n)
                    }
                    Primitive::Capsule => {
                        let angle = t * std::f32::consts::PI;
                        let n = radial * angle.sin() + Vec3::Y * angle.cos();
                        (n * 0.25 + Vec3::Y * if t < 0.5 { 0.25 } else { -0.25 }, n)
                    }
                    Primitive::Cone => (
                        radial * (0.5 * t) + Vec3::Y * (0.5 - t),
                        (radial + Vec3::Y * 0.5).normalize(),
                    ),
                    _ => (radial * 0.5 + Vec3::Y * (0.5 - t), radial),
                };
                m.vertex(p, n, Vec2::new(i as f32 / segments as f32, t), white);
            }
        }
        for j in 0..rings {
            for i in 0..segments {
                let a = j * (segments + 1) + i;
                let b = a + segments + 1;
                m.indices.extend([a, a + 1, b + 1, a, b + 1, b]);
            }
        }
        if matches!(kind, Primitive::Cylinder | Primitive::Cone) {
            for top in [false, true] {
                if top && kind == Primitive::Cone {
                    continue;
                }
                let y = if top { 0.5 } else { -0.5 };
                let n = if top { Vec3::Y } else { -Vec3::Y };
                let c = m.vertex(Vec3::Y * y, n, Vec2::splat(0.5), white);
                for i in 0..segments {
                    let a = i as f32 / segments as f32 * std::f32::consts::TAU;
                    let b = (i + 1) as f32 / segments as f32 * std::f32::consts::TAU;
                    let p = m.vertex(
                        Vec3::new(a.cos() * 0.5, y, a.sin() * 0.5),
                        n,
                        Vec2::new(a.cos(), a.sin()) * 0.5 + Vec2::splat(0.5),
                        white,
                    );
                    let q = m.vertex(
                        Vec3::new(b.cos() * 0.5, y, b.sin() * 0.5),
                        n,
                        Vec2::new(b.cos(), b.sin()) * 0.5 + Vec2::splat(0.5),
                        white,
                    );
                    if top {
                        m.indices.extend([c, q, p]);
                    } else {
                        m.indices.extend([c, p, q]);
                    }
                }
            }
        }
        m
    }
    pub fn terrain(terrain: &Terrain) -> Self {
        Self::terrain_region(terrain, [0, 0, terrain.size, terrain.size])
    }
    pub fn terrain_tile(terrain: &Terrain, tile: &crate::terrain::TerrainTile) -> Self {
        Self::terrain_region(terrain, tile.cells)
    }
    fn terrain_region(terrain: &Terrain, cells: [u32; 4]) -> Self {
        let mut m = Self::default();
        for z in cells[1]..cells[3] {
            for x in cells[0]..cells[2] {
                if terrain.is_hole(x, z) {
                    continue;
                }
                let c = if (x + z).is_multiple_of(2) {
                    0.76
                } else {
                    0.43
                };
                for tri in crate::terrain::cell_triangles(terrain, x, z) {
                    let normal = (tri[1] - tri[0]).cross(tri[2] - tri[0]).normalize_or_zero();
                    for p in tri {
                        let painted = !terrain.paint.layers.is_empty();
                        let half = terrain.size as f32 * 0.5;
                        let uv = if painted {
                            Vec2::new(
                                (p.x + half - cells[0] as f32) / (cells[2] - cells[0]) as f32,
                                (p.z + half - cells[1] as f32) / (cells[3] - cells[1]) as f32,
                            )
                        } else {
                            Vec2::new(p.x, p.z)
                        };
                        let normal = if painted {
                            Vec3::new(
                                terrain.height(p.x - 1., p.z) - terrain.height(p.x + 1., p.z),
                                2.,
                                terrain.height(p.x, p.z - 1.) - terrain.height(p.x, p.z + 1.),
                            )
                            .normalize_or_zero()
                        } else {
                            normal
                        };
                        let i =
                            m.vertex(p, normal, uv, if painted { [1.; 4] } else { [c, c, c, 1.] });
                        m.indices.push(i);
                    }
                }
            }
        }
        m
    }
}
#[derive(Default)]
pub struct MeshCache {
    meshes: HashMap<(Primitive, u32), Arc<MeshData>>,
}
impl MeshCache {
    pub fn get(&mut self, kind: Primitive, tess: u32) -> Arc<MeshData> {
        self.meshes
            .entry((kind, tess.clamp(8, 128)))
            .or_insert_with(|| Arc::new(MeshData::primitive(kind, tess)))
            .clone()
    }
    pub fn len(&self) -> usize {
        self.meshes.len()
    }
    pub fn is_empty(&self) -> bool {
        self.meshes.is_empty()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn indexed_meshes_and_reuse() {
        let mut c = MeshCache::default();
        for kind in Primitive::ALL {
            let a = c.get(kind, 24);
            let b = c.get(kind, 24);
            assert!(Arc::ptr_eq(&a, &b));
            assert!(!a.indices.is_empty());
            assert_eq!(a.positions.len(), a.normals.len());
            assert_eq!(a.positions.len(), a.tangents.len());
            for &i in &a.indices {
                assert!((i as usize) < a.positions.len());
            }
            for n in &a.normals {
                assert!((Vec3::from(*n).length() - 1.).abs() < 0.001);
            }
        }
        assert_eq!(c.len(), 6);
    }
}
