//! Deterministic, offline plane cuts with closed interior faces, UV interpolation
//! and material preservation. No procedural geometry work runs in Simulation.
use glam::{Vec2, Vec3, Vec4};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug)]
pub struct Vertex {
    pub position: Vec3,
    pub normal: Vec3,
    pub uv: Vec2,
    pub uv1: Vec2,
    pub tangent: Vec4,
    pub color: Vec4,
}
impl Vertex {
    fn lerp(self, other: Self, t: f32) -> Self {
        Self {
            position: self.position.lerp(other.position, t),
            normal: self.normal.lerp(other.normal, t).normalize_or_zero(),
            uv: self.uv.lerp(other.uv, t),
            uv1: self.uv1.lerp(other.uv1, t),
            tangent: self.tangent.lerp(other.tangent, t),
            color: self.color.lerp(other.color, t),
        }
    }
}
#[derive(Clone, Debug)]
pub struct Triangle {
    pub vertices: [Vertex; 3],
    pub material: u32,
}
#[derive(Clone, Debug, Default)]
pub struct FractureMesh {
    pub triangles: Vec<Triangle>,
}
type Key = [i64; 3];
fn key(p: Vec3, epsilon: f32) -> Key {
    p.to_array().map(|v| (v / epsilon).round() as i64)
}
struct Points {
    values: Vec<Vec3>,
    cells: BTreeMap<Key, Vec<usize>>,
    epsilon: f32,
}
impl Points {
    fn insert(&mut self, p: Vec3) -> usize {
        let cell = key(p, self.epsilon);
        for x in -1..=1 {
            for y in -1..=1 {
                for z in -1..=1 {
                    if let Some(indices) = self.cells.get(&[cell[0] + x, cell[1] + y, cell[2] + z])
                    {
                        for &index in indices {
                            if self.values[index].distance_squared(p) <= self.epsilon * self.epsilon
                            {
                                return index;
                            }
                        }
                    }
                }
            }
        }
        let index = self.values.len();
        self.values.push(p);
        self.cells.entry(cell).or_default().push(index);
        index
    }
}
impl FractureMesh {
    pub fn collision_hull(&self, center: Vec3) -> Result<crate::surface::SurfaceMesh, String> {
        let points = self
            .triangles
            .iter()
            .flat_map(|triangle| {
                triangle.vertices.map(|vertex| {
                    let p = vertex.position - center;
                    rapier3d::na::Point3::new(p.x, p.y, p.z)
                })
            })
            .collect::<Vec<_>>();
        let (vertices, triangles) = rapier3d::parry::transformation::try_convex_hull(&points)
            .map_err(|error| format!("Colisor do fragmento: {error:?}"))?;
        Ok(crate::surface::SurfaceMesh {
            vertices: vertices
                .into_iter()
                .map(|p| Vec3::new(p.x, p.y, p.z))
                .collect(),
            triangles,
            render: false,
            convex_collision: true,
            ..Default::default()
        })
    }
    pub fn bounds(&self) -> (Vec3, Vec3) {
        self.triangles.iter().flat_map(|t| &t.vertices).fold(
            (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY)),
            |(lo, hi), v| (lo.min(v.position), hi.max(v.position)),
        )
    }
    pub fn volume(&self) -> f32 {
        let (lo, hi) = self.bounds();
        let origin = (lo + hi) * 0.5;
        self.triangles
            .iter()
            .map(|t| {
                let [a, b, c] = t.vertices.map(|v| v.position - origin);
                f64::from(a.dot(b.cross(c))) / 6.
            })
            .sum::<f64>()
            .abs() as f32
    }
    pub fn validate_closed(&self) -> Result<(), String> {
        if self.triangles.is_empty() || self.triangles.len() > 2_000_000 {
            return Err("Malha vazia ou acima do limite de 2 milhões de triângulos".into());
        }
        let (lo, hi) = self.bounds();
        let epsilon = (hi - lo).length().max(1.) * 1e-6;
        let mut edges = BTreeMap::new();
        for triangle in &self.triangles {
            if triangle.vertices.iter().any(|v| {
                !v.position.is_finite()
                    || !v.normal.is_finite()
                    || !v.uv.is_finite()
                    || !v.uv1.is_finite()
                    || !v.tangent.is_finite()
                    || !v.color.is_finite()
            }) {
                return Err("A malha contém atributos não finitos".into());
            }
            let ids = triangle.vertices.map(|v| key(v.position, epsilon));
            for i in 0..3 {
                let (a, b) = (ids[i], ids[(i + 1) % 3]);
                if a == b {
                    return Err("A malha contém arestas degeneradas".into());
                }
                let edge = edges.entry((a.min(b), a.max(b))).or_insert((0, 0));
                edge.0 += 1;
                edge.1 += if a < b { 1 } else { -1 };
            }
        }
        if edges
            .values()
            .any(|&(count, orientation)| count != 2 || orientation != 0)
        {
            return Err(
                "Fratura volumétrica exige uma malha fechada, sem arestas abertas ou não manifold"
                    .into(),
            );
        }
        if self.volume() <= epsilon.powi(3) {
            return Err("A malha não tem volume".into());
        }
        Ok(())
    }
}

