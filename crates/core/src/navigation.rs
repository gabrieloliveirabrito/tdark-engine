//! Polygon navigation over clipped terrain triangles, with tiled rebaking and portal routing.
use crate::{
    scene::{BodyKind, EntityId, Scene},
    terrain::{BakeDelta, TILE_CELLS, TerrainBake, TileId, cell_triangles},
};
use geo::{BooleanOps, Coord, LineString, MultiPolygon, Polygon};
use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BinaryHeap, HashMap, HashSet},
    hash::{Hash, Hasher},
    sync::Arc,
};
const EPS: f32 = 0.0001;
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct NavigationSettings {
    pub radius: f32,
    pub height: f32,
    pub max_slope_degrees: f32,
    pub max_step: f32,
}
impl Default for NavigationSettings {
    fn default() -> Self {
        Self {
            radius: 0.35,
            height: 1.8,
            max_slope_degrees: 45.,
            max_step: 0.35,
        }
    }
}
impl NavigationSettings {
    pub fn for_scene(scene: &Scene) -> Self {
        let mut out = Self::default();
        let mut found = false;
        for e in &scene.entities {
            // Agent capabilities are authoring data. Death, pooling and respawn
            // must not shrink/grow the global clearance and rebake every tile.
            if e.navigation.is_none() || e.living.is_none() {
                continue;
            }
            let (scale, _, _) = scene.world_matrix(e.id).to_scale_rotation_translation();
            let d = e.collider_dimensions() / e.transform.scale * scale.abs();
            if !found {
                out.radius = 0.;
                out.height = 0.;
                out.max_slope_degrees = 89.9;
                out.max_step = f32::INFINITY;
                found = true;
            }
            out.radius = out.radius.max(d.x.max(d.z) * 0.5 + 0.025);
            out.height = out.height.max(d.max_element());
            if let Some(c) = &e.character_controller {
                out.max_slope_degrees = out.max_slope_degrees.min(c.slope_degrees);
                out.max_step = out.max_step.min(c.step_height);
            } else {
                out.max_slope_degrees = out.max_slope_degrees.min(45.);
                out.max_step = out.max_step.min(0.35);
            }
        }
        out
    }
}
#[derive(Clone, Debug)]
pub struct NavPolygon {
    pub vertices: [Vec3; 3],
    pub center: Vec3,
}
#[derive(Clone, Debug)]
pub struct NavTile {
    pub id: TileId,
    pub fingerprint: u64,
    pub generation: u64,
    pub polygons: Vec<NavPolygon>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NavPath {
    pub points: Vec<Vec3>,
    pub revision: u64,
    pub goal: Vec3,
    pub goal_clamped: bool,
    pub next: usize,
}
impl NavPath {
    pub fn next_point(&mut self, position: Vec3) -> Option<Vec3> {
        while self.next + 1 < self.points.len()
            && xz(self.points[self.next] - position).length() < 0.3
        {
            self.next += 1;
        }
        self.points.get(self.next).copied()
    }
}
#[derive(Clone, Copy, Debug)]
struct Link {
    to: usize,
    portal: [Vec3; 2],
}
#[derive(Clone, Copy, Debug)]
struct Obstacle {
    min: Vec3,
    max: Vec3,
}
impl Obstacle {
    fn intersects(&self, min: Vec2, max: Vec2) -> bool {
        xz(self.min).cmple(max).all() && xz(self.max).cmpge(min).all()
    }
}
#[derive(Clone, Debug)]
pub struct NavMesh {
    pub tiles: BTreeMap<TileId, Arc<NavTile>>,
    pub settings: NavigationSettings,
    pub revision: u64,
    pub last_rebuilt: Vec<TileId>,
    pub warnings: Vec<String>,
    polygons: Vec<NavPolygon>,
    links: Vec<Vec<Link>>,
    spatial: HashMap<TileId, Vec<usize>>,
    size: u32,
    generation: u64,
    auto_settings: bool,
}
impl NavMesh {
    pub fn build(scene: &Scene) -> Self {
        let mut mesh = Self::with_settings(scene, NavigationSettings::for_scene(scene));
        mesh.auto_settings = true;
        mesh
    }
    pub fn with_settings(scene: &Scene, settings: NavigationSettings) -> Self {
        let mut nav = Self {
            tiles: BTreeMap::new(),
            settings,
            revision: 0,
            last_rebuilt: vec![],
            warnings: vec![],
            polygons: vec![],
            links: vec![],
            spatial: HashMap::new(),
            size: 0,
            generation: 0,
            auto_settings: false,
        };
        nav.update(scene, &TerrainBake::build(&scene.terrain));
        nav
    }
    pub fn polygon_count(&self) -> usize {
        self.polygons.len()
    }
    pub fn polygons(&self) -> impl Iterator<Item = &NavPolygon> {
        self.polygons.iter()
    }
    pub fn update(&mut self, scene: &Scene, terrain: &TerrainBake) -> BakeDelta {
        if self.auto_settings {
            let next = NavigationSettings::for_scene(scene);
            // Decomposing a rotated transform introduces sub-millimetre noise.
            // Hashing those bits rebakes every tile while an agent merely turns.
            let previous = [
                self.settings.radius,
                self.settings.height,
                self.settings.max_slope_degrees,
                self.settings.max_step,
            ];
            let candidate = [
                next.radius,
                next.height,
                next.max_slope_degrees,
                next.max_step,
            ];
            if previous
                .into_iter()
                .zip(candidate)
                .any(|(a, b)| a != b && (a - b).abs() > EPS)
            {
                self.settings = next;
            }
        }
        let obstacles = obstacles(scene, self.settings);
        let mut delta = BakeDelta::default();
        self.size = scene.terrain.size;
        delta.removed = self
            .tiles
            .keys()
            .filter(|id| !terrain.tiles.contains_key(id))
            .copied()
            .collect();
        for id in &delta.removed {
            self.tiles.remove(id);
        }
        for (&id, tile) in &terrain.tiles {
            let half = scene.terrain.size as f32 * 0.5;
            let lo = Vec2::new(tile.cells[0] as f32 - half, tile.cells[1] as f32 - half);
            let hi = Vec2::new(tile.cells[2] as f32 - half, tile.cells[3] as f32 - half);
            let local = obstacles
                .iter()
                .copied()
                .filter(|o| {
                    o.intersects(
                        lo - Vec2::splat(self.settings.radius + 1.),
                        hi + Vec2::splat(self.settings.radius + 1.),
                    )
                })
                .collect::<Vec<_>>();
            let fingerprint = nav_fingerprint(scene, tile.cells, &local, self.settings);
            if self
                .tiles
                .get(&id)
                .is_some_and(|t| t.fingerprint == fingerprint)
            {
                continue;
            }
            self.generation += 1;
            delta.rebuilt.push(id);
            let (polygons, warnings) = bake_tile(scene, tile.cells, &local, self.settings);
            for warning in warnings {
                if !self.warnings.contains(&warning) {
                    self.warnings.push(warning);
                }
            }
            self.tiles.insert(
                id,
                Arc::new(NavTile {
                    id,
                    fingerprint,
                    generation: self.generation,
                    polygons,
                }),
            );
        }
        if !delta.is_empty() {
            self.last_rebuilt = delta.rebuilt.clone();
            self.revision += 1;
            self.relink();
        }
        delta
    }
    fn relink(&mut self) {
        self.polygons.clear();
        self.spatial.clear();
        for (&id, tile) in &self.tiles {
            let first = self.polygons.len();
            self.polygons.extend(tile.polygons.iter().cloned());
            self.spatial
                .insert(id, (first..self.polygons.len()).collect());
        }
        self.links = vec![vec![]; self.polygons.len()];
        let mut edges: Vec<(usize, [Vec3; 2])> = vec![];
        let mut buckets: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
        let mut checked = HashSet::new();
        for (poly_id, poly) in self.polygons.iter().enumerate() {
            for i in 0..3 {
                let edge = [poly.vertices[i], poly.vertices[(i + 1) % 3]];
                let id = edges.len();
                let min = xz(edge[0]).min(xz(edge[1])) - Vec2::splat(EPS);
                let max = xz(edge[0]).max(xz(edge[1])) + Vec2::splat(EPS);
                for z in min.y.floor() as i32..=max.y.floor() as i32 {
                    for x in min.x.floor() as i32..=max.x.floor() as i32 {
                        let bucket = buckets.entry((x, z)).or_default();
                        for &other in bucket.iter() {
                            if !checked.insert((other, id)) {
                                continue;
                            }
                            let (other_poly, other_edge) = edges[other];
                            if other_poly == poly_id {
                                continue;
                            }
                            if let Some(portal) = shared_portal(edge, other_edge) {
                                self.links[poly_id].push(Link {
                                    to: other_poly,
                                    portal,
                                });
                                self.links[other_poly].push(Link {
                                    to: poly_id,
                                    portal,
                                });
                            }
                        }
                        bucket.push(id);
                    }
                }
                edges.push((poly_id, edge));
            }
        }
        for links in &mut self.links {
            links.sort_by_key(|l| l.to);
            links.dedup_by_key(|l| l.to);
        }
    }
    pub fn project(&self, point: Vec3, max_distance: f32) -> Option<(usize, Vec3)> {
        if !point.is_finite() || !max_distance.is_finite() || max_distance < 0. {
            return None;
        }
        let mut best = None;
        let mut distance = max_distance * max_distance;
        for (i, poly) in self.polygons.iter().enumerate() {
            let projected = closest_on_triangle(point, poly.vertices);
            let d = point.distance_squared(projected);
            if d <= distance {
                best = Some((i, projected));
                distance = d;
            }
        }
        best
    }
    pub fn path(&self, start: Vec3, goal: Vec3) -> Option<NavPath> {
        let (from, start) = self.project(start, 3.)?;
        let (to, end) = self.project(goal, 3.)?;
        let mut raw = vec![start];
        if from != to {
            let mut scores = vec![f32::INFINITY; self.polygons.len()];
            scores[from] = 0.;
            let mut previous: HashMap<usize, (usize, [Vec3; 2])> = HashMap::new();
            let heuristic =
                |id: usize| xz(self.polygons[id].center - self.polygons[to].center).length();
            let mut open = BinaryHeap::from([(std::cmp::Reverse(heuristic(from).to_bits()), from)]);
            let mut closed = HashSet::new();
            while let Some((_, id)) = open.pop() {
                if !closed.insert(id) {
                    continue;
                }
                if id == to {
                    break;
                }
                for link in &self.links[id] {
                    let cost = scores[id]
                        + self.polygons[id]
                            .center
                            .distance(self.polygons[link.to].center);
                    if cost < scores[link.to] {
                        scores[link.to] = cost;
                        previous.insert(link.to, (id, link.portal));
                        open.push((
                            std::cmp::Reverse((cost + heuristic(link.to)).to_bits()),
                            link.to,
                        ));
                    }
                }
            }
            if !closed.contains(&to) {
                return None;
            }
            let mut portals = vec![];
            let mut current = to;
            while current != from {
                let (parent, portal) = *previous.get(&current)?;
                portals.push((portal[0] + portal[1]) * 0.5);
                current = parent;
            }
            portals.reverse();
            raw.extend(portals);
        }
        raw.push(end);
        let mut points = vec![start];
        let mut current = 0;
        while current + 1 < raw.len() {
            let mut next = raw.len() - 1;
            while next > current + 1 && !self.segment_walkable(raw[current], raw[next]) {
                next -= 1;
            }
            points.push(raw[next]);
            current = next;
        }
        points.dedup_by(|a, b| a.distance_squared(*b) < EPS * EPS);
        let mut surface = vec![];
        for pair in points.windows(2) {
            let mut samples = vec![(0., pair[0]), (1., pair[1])];
            for polygon in &self.polygons {
                if let Some((lo, hi)) = clip_segment(xz(pair[0]), xz(pair[1]), polygon.vertices) {
                    for t in [lo, hi] {
                        if (0. ..=1.).contains(&t) {
                            let at = pair[0].lerp(pair[1], t);
                            samples.push((t, closest_on_triangle(at, polygon.vertices)));
                        }
                    }
                }
            }
            samples.sort_by(|a, b| a.0.total_cmp(&b.0));
            samples.dedup_by(|a, b| (a.0 - b.0).abs() < EPS);
            for (_, point) in samples {
                if surface
                    .last()
                    .is_some_and(|last: &Vec3| last.distance_squared(point) < EPS * EPS)
                {
                    continue;
                }
                while surface.len() > 1 {
                    let a = surface[surface.len() - 2];
                    let b = surface[surface.len() - 1];
                    let ab = (b - a).normalize_or_zero();
                    let bc = (point - b).normalize_or_zero();
                    if ab.dot(bc) > 0.999999 {
                        surface.pop();
                    } else {
                        break;
                    }
                }
                surface.push(point);
            }
        }
        if !surface.is_empty() {
            points = surface;
        }
        let next = usize::from(points.len() > 1);
        Some(NavPath {
            points,
            revision: self.revision,
            goal,
            goal_clamped: xz(goal - end).length() > 0.01,
            next,
        })
    }
    /// Union of exact segment intervals inside the convex polygons, not sampled occupancy.
    pub fn segment_walkable(&self, a: Vec3, b: Vec3) -> bool {
        if !a.is_finite() || !b.is_finite() {
            return false;
        }
        let half = self.size as f32 * 0.5;
        let min = xz(a).min(xz(b)) + Vec2::splat(half - EPS);
        let max = xz(a).max(xz(b)) + Vec2::splat(half + EPS);
        let low = (min / TILE_CELLS as f32).floor().as_ivec2();
        let high = (max / TILE_CELLS as f32).floor().as_ivec2();
        let mut spans = vec![];
        for z in low.y.max(0)..=high.y {
            for x in low.x.max(0)..=high.x {
                if let Some(indices) = self.spatial.get(&TileId {
                    x: x as u32,
                    z: z as u32,
                }) {
                    for &i in indices {
                        if let Some(span) = clip_segment(xz(a), xz(b), self.polygons[i].vertices) {
                            spans.push(span);
                        }
                    }
                }
            }
        }
        spans.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut reach = 0.;
        for (lo, hi) in spans {
            if lo > reach + EPS {
                return false;
            }
            reach = reach.max(hi);
            if reach >= 1. - EPS {
                return true;
            }
        }
        false
    }
    pub fn avoid(&self, scene: &Scene, id: EntityId, desired: Vec3) -> Vec3 {
        let Some(entity) = scene.entity(id) else {
            return Vec3::ZERO;
        };
        let position = scene.world_position(id);
        let speed = desired.length();
        if speed < 0.001 {
            return Vec3::ZERO;
        }
        let radius = entity.collider_dimensions().x * 0.5;
        let mut best = Vec3::ZERO;
        let mut best_score = f32::INFINITY;
        for angle in [0_f32, 20., -20., 40., -40., 70., -70., 110., -110., 180.] {
            for factor in [1., 0.5, 0.] {
                let velocity = glam::Quat::from_rotation_y(angle.to_radians()) * desired * factor;
                if !self.segment_walkable(position, position + velocity * 0.4) {
                    continue;
                }
                let mut score = (velocity - desired).length_squared() / speed.max(0.01);
                for other in &scene.entities {
                    if other.id == id || !other.enabled || other.living.is_none() {
                        continue;
                    }
                    let rel = xz(scene.world_position(other.id) - position);
                    if rel.length() > 4. {
                        continue;
                    }
                    let rel_v = xz(other.velocity - velocity);
                    let t = (-rel.dot(rel_v) / rel_v.length_squared().max(0.001)).clamp(0., 0.8);
                    let clearance = radius + other.collider_dimensions().x * 0.5 + 0.1;
                    score += (clearance - (rel + rel_v * t).length()).max(0.) * 30.;
                }
                if score < best_score {
                    best_score = score;
                    best = velocity;
                }
            }
        }
        best
    }
}
fn xz(v: Vec3) -> Vec2 {
    Vec2::new(v.x, v.z)
}
fn rectangle(min: Vec2, max: Vec2) -> Polygon<f64> {
    Polygon::new(
        LineString::from(vec![
            (min.x as f64, min.y as f64),
            (max.x as f64, min.y as f64),
            (max.x as f64, max.y as f64),
            (min.x as f64, max.y as f64),
            (min.x as f64, min.y as f64),
        ]),
        vec![],
    )
}
fn obstacles(scene: &Scene, settings: NavigationSettings) -> Vec<Obstacle> {
    let mut out = vec![];
    for e in &scene.entities {
        if !e.enabled
            || scene.is_intact_fragment(e.id)
            || e.living.is_some()
            || !e.navigation_obstacle && e.body != BodyKind::Fixed
            || e.collider.as_ref().is_none_or(|c| c.sensor)
        {
            continue;
        }
        let matrix = scene.world_matrix(e.id);
        let half = e.collider_dimensions() / e.transform.scale * 0.5;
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
        min.x -= settings.radius;
        min.z -= settings.radius;
        max.x += settings.radius;
        max.z += settings.radius;
        out.push(Obstacle { min, max });
    }
    out
}
fn nav_fingerprint(
    scene: &Scene,
    cells: [u32; 4],
    obstacles: &[Obstacle],
    settings: NavigationSettings,
) -> u64 {
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    cells.hash(&mut hash);
    scene.terrain.size.hash(&mut hash);
    for v in [
        settings.radius,
        settings.height,
        settings.max_slope_degrees,
        settings.max_step,
    ] {
        v.to_bits().hash(&mut hash);
    }
    let pad = settings.radius.ceil() as u32 + 1;
    for z in cells[1].saturating_sub(pad)..=cells[3].saturating_add(pad).min(scene.terrain.size) {
        for x in cells[0].saturating_sub(pad)..=cells[2].saturating_add(pad).min(scene.terrain.size)
        {
            scene
                .terrain
                .is_hole(
                    x.min(scene.terrain.size.saturating_sub(1)),
                    z.min(scene.terrain.size.saturating_sub(1)),
                )
                .hash(&mut hash);
            scene.terrain.heights[(z * (scene.terrain.size + 1) + x) as usize]
                .to_bits()
                .hash(&mut hash);
        }
    }
    for o in obstacles {
        for v in o.min.to_array().into_iter().chain(o.max.to_array()) {
            v.to_bits().hash(&mut hash);
        }
    }
    hash.finish()
}
fn bake_tile(
    scene: &Scene,
    cells: [u32; 4],
    obstacles: &[Obstacle],
    settings: NavigationSettings,
) -> (Vec<NavPolygon>, Vec<String>) {
    let mut out = vec![];
    let mut warnings = vec![];
    let half = scene.terrain.size as f32 * 0.5;
    if !settings.radius.is_finite()
        || settings.radius < 0.
        || settings.radius >= half
        || !settings.height.is_finite()
        || settings.height <= 0.
        || !settings.max_slope_degrees.is_finite()
        || !(0. ..90.).contains(&settings.max_slope_degrees)
        || !settings.max_step.is_finite()
        || settings.max_step < 0.
    {
        return (out,vec!["Navmesh sem área válida: dimensões ou limites do agente incompatíveis com o terreno".into()]);
    }
    let bounds = rectangle(
        Vec2::splat(-half + settings.radius),
        Vec2::splat(half - settings.radius),
    );
    let cosine = settings.max_slope_degrees.to_radians().cos();
    let pad = settings.radius.ceil() as u32 + 1;
    let mut hazards = vec![];
    for z in cells[1].saturating_sub(pad)..cells[3].saturating_add(pad).min(scene.terrain.size) {
        for x in cells[0].saturating_sub(pad)..cells[2].saturating_add(pad).min(scene.terrain.size)
        {
            if scene.terrain.is_hole(x, z) {
                hazards.push(rectangle(
                    Vec2::new(
                        x as f32 - half - settings.radius,
                        z as f32 - half - settings.radius,
                    ),
                    Vec2::new(
                        x as f32 - half + 1. + settings.radius,
                        z as f32 - half + 1. + settings.radius,
                    ),
                ));
                continue;
            }
            for tri in cell_triangles(&scene.terrain, x, z) {
                if (tri[1] - tri[0])
                    .cross(tri[2] - tri[0])
                    .normalize_or_zero()
                    .y
                    < cosine
                {
                    let min = tri
                        .iter()
                        .fold(Vec2::splat(f32::INFINITY), |m, p| m.min(xz(*p)))
                        - Vec2::splat(settings.radius);
                    let max = tri
                        .iter()
                        .fold(Vec2::splat(f32::NEG_INFINITY), |m, p| m.max(xz(*p)))
                        + Vec2::splat(settings.radius);
                    hazards.push(rectangle(min, max));
                }
            }
        }
    }
    for z in cells[1]..cells[3] {
        for x in cells[0]..cells[2] {
            if scene.terrain.is_hole(x, z) {
                continue;
            }
            for tri in cell_triangles(&scene.terrain, x, z) {
                let normal = (tri[1] - tri[0]).cross(tri[2] - tri[0]).normalize_or_zero();
                if normal.y < cosine {
                    continue;
                }
                let ring = tri
                    .iter()
                    .chain(std::iter::once(&tri[0]))
                    .map(|p| Coord {
                        x: p.x as f64,
                        y: p.z as f64,
                    })
                    .collect::<Vec<_>>();
                let mut clipped = Polygon::new(LineString::new(ring), vec![]).intersection(&bounds);
                let min = tri
                    .iter()
                    .fold(Vec3::splat(f32::INFINITY), |m, p| m.min(*p));
                let max = tri
                    .iter()
                    .fold(Vec3::splat(f32::NEG_INFINITY), |m, p| m.max(*p));
                for o in obstacles {
                    if o.max.y <= min.y + settings.max_step
                        || o.min.y >= max.y + settings.height
                        || !o.intersects(xz(min), xz(max))
                    {
                        continue;
                    }
                    clipped = clipped.difference(&rectangle(xz(o.min), xz(o.max)));
                }
                for h in &hazards {
                    clipped = clipped.difference(h);
                    if clipped.0.is_empty() {
                        break;
                    }
                }
                triangulate(clipped, tri, normal, &mut out, &mut warnings);
            }
        }
    }
    (out, warnings)
}
fn triangulate(
    polygons: MultiPolygon<f64>,
    source: [Vec3; 3],
    normal: Vec3,
    out: &mut Vec<NavPolygon>,
    warnings: &mut Vec<String>,
) {
    for polygon in polygons.0 {
        let mut coordinates = vec![];
        let mut holes = vec![];
        for (i, ring) in std::iter::once(polygon.exterior())
            .chain(polygon.interiors())
            .enumerate()
        {
            if i > 0 {
                holes.push(coordinates.len() / 2);
            }
            for p in ring.0.iter().take(ring.0.len().saturating_sub(1)) {
                coordinates.extend([p.x, p.y]);
            }
        }
        let indices = match earcutr::earcut(&coordinates, &holes, 2) {
            Ok(i) => i,
            Err(e) => {
                warnings.push(format!("Falha ao triangular navmesh: {e:?}"));
                continue;
            }
        };
        let points = coordinates
            .as_chunks::<2>()
            .0
            .iter()
            .map(|p| {
                let (x, z) = (p[0] as f32, p[1] as f32);
                Vec3::new(
                    x,
                    source[0].y
                        - (normal.x * (x - source[0].x) + normal.z * (z - source[0].z)) / normal.y,
                    z,
                )
            })
            .collect::<Vec<_>>();
        for i in indices.as_chunks::<3>().0 {
            let mut vertices = [points[i[0]], points[i[1]], points[i[2]]];
            let n = (vertices[1] - vertices[0]).cross(vertices[2] - vertices[0]);
            if n.length_squared() < EPS * EPS {
                continue;
            }
            if n.y < 0. {
                vertices.swap(1, 2);
            }
            out.push(NavPolygon {
                vertices,
                center: (vertices[0] + vertices[1] + vertices[2]) / 3.,
            });
        }
    }
}
fn shared_portal(a: [Vec3; 2], b: [Vec3; 2]) -> Option<[Vec3; 2]> {
    let start = xz(a[0]);
    let d = xz(a[1] - a[0]);
    let length = d.length();
    if length < EPS {
        return None;
    }
    let direction = d / length;
    if direction.perp_dot(xz(b[0]) - start).abs() > EPS
        || direction.perp_dot(xz(b[1]) - start).abs() > EPS
    {
        return None;
    }
    let bt = [
        (xz(b[0]) - start).dot(direction),
        (xz(b[1]) - start).dot(direction),
    ];
    let lo = bt[0].min(bt[1]).max(0.);
    let hi = bt[0].max(bt[1]).min(length);
    if hi - lo < EPS {
        return None;
    }
    let p = a[0].lerp(a[1], lo / length);
    let q = a[0].lerp(a[1], hi / length);
    for point in [p, q] {
        let delta = xz(b[1] - b[0]);
        let t = xz(point - b[0]).dot(delta) / delta.length_squared().max(EPS);
        if (b[0].lerp(b[1], t).y - point.y).abs() > 0.02 {
            return None;
        }
    }
    Some([p, q])
}
fn clip_segment(a: Vec2, b: Vec2, tri: [Vec3; 3]) -> Option<(f32, f32)> {
    let sign = (xz(tri[1]) - xz(tri[0]))
        .perp_dot(xz(tri[2]) - xz(tri[0]))
        .signum();
    let (mut enter, mut leave) = (0_f32, 1_f32);
    for i in 0..3 {
        let p = xz(tri[i]);
        let edge = xz(tri[(i + 1) % 3]) - p;
        let first = sign * edge.perp_dot(a - p);
        let delta = sign * edge.perp_dot(b - a);
        if delta.abs() < EPS {
            if first < -EPS {
                return None;
            }
        } else {
            let t = -first / delta;
            if delta > 0. {
                enter = enter.max(t);
            } else {
                leave = leave.min(t);
            }
            if enter > leave + EPS {
                return None;
            }
        }
    }
    Some((enter.max(0.), leave.min(1.)))
}
fn closest_on_triangle(p: Vec3, tri: [Vec3; 3]) -> Vec3 {
    let point = xz(p);
    if clip_segment(point, point, tri).is_some() {
        let n = (tri[1] - tri[0]).cross(tri[2] - tri[0]);
        return Vec3::new(
            p.x,
            tri[0].y - (n.x * (p.x - tri[0].x) + n.z * (p.z - tri[0].z)) / n.y,
            p.z,
        );
    }
    (0..3)
        .map(|i| {
            let a = tri[i];
            let b = tri[(i + 1) % 3];
            let d = xz(b - a);
            let t = (point - xz(a)).dot(d) / d.length_squared().max(EPS);
            a.lerp(b, t.clamp(0., 1.))
        })
        .min_by(|a, b| a.distance_squared(p).total_cmp(&b.distance_squared(p)))
        .unwrap()
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::{Primitive, SceneEntity};
    fn empty() -> Scene {
        let mut s = Scene::new(&Default::default());
        s.entities.clear();
        s
    }
    #[test]
    fn continuous_routes_respect_obstacle_clearance() {
        let mut s = empty();
        let mut e = SceneEntity::primitive(Primitive::Cube, Vec3::new(0., 1., 0.));
        e.transform.scale = Vec3::new(2., 2., 2.);
        s.entities.push(e);
        let n = NavMesh::build(&s);
        assert!(n.warnings.is_empty(), "{:?}", n.warnings);
        let p = n
            .path(Vec3::new(-4.3, 0., 0.13), Vec3::new(4.2, 0., 0.17))
            .unwrap();
        assert!(p.points.len() > 2);
        for pair in p.points.windows(2) {
            for i in 0..=100 {
                let v = pair[0].lerp(pair[1], i as f32 / 100.);
                assert!(
                    v.x.abs() >= 1.349 || v.z.abs() >= 1.349,
                    "route cuts clearance: {v}"
                );
            }
        }
        let direct = NavMesh::build(&empty())
            .path(Vec3::new(-4.3, 0., 0.13), Vec3::new(4.2, 0., 0.17))
            .unwrap();
        assert_eq!(direct.points.len(), 2);
        assert_eq!(direct.points[0].x, -4.3);
    }
    #[test]
    fn blocked_routes_and_local_obstacle_rebakes() {
        let mut s = empty();
        let mut e = SceneEntity::primitive(Primitive::Cube, Vec3::new(0., 2., 0.));
        e.transform.scale = Vec3::new(1., 4., 32.);
        s.entities.push(e);
        let mut n = NavMesh::build(&s);
        assert!(
            n.path(Vec3::new(-4., 0., 0.), Vec3::new(4., 0., 0.))
                .is_none()
        );
        s.entities[0].transform.scale.z = 4.;
        s.entities[0].transform.position = Vec3::new(5., 2., 5.);
        let terrain = TerrainBake::build(&s.terrain);
        n.update(&s, &terrain);
        assert!(
            n.path(Vec3::new(-4., 0., 0.), Vec3::new(4., 0., 0.))
                .is_some()
        );
        let stable = n.tiles[&TileId { x: 0, z: 0 }].clone();
        s.entities[0].transform.position.x += 0.3;
        let change = n.update(&s, &terrain);
        assert!(!change.rebuilt.is_empty());
        assert!(change.rebuilt.len() < 16);
        assert!(Arc::ptr_eq(&stable, &n.tiles[&TileId { x: 0, z: 0 }]));
    }
    #[test]
    fn slopes_and_connections_across_tiles() {
        let mut s = empty();
        for z in 0..=32 {
            for x in 0..=32 {
                s.terrain.heights[z * 33 + x] = x as f32 * 0.2;
            }
        }
        let n = NavMesh::build(&s);
        let path = n
            .path(Vec3::new(-14., 0.4, 0.), Vec3::new(14., 6., 0.))
            .unwrap();
        assert!(path.points.last().unwrap().y > 5.5);
        for z in 0..=32 {
            for x in 0..=32 {
                s.terrain.heights[z * 33 + x] = x as f32 * 2.;
            }
        }
        let n = NavMesh::build(&s);
        assert_eq!(n.polygon_count(), 0);
    }
}
