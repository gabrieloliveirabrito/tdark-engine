//! Geometry-backed planting surfaces, including multiple floors at the same X/Z.
use crate::scene::{EntityId, Scene};
use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SurfaceMesh {
    pub vertices: Vec<Vec3>,
    pub triangles: Vec<[u32; 3]>,
    pub material: crate::terrain::TerrainLayer,
    pub plantable: bool,
    pub interior: bool,
    /// False when geometry is a collision/planting copy of an imported PBR model.
    pub render: bool,
    pub convex_collision: bool,
}
impl Default for SurfaceMesh {
    fn default() -> Self {
        Self {
            vertices: vec![],
            triangles: vec![],
            material: Default::default(),
            plantable: false,
            interior: false,
            render: true,
            convex_collision: false,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlanarReflection {
    pub normal: Vec3,
    pub resolution_scale: f32,
}
impl Default for PlanarReflection {
    fn default() -> Self {
        Self {
            normal: Vec3::Z,
            resolution_scale: 0.5,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReflectionProbe {
    pub half_extents: Vec3,
    pub resolution: u32,
}
impl Default for ReflectionProbe {
    fn default() -> Self {
        Self {
            half_extents: Vec3::splat(16.),
            resolution: 256,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SurfaceRef {
    Terrain,
    Mesh(EntityId),
}
#[derive(Clone, Debug)]
pub struct SurfaceHit {
    pub surface: SurfaceRef,
    pub triangle: u32,
    pub position: Vec3,
    pub normal: Vec3,
    pub distance: f32,
    pub interior: bool,
    pub plantable: bool,
}
#[derive(Clone)]
struct Triangle {
    surface: SurfaceRef,
    index: u32,
    points: [Vec3; 3],
    normal: Vec3,
    interior: bool,
    plantable: bool,
}
/// Static mesh triangles indexed by 8 m world sectors. Rebuild only on geometry edits.
#[derive(Default)]
pub struct SurfaceIndex {
    triangles: Vec<Triangle>,
    sectors: std::collections::BTreeMap<(i32, i32), Vec<usize>>,
    obstacles: Vec<(EntityId, Vec3, Vec3)>,
}
fn sector(v: f32) -> i32 {
    (v / 8.).floor() as i32
}
pub fn ray_triangle(origin: Vec3, direction: Vec3, points: [Vec3; 3]) -> Option<(f32, Vec3)> {
    let e1 = points[1] - points[0];
    let e2 = points[2] - points[0];
    let p = direction.cross(e2);
    let det = e1.dot(p);
    if det.abs() < 1e-7 {
        return None;
    }
    let t = origin - points[0];
    let u = t.dot(p) / det;
    if !(0. ..=1.).contains(&u) {
        return None;
    }
    let q = t.cross(e1);
    let v = direction.dot(q) / det;
    if v < 0. || u + v > 1. {
        return None;
    }
    let distance = e2.dot(q) / det;
    (distance >= 0.).then(|| (distance, e1.cross(e2).normalize_or_zero()))
}
impl SurfaceIndex {
    /// Subtract real supporting triangles from a conservative polygon around the root.
    /// This also finds small gaps between support probes and between overlapping floors.
    pub fn footprint_supported(
        &self,
        hit: &SurfaceHit,
        radius: f32,
        tolerance: f32,
        max_slope: f32,
    ) -> bool {
        use geo::{Area, BooleanOps, Coord, LineString, MultiPolygon, Polygon};
        if radius <= 0. {
            return true;
        }
        let polygon = |points: Vec<Vec2>| {
            let ring = points
                .iter()
                .chain(points.first())
                .map(|p| Coord {
                    x: p.x as f64,
                    y: p.y as f64,
                })
                .collect();
            Polygon::new(LineString::new(ring), vec![])
        };
        let radius = radius / (std::f32::consts::PI / 32.).cos();
        let center = xz(hit.position);
        let mut missing = MultiPolygon(vec![polygon(
            (0..32)
                .map(|i| {
                    let angle = i as f32 * std::f32::consts::TAU / 32.;
                    center + Vec2::new(angle.cos(), angle.sin()) * radius
                })
                .collect(),
        )]);
        let mut visited = std::collections::BTreeSet::new();
        for z in sector(center.y - radius)..=sector(center.y + radius) {
            for x in sector(center.x - radius)..=sector(center.x + radius) {
                for id in self.sectors.get(&(x, z)).into_iter().flatten() {
                    if !visited.insert(*id) {
                        continue;
                    }
                    let triangle = &self.triangles[*id];
                    if triangle.surface != hit.surface
                        || triangle.normal.y < max_slope.to_radians().cos()
                    {
                        continue;
                    }
                    let height_difference = |point: Vec3| {
                        (point - hit.position).dot(hit.normal) / hit.normal.y.max(0.01)
                    };
                    let mut clipped = triangle.points.to_vec();
                    for sign in [-1., 1.] {
                        let input = std::mem::take(&mut clipped);
                        if input.is_empty() {
                            break;
                        }
                        for i in 0..input.len() {
                            let a = input[i];
                            let b = input[(i + 1) % input.len()];
                            let da = height_difference(a) * sign - tolerance;
                            let db = height_difference(b) * sign - tolerance;
                            if da <= 0. {
                                clipped.push(a);
                            }
                            if (da <= 0.) != (db <= 0.) {
                                clipped.push(a.lerp(b, da / (da - db)));
                            }
                        }
                    }
                    if clipped.len() >= 3 {
                        missing =
                            missing.difference(&polygon(clipped.into_iter().map(xz).collect()));
                        if missing.unsigned_area() < 1e-7 {
                            return true;
                        }
                    }
                }
            }
        }
        false
    }
    pub fn interior_at(&self, point: Vec3) -> bool {
        self.sectors
            .get(&(sector(point.x), sector(point.z)))
            .into_iter()
            .flatten()
            .any(|id| {
                let triangle = &self.triangles[*id];
                triangle.interior
                    && ray_triangle(point + Vec3::Y * 0.05, Vec3::Y, triangle.points).is_some()
            })
    }
    pub fn fingerprint_region(&self, min: Vec2, max: Vec2) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        let mut visited = std::collections::BTreeSet::new();
        for z in sector(min.y)..=sector(max.y) {
            for x in sector(min.x)..=sector(max.x) {
                for id in self.sectors.get(&(x, z)).into_iter().flatten() {
                    if visited.insert(*id) {
                        let triangle = &self.triangles[*id];
                        for point in triangle.points {
                            for value in point.to_array() {
                                value.to_bits().hash(&mut hash);
                            }
                        }
                        triangle.plantable.hash(&mut hash);
                        triangle.interior.hash(&mut hash);
                    }
                }
            }
        }
        for (id, a, b) in &self.obstacles {
            if xz(*a).cmple(max).all() && xz(*b).cmpge(min).all() {
                id.hash(&mut hash);
                for value in a.to_array().into_iter().chain(b.to_array()) {
                    value.to_bits().hash(&mut hash);
                }
            }
        }
        hash.finish()
    }
    pub fn terrain_obstructed(
        scene: &Scene,
        base: Vec3,
        radius: f32,
        bottom: f32,
        height: f32,
    ) -> bool {
        let min = base + Vec3::new(-radius, bottom, -radius);
        let max = base + Vec3::new(radius, height, radius);
        let half = scene.terrain.size as f32 * 0.5;
        for z in ((min.z + half).floor().max(0.) as u32)
            ..=((max.z + half)
                .floor()
                .min(scene.terrain.size.saturating_sub(1) as f32) as u32)
        {
            for x in ((min.x + half).floor().max(0.) as u32)
                ..=((max.x + half)
                    .floor()
                    .min(scene.terrain.size.saturating_sub(1) as f32) as u32)
            {
                if scene.terrain.is_hole(x, z) {
                    continue;
                }
                for triangle in crate::terrain::cell_triangles(&scene.terrain, x, z) {
                    if triangle_intersects_box(triangle, min, max) {
                        return true;
                    }
                }
            }
        }
        false
    }
    pub fn build(scene: &Scene) -> Self {
        let mut out = Self::default();
        for entity in &scene.entities {
            if !scene.enabled_in_hierarchy(entity.id) {
                continue;
            }
            let matrix = scene.world_matrix(entity.id);
            if let Some(mesh) = &entity.surface_mesh {
                for (index, triangle) in mesh.triangles.iter().enumerate() {
                    let Some(points) = triangle
                        .iter()
                        .map(|i| {
                            mesh.vertices
                                .get(*i as usize)
                                .map(|p| matrix.transform_point3(*p))
                        })
                        .collect::<Option<Vec<_>>>()
                    else {
                        continue;
                    };
                    let points = [points[0], points[1], points[2]];
                    let normal = (points[1] - points[0])
                        .cross(points[2] - points[0])
                        .normalize_or_zero();
                    let min = points[0].min(points[1]).min(points[2]);
                    let max = points[0].max(points[1]).max(points[2]);
                    let id = out.triangles.len();
                    out.triangles.push(Triangle {
                        surface: SurfaceRef::Mesh(entity.id),
                        index: index as u32,
                        points,
                        normal,
                        interior: mesh.interior,
                        plantable: mesh.plantable,
                    });
                    for z in sector(min.z)..=sector(max.z) {
                        for x in sector(min.x)..=sector(max.x) {
                            out.sectors.entry((x, z)).or_default().push(id);
                        }
                    }
                }
            } else if (entity.collider.as_ref().is_some_and(|c| !c.sensor) || entity.mesh.is_some())
                && entity.body == crate::scene::BodyKind::Fixed
            {
                let half = entity.collider_dimensions() / entity.transform.scale.abs() * 0.5;
                let mut min = Vec3::splat(f32::INFINITY);
                let mut max = Vec3::splat(f32::NEG_INFINITY);
                for x in [-1., 1.] {
                    for y in [-1., 1.] {
                        for z in [-1., 1.] {
                            let p = matrix.transform_point3(half * Vec3::new(x, y, z));
                            min = min.min(p);
                            max = max.max(p);
                        }
                    }
                }
                out.obstacles.push((entity.id, min, max));
            }
        }
        out
    }
    pub fn raycast(
        &self,
        scene: &Scene,
        origin: Vec3,
        direction: Vec3,
        distance: f32,
        target: Option<&SurfaceRef>,
    ) -> Option<SurfaceHit> {
        if !origin.is_finite()
            || !direction.is_finite()
            || !distance.is_finite()
            || distance <= 0.
            || direction.length_squared() < 1e-8
        {
            return None;
        }
        let direction = direction.normalize_or_zero();
        let mut best = None;
        let mut limit = distance;
        if target.is_none_or(|s| *s == SurfaceRef::Terrain) {
            // Traverse every crossed heightfield cell, including grazing corner rays.
            for (x, z) in terrain_ray_cells(origin, direction, distance, scene.terrain.size) {
                if scene.terrain.is_hole(x, z) {
                    continue;
                }
                for (triangle, points) in crate::terrain::cell_triangles(&scene.terrain, x, z)
                    .into_iter()
                    .enumerate()
                {
                    if let Some((d, normal)) = ray_triangle(origin, direction, points)
                        && d < limit
                    {
                        limit = d;
                        best = Some(SurfaceHit {
                            surface: SurfaceRef::Terrain,
                            triangle: (z as u32 * scene.terrain.size + x as u32) * 2
                                + triangle as u32,
                            position: origin + direction * d,
                            normal,
                            distance: d,
                            interior: self.interior_at(origin + direction * d),
                            plantable: true,
                        });
                    }
                }
            }
        }
        // Brush rays are infrequent; placement rays use the sector-local path below.
        for tri in &self.triangles {
            if target.is_some_and(|s| *s != tri.surface) {
                continue;
            }
            if let Some((d, _)) = ray_triangle(origin, direction, tri.points)
                && d < limit
            {
                limit = d;
                best = Some(SurfaceHit {
                    surface: tri.surface.clone(),
                    triangle: tri.index,
                    position: origin + direction * d,
                    normal: tri.normal,
                    distance: d,
                    interior: tri.interior,
                    plantable: tri.plantable,
                });
            }
        }
        for (_, min, max) in &self.obstacles {
            let inv = direction.recip();
            let a = (*min - origin) * inv;
            let b = (*max - origin) * inv;
            let near = a.min(b).max_element().max(0.);
            let far = a.max(b).min_element();
            if far >= near && near < limit {
                return None;
            }
        }
        best
    }
    pub fn support(
        &self,
        scene: &Scene,
        surface: &SurfaceRef,
        point: Vec3,
        tolerance: f32,
    ) -> Option<SurfaceHit> {
        if *surface == SurfaceRef::Terrain {
            let height = scene.terrain.surface_height(point.x, point.z)?;
            if (height - point.y).abs() > tolerance {
                return None;
            }
            let half = scene.terrain.size as f32 * 0.5;
            let x = (point.x + half).floor() as u32;
            let z = (point.z + half).floor() as u32;
            let origin = Vec3::new(point.x, height + 0.1, point.z);
            return crate::terrain::cell_triangles(&scene.terrain, x, z)
                .into_iter()
                .enumerate()
                .find_map(|(i, tri)| {
                    ray_triangle(origin, -Vec3::Y, tri).map(|(d, n)| SurfaceHit {
                        surface: surface.clone(),
                        triangle: (z * scene.terrain.size + x) * 2 + i as u32,
                        position: origin - Vec3::Y * d,
                        normal: n,
                        distance: d,
                        interior: self.interior_at(Vec3::new(point.x, height, point.z)),
                        plantable: true,
                    })
                });
        }
        let origin = point + Vec3::Y * tolerance;
        self.sectors
            .get(&(sector(point.x), sector(point.z)))?
            .iter()
            .filter_map(|i| {
                let tri = &self.triangles[*i];
                if tri.surface != *surface {
                    return None;
                }
                let (d, _) = ray_triangle(origin, -Vec3::Y, tri.points)?;
                (d <= tolerance * 2.).then(|| SurfaceHit {
                    surface: surface.clone(),
                    triangle: tri.index,
                    position: origin - Vec3::Y * d,
                    normal: tri.normal,
                    distance: d,
                    interior: tri.interior,
                    plantable: tri.plantable,
                })
            })
            .min_by(|a, b| {
                (a.position.y - point.y)
                    .abs()
                    .total_cmp(&(b.position.y - point.y).abs())
            })
    }
    pub fn obstructed(&self, base: Vec3, radius: f32, height: f32) -> bool {
        let min = base + Vec3::new(-radius, 0.12, -radius);
        let max = base + Vec3::new(radius, height, radius);
        if self
            .obstacles
            .iter()
            .any(|(_, a, b)| a.cmple(max).all() && b.cmpge(min).all())
        {
            return true;
        }
        let mut visited = std::collections::BTreeSet::new();
        for z in sector(min.z)..=sector(max.z) {
            for x in sector(min.x)..=sector(max.x) {
                for id in self.sectors.get(&(x, z)).into_iter().flatten() {
                    if !visited.insert(*id) {
                        continue;
                    }
                    let tri = &self.triangles[*id];
                    // Clip to the actual plant envelope, rather than a cave's bounding box.
                    let mut poly = tri.points.to_vec();
                    for (axis, value, greater) in [
                        (0, min.x, true),
                        (0, max.x, false),
                        (1, min.y, true),
                        (1, max.y, false),
                        (2, min.z, true),
                        (2, max.z, false),
                    ] {
                        let input = std::mem::take(&mut poly);
                        if input.is_empty() {
                            break;
                        }
                        for i in 0..input.len() {
                            let a = input[i];
                            let b = input[(i + 1) % input.len()];
                            let inside_a = if greater {
                                a[axis] >= value
                            } else {
                                a[axis] <= value
                            };
                            let inside_b = if greater {
                                b[axis] >= value
                            } else {
                                b[axis] <= value
                            };
                            if inside_a {
                                poly.push(a);
                            }
                            if inside_a != inside_b {
                                poly.push(a + (b - a) * ((value - a[axis]) / (b[axis] - a[axis])));
                            }
                        }
                    }
                    if !poly.is_empty() {
                        return true;
                    }
                }
            }
        }
        false
    }
}
pub fn xz(v: Vec3) -> Vec2 {
    Vec2::new(v.x, v.z)
}
fn triangle_intersects_box(triangle: [Vec3; 3], min: Vec3, max: Vec3) -> bool {
    let mut polygon = triangle.to_vec();
    for (axis, value, greater) in [
        (0, min.x, true),
        (0, max.x, false),
        (1, min.y, true),
        (1, max.y, false),
        (2, min.z, true),
        (2, max.z, false),
    ] {
        let input = std::mem::take(&mut polygon);
        if input.is_empty() {
            return false;
        }
        for i in 0..input.len() {
            let a = input[i];
            let b = input[(i + 1) % input.len()];
            let inside = |p: Vec3| {
                if greater {
                    p[axis] >= value
                } else {
                    p[axis] <= value
                }
            };
            if inside(a) {
                polygon.push(a);
            }
            if inside(a) != inside(b) {
                polygon.push(a + (b - a) * ((value - a[axis]) / (b[axis] - a[axis])));
            }
        }
    }
    !polygon.is_empty()
}

fn terrain_ray_cells(origin: Vec3, direction: Vec3, distance: f32, size: u32) -> Vec<(u32, u32)> {
    let half = size as f32 * 0.5;
    let start = xz(origin) + Vec2::splat(half);
    let ray = xz(direction);
    let mut enter = 0.0_f32;
    let mut leave = distance;
    for axis in 0..2 {
        if ray[axis].abs() < 1e-8 {
            if start[axis] < 0. || start[axis] >= size as f32 {
                return vec![];
            }
        } else {
            let a = -start[axis] / ray[axis];
            let b = (size as f32 - start[axis]) / ray[axis];
            enter = enter.max(a.min(b));
            leave = leave.min(a.max(b));
        }
    }
    if enter > leave || !enter.is_finite() {
        return vec![];
    }
    let point = (start + ray * enter).clamp(Vec2::ZERO, Vec2::splat(size as f32 - 0.00001));
    let mut cell = point.floor().as_ivec2();
    let step = ray.signum().as_ivec2();
    let mut next = Vec2::splat(f32::INFINITY);
    let mut increment = Vec2::splat(f32::INFINITY);
    for axis in 0..2 {
        if ray[axis].abs() >= 1e-8 {
            let edge = cell[axis] as f32 + if step[axis] > 0 { 1. } else { 0. };
            next[axis] = (edge - start[axis]) / ray[axis];
            increment[axis] = ray[axis].abs().recip();
        }
    }
    let mut out = Vec::new();
    loop {
        if cell.min_element() < 0 || cell.max_element() >= size as i32 {
            break;
        }
        out.push((cell.x as u32, cell.y as u32));
        let axis = usize::from(next.y < next.x);
        if next[axis] > leave || !next[axis].is_finite() {
            break;
        }
        cell[axis] += step[axis];
        next[axis] += increment[axis];
    }
    out
}