pub fn prepare(
    source: &FractureMesh,
    pieces: u32,
    seed: u64,
    interior_material: u32,
) -> Result<Vec<FractureMesh>, String> {
    if !(2..=128).contains(&pieces) {
        return Err("Escolha entre 2 e 128 partes".into());
    }
    source.validate_closed()?;
    let mut fragments = vec![source.clone()];
    let mut random = seed.max(1);
    let mut next = || {
        random ^= random << 13;
        random ^= random >> 7;
        random ^= random << 17;
        (random >> 40) as f32 / (1_u32 << 24) as f32
    };
    while fragments.len() < pieces as usize {
        let index = fragments
            .iter()
            .enumerate()
            .max_by(|(_, a), (_, b)| a.volume().total_cmp(&b.volume()))
            .unwrap()
            .0;
        let (lo, hi) = fragments[index].bounds();
        let size = hi - lo;
        let mut normal = Vec3::new(next() - 0.5, next() - 0.5, next() - 0.5) * 0.3;
        let axis = if size.x >= size.y && size.x >= size.z {
            0
        } else if size.y >= size.z {
            1
        } else {
            2
        };
        normal[axis] = 1.;
        normal = normal.normalize();
        let at = (lo + hi) * 0.5 + normal * size[axis] * (next() - 0.5) * 0.2;
        let (front, back) = split(&fragments[index], normal, normal.dot(at), interior_material)
            .map_err(|error| format!("Corte {}: {error}", fragments.len()))?;
        fragments[index] = front;
        fragments.push(back);
        if fragments.iter().map(|m| m.triangles.len()).sum::<usize>() > 2_000_000 {
            return Err("A fratura ultrapassou o orçamento de triângulos".into());
        }
    }
    Ok(fragments)
}

fn clip(triangle: &Triangle, normal: Vec3, distance: f32, positive: bool) -> Vec<Triangle> {
    let mut polygon = Vec::new();
    for i in 0..3 {
        let a = triangle.vertices[i];
        let b = triangle.vertices[(i + 1) % 3];
        let da = normal.dot(a.position) - distance;
        let db = normal.dot(b.position) - distance;
        let inside_a = if positive { da >= 0. } else { da <= 0. };
        let inside_b = if positive { db >= 0. } else { db <= 0. };
        if inside_a {
            polygon.push(a);
        }
        if inside_a != inside_b {
            polygon.push(a.lerp(b, da / (da - db)));
        }
    }
    let mut triangles = Vec::new();
    for i in 1..polygon.len().saturating_sub(1) {
        let vertices = [polygon[0], polygon[i], polygon[i + 1]];
        let [a, b, c] = vertices.map(|v| v.position);
        if (b - a).cross(c - a).length_squared() > 1e-20 {
            triangles.push(Triangle {
                vertices,
                material: triangle.material,
            });
        }
    }
    triangles
}

fn split(
    mesh: &FractureMesh,
    normal: Vec3,
    distance: f32,
    material: u32,
) -> Result<(FractureMesh, FractureMesh), String> {
    let (lo, hi) = mesh.bounds();
    let epsilon = (hi - lo).length().max(1.) * 1e-6;
    let mut points = Points {
        values: vec![],
        cells: BTreeMap::new(),
        epsilon,
    };
    let mut segments = BTreeSet::new();
    let mut front = FractureMesh::default();
    let mut back = FractureMesh::default();
    for triangle in &mesh.triangles {
        front
            .triangles
            .extend(clip(triangle, normal, distance, true));
        back.triangles
            .extend(clip(triangle, normal, distance, false));
        let mut crossed = BTreeMap::new();
        for i in 0..3 {
            let a = triangle.vertices[i].position;
            let b = triangle.vertices[(i + 1) % 3].position;
            let da = normal.dot(a) - distance;
            let db = normal.dot(b) - distance;
            if da == 0. {
                crossed.insert(points.insert(a), a);
            }
            if da * db < 0. {
                let p = a.lerp(b, da / (da - db));
                crossed.insert(points.insert(p), p);
            }
        }
        if crossed.len() == 2 {
            let mut it = crossed.into_iter();
            let (a, _) = it.next().unwrap();
            let (b, _) = it.next().unwrap();
            segments.insert((a.min(b), a.max(b)));
        }
    }
    let mut links: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (a, b) in &segments {
        links.entry(*a).or_default().push(*b);
        links.entry(*b).or_default().push(*a);
    }
    if links.is_empty() || links.values().any(|neighbors| neighbors.len() != 2) {
        return Err("Não foi possível fechar o corte; a geometria original foi preservada".into());
    }
    let u = normal
        .cross(if normal.y.abs() < 0.9 {
            Vec3::Y
        } else {
            Vec3::X
        })
        .normalize();
    let v = normal.cross(u);
    let mut loops = Vec::new();
    let mut remaining = links.keys().copied().collect::<BTreeSet<_>>();
    while let Some(&start) = remaining.first() {
        let mut ring = vec![];
        let mut previous = start;
        let mut current = start;
        loop {
            if !remaining.remove(&current) {
                return Err("Contorno de corte inválido".into());
            }
            let p = points.values[current];
            ring.push((p, Vec2::new(p.dot(u), p.dot(v))));
            let neighbors = &links[&current];
            let next = if neighbors[0] != previous {
                neighbors[0]
            } else {
                neighbors[1]
            };
            previous = current;
            current = next;
            if current == start {
                break;
            }
        }
        loops.push(ring);
    }
    let depths = loops
        .iter()
        .enumerate()
        .map(|(i, ring)| {
            loops
                .iter()
                .enumerate()
                .filter(|(j, other)| *j != i && contains(other, ring[0].1))
                .count()
        })
        .collect::<Vec<_>>();
    for (i, ring) in loops
        .iter()
        .enumerate()
        .filter(|(i, _)| depths[*i] % 2 == 0)
    {
        let mut vertices = ring.clone();
        let mut holes = Vec::new();
        for (j, hole) in loops.iter().enumerate() {
            if depths[j] == depths[i] + 1 && contains(ring, hole[0].1) {
                holes.push(vertices.len());
                vertices.extend(hole);
            }
        }
        let coords = vertices
            .iter()
            .flat_map(|(_, p)| [f64::from(p.x), f64::from(p.y)])
            .collect::<Vec<_>>();
        let indices =
            earcutr::earcut(&coords, &holes, 2).map_err(|e| format!("Tampa do corte: {e}"))?;
        for triangle in indices.as_chunks::<3>().0 {
            let mut vertices = [triangle[0], triangle[1], triangle[2]].map(|index| {
                let (p, uv) = vertices[index];
                Vertex {
                    position: p,
                    normal,
                    uv,
                    uv1: uv,
                    tangent: u.extend(1.),
                    color: Vec4::ONE,
                }
            });
            if (vertices[1].position - vertices[0].position)
                .cross(vertices[2].position - vertices[0].position)
                .dot(normal)
                < 0.
            {
                vertices.swap(1, 2);
            }
            back.triangles.push(Triangle { vertices, material });
            vertices.swap(1, 2);
            for vertex in &mut vertices {
                vertex.normal = -normal;
                vertex.tangent.w = -1.;
            }
            front.triangles.push(Triangle { vertices, material });
        }
    }
    if front.volume() <= epsilon.powi(3) || back.volume() <= epsilon.powi(3) {
        return Err("O corte produziu uma parte sem volume".into());
    }
    Ok((front, back))
}
fn contains(ring: &[(Vec3, Vec2)], point: Vec2) -> bool {
    let mut inside = false;
    for i in 0..ring.len() {
        let a = ring[i].1;
        let b = ring[(i + 1) % ring.len()].1;
        if (a.y > point.y) != (b.y > point.y)
            && point.x < (b.x - a.x) * (point.y - a.y) / (b.y - a.y) + a.x
        {
            inside = !inside;
        }
    }
    inside
}
