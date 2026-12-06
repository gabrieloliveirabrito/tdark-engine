//! Persistent recipes; renderer instances are derived, never scene entities.
use crate::{
    scene::Scene,
    surface::{SurfaceHit, SurfaceIndex, SurfaceRef},
};
use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VegetationSpecies {
    pub name: String,
    pub asset: String,
    pub mesh: usize,
    pub primitive: usize,
    pub material: usize,
    pub weight: f32,
    pub scale: [f32; 2],
    pub root_radius: f32,
    pub clearance_radius: f32,
    pub height: f32,
    pub support_tolerance: f32,
    pub edge_distance: f32,
    pub max_slope: f32,
    pub altitude: [f32; 2],
    pub allow_interior: bool,
    pub flexibility: f32,
    pub fade: [f32; 2],
}
impl Default for VegetationSpecies {
    fn default() -> Self {
        Self {
            name: "Grama".into(),
            asset: String::new(),
            mesh: 0,
            primitive: 0,
            material: 0,
            weight: 1.,
            scale: [0.8, 1.2],
            root_radius: 0.06,
            clearance_radius: 0.12,
            height: 0.45,
            support_tolerance: 0.15,
            edge_distance: 0.08,
            max_slope: 35.,
            altitude: [-2048., 2048.],
            allow_interior: false,
            flexibility: 1.,
            fade: [45., 60.],
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VegetationCell {
    pub x: i32,
    pub z: i32,
    pub reference_height: f32,
    pub density: f32,
    #[serde(default = "up")]
    pub reference_normal: Vec3,
    #[serde(default = "all_candidates", skip_serializing_if = "is_all_candidates")]
    pub allowed_candidates: u64,
}
fn is_all_candidates(mask: &u64) -> bool {
    *mask == u64::MAX
}
fn all_candidates() -> u64 {
    u64::MAX
}
fn up() -> Vec3 {
    Vec3::Y
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VegetationLayer {
    pub id: u64,
    pub name: String,
    pub enabled: bool,
    pub seed: u32,
    pub surface: SurfaceRef,
    pub species: Vec<VegetationSpecies>,
    pub cells: BTreeMap<String, VegetationCell>,
    pub soil_layers: Vec<usize>,
    pub surface_pose: glam::Mat4,
}
impl Default for VegetationLayer {
    fn default() -> Self {
        Self {
            id: 1,
            name: "Vegetação".into(),
            enabled: true,
            seed: 1337,
            surface: SurfaceRef::Terrain,
            species: vec![],
            cells: BTreeMap::new(),
            soil_layers: vec![],
            surface_pose: glam::Mat4::IDENTITY,
        }
    }
}
#[derive(Clone, Debug)]
pub struct VegetationInstance {
    pub layer: u64,
    pub species: usize,
    pub position: Vec3,
    pub normal: Vec3,
    pub scale: f32,
    pub yaw: f32,
    pub random: u32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Rejection {
    NoSurface,
    NotPlantable,
    Support,
    Edge,
    Slope,
    Altitude,
    Interior,
    Obstructed,
    Soil,
}
impl Rejection {
    pub fn label(self) -> &'static str {
        match self {
            Self::NoSurface => "Sem superfície",
            Self::NotPlantable => "Superfície não permite plantio",
            Self::Support => "Apoio insuficiente",
            Self::Edge => "Borda ou abertura próxima",
            Self::Slope => "Inclinação excessiva",
            Self::Altitude => "Altitude não permitida",
            Self::Interior => "Espécie externa em interior",
            Self::Obstructed => "Espaço obstruído",
            Self::Soil => "Camada de solo não permitida",
        }
    }
}
pub fn validate_placement(
    scene: &Scene,
    world: &SurfaceIndex,
    species: &VegetationSpecies,
    hit: &SurfaceHit,
    scale: f32,
) -> Result<(), Rejection> {
    if !hit.plantable {
        return Err(Rejection::NotPlantable);
    }
    if hit.normal.y < species.max_slope.to_radians().cos() {
        return Err(Rejection::Slope);
    }
    if !(species.altitude[0]..=species.altitude[1]).contains(&hit.position.y) {
        return Err(Rejection::Altitude);
    }
    if hit.interior && !species.allow_interior {
        return Err(Rejection::Interior);
    }
    let radius = species.root_radius * scale + species.edge_distance;
    // Exact footprint-versus-hole check, in addition to support probes.
    if hit.surface == SurfaceRef::Terrain {
        let half = scene.terrain.size as f32 * 0.5;
        for z in (hit.position.z + half - radius).floor() as i32
            ..=(hit.position.z + half + radius).floor() as i32
        {
            for x in (hit.position.x + half - radius).floor() as i32
                ..=(hit.position.x + half + radius).floor() as i32
            {
                if x < 0
                    || z < 0
                    || x >= scene.terrain.size as i32
                    || z >= scene.terrain.size as i32
                {
                    return Err(Rejection::Edge);
                }
                let a = Vec2::new(x as f32 - half, z as f32 - half);
                let nearest = crate::surface::xz(hit.position).clamp(a, a + Vec2::ONE);
                if scene.terrain.is_hole(x as u32, z as u32)
                    && nearest.distance(crate::surface::xz(hit.position)) <= radius
                {
                    return Err(Rejection::Edge);
                }
            }
        }
    }
    if hit.surface != SurfaceRef::Terrain
        && !world.footprint_supported(hit, radius, species.support_tolerance, species.max_slope)
    {
        return Err(Rejection::Support);
    }
    for i in 0..16 {
        let angle = i as f32 * std::f32::consts::TAU / 16.;
        let offset = Vec3::new(angle.cos() * radius, 0., angle.sin() * radius);
        let expected_y =
            -(hit.normal.x * offset.x + hit.normal.z * offset.z) / hit.normal.y.max(0.01);
        let Some(support) = world.support(
            scene,
            &hit.surface,
            hit.position + offset + Vec3::Y * expected_y,
            species.support_tolerance,
        ) else {
            return Err(Rejection::Support);
        };
        if support.normal.y < species.max_slope.to_radians().cos() {
            return Err(Rejection::Support);
        }
    }
    if world.obstructed(
        hit.position,
        species.clearance_radius * scale,
        species.height * scale,
    ) {
        return Err(Rejection::Obstructed);
    }
    if SurfaceIndex::terrain_obstructed(
        scene,
        hit.position,
        species.clearance_radius * scale,
        (species.height * scale * 0.35).max(0.12),
        species.height * scale,
    ) {
        return Err(Rejection::Obstructed);
    }
    Ok(())
}
pub fn hash(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846ca68b);
    x ^ (x >> 16)
}
fn random(x: u32) -> f32 {
    (hash(x) >> 8) as f32 / 16777216.
}
fn cell_seed(seed: u32, x: i32, z: i32) -> u32 {
    hash(seed ^ (x as u32).wrapping_mul(73856093) ^ (z as u32).wrapping_mul(19349663))
}
fn candidate(seed: u32, cell: &VegetationCell, index: usize) -> (u32, Vec3) {
    let key = hash(seed ^ (index as u32).wrapping_mul(83492791));
    let mut point = Vec3::new(
        cell.x as f32 + random(key ^ 1),
        cell.reference_height,
        cell.z as f32 + random(key ^ 2),
    );
    point.y -= (cell.reference_normal.x * (point.x - cell.x as f32 - 0.5)
        + cell.reference_normal.z * (point.z - cell.z as f32 - 0.5))
        / cell.reference_normal.y.max(0.01);
    (key, point)
}
pub fn generate_cell(
    scene: &Scene,
    world: &SurfaceIndex,
    layer: &VegetationLayer,
    cell: &VegetationCell,
    rejected: &mut BTreeMap<Rejection, usize>,
) -> Vec<VegetationInstance> {
    let mut out = vec![];
    let total: f32 = layer.species.iter().map(|s| s.weight).sum();
    if !layer.enabled || total <= 0. {
        return out;
    }
    let seed = cell_seed(layer.seed, cell.x, cell.z);
    let count = (cell.density + random(seed)).floor() as usize;
    for i in 0..count.min(64) {
        if cell.allowed_candidates & (1_u64 << i) == 0 {
            continue;
        }
        let (key, mut point) = candidate(seed, cell, i);
        let pick = random(key) * total;
        let mut accumulated = 0.;
        let species_index = layer
            .species
            .iter()
            .position(|s| {
                accumulated += s.weight;
                accumulated >= pick
            })
            .unwrap_or(0);
        let species = &layer.species[species_index];
        if let SurfaceRef::Mesh(id) = layer.surface {
            point = (scene.world_matrix(id) * layer.surface_pose.inverse()).transform_point3(point);
        }
        if layer.surface == SurfaceRef::Terrain
            && let Some(height) = scene.terrain.surface_height(point.x, point.z)
        {
            point.y = height;
        }
        let scale = species.scale[0] + random(key ^ 3) * (species.scale[1] - species.scale[0]);
        // Reprojection remains on the authored floor; it never searches the entire vertical column.
        let result = world
            .support(
                scene,
                &layer.surface,
                point,
                species.support_tolerance.max(0.05),
            )
            .ok_or(Rejection::NoSurface)
            .and_then(|hit| {
                validate_placement(scene, world, species, &hit, scale)?;
                if !layer.soil_layers.is_empty() && hit.surface == SurfaceRef::Terrain {
                    let half = scene.terrain.size as f32 * 0.5;
                    let w = scene.terrain.paint.weights_at(
                        scene.terrain.size,
                        (point.x + half).floor() as u32,
                        (point.z + half).floor() as u32,
                    );
                    if !layer.soil_layers.iter().any(|i| *i < 4 && w[*i] > 127) {
                        return Err(Rejection::Soil);
                    }
                }
                Ok(hit)
            });
        match result {
            Ok(hit) => out.push(VegetationInstance {
                layer: layer.id,
                species: species_index,
                position: hit.position,
                normal: hit.normal,
                scale,
                yaw: random(key ^ 4) * std::f32::consts::TAU,
                random: key,
            }),
            Err(reason) => *rejected.entry(reason).or_default() += 1,
        }
    }
    out
}
pub fn paint(
    layer: &mut VegetationLayer,
    hit: &SurfaceHit,
    radius: f32,
    density: f32,
    erase: bool,
) {
    paint_filtered(layer, hit, radius, density, erase, |_| true);
}
/// The caller supplies visibility from the painting camera to prevent painting through a roof.
pub fn paint_filtered(
    layer: &mut VegetationLayer,
    hit: &SurfaceHit,
    radius: f32,
    density: f32,
    erase: bool,
    visible: impl Fn(Vec3) -> bool,
) {
    if layer.surface != hit.surface || radius <= 0. {
        return;
    }
    for z in (hit.position.z - radius).floor() as i32..=(hit.position.z + radius).ceil() as i32 {
        for x in (hit.position.x - radius).floor() as i32..=(hit.position.x + radius).ceil() as i32
        {
            let d = Vec2::new(
                x as f32 + 0.5 - hit.position.x,
                z as f32 + 0.5 - hit.position.z,
            )
            .length();
            if d > radius {
                continue;
            }
            let height = hit.position.y
                - (hit.normal.x * (x as f32 + 0.5 - hit.position.x)
                    + hit.normal.z * (z as f32 + 0.5 - hit.position.z))
                    / hit.normal.y.max(0.01);
            let key = if layer.surface == SurfaceRef::Terrain {
                format!("{x}:{z}")
            } else {
                format!("{x}:{z}:{}", (height * 4.).round() as i32)
            };
            let mut cell = if erase {
                let Some(old) = layer.cells.get(&key) else {
                    continue;
                };
                old.clone()
            } else {
                VegetationCell {
                    x,
                    z,
                    reference_height: height,
                    density: density.clamp(0., 64.),
                    reference_normal: hit.normal,
                    allowed_candidates: 0,
                }
            };
            let seed = cell_seed(layer.seed, x, z);
            let count = ((cell.density + random(seed)).floor() as usize).min(64);
            let mut visible_mask = 0_u64;
            for i in 0..count {
                if visible(candidate(seed, &cell, i).1) {
                    visible_mask |= 1_u64 << i;
                }
            }
            let valid_bits = if count == 64 {
                u64::MAX
            } else {
                (1_u64 << count) - 1
            };
            if erase {
                cell.allowed_candidates &= valid_bits & !visible_mask;
            } else {
                let previous_mask = layer.cells.get(&key).map_or(0, |old| {
                    let old_count = ((old.density + random(seed)).floor() as u32).min(64);
                    let valid_bits = if old_count == 64 {
                        u64::MAX
                    } else {
                        (1_u64 << old_count) - 1
                    };
                    old.allowed_candidates & valid_bits
                });
                cell.allowed_candidates = visible_mask | previous_mask;
            }
            if cell.allowed_candidates == 0 {
                layer.cells.remove(&key);
            } else {
                if cell.allowed_candidates & valid_bits == valid_bits {
                    cell.allowed_candidates = u64::MAX;
                }
                layer.cells.insert(key, cell);
            }
        }
    }
}
pub fn validate_layers(scene: &Scene) -> Result<(), String> {
    let valid_path = |path: &str| {
        !path.starts_with(['/', '\\'])
            && !path.contains(':')
            && !path.split(['/', '\\']).any(|part| part == "..")
    };
    for material in scene.terrain.paint.layers.iter().chain(
        scene
            .entities
            .iter()
            .filter_map(|entity| entity.surface_mesh.as_ref().map(|mesh| &mesh.material)),
    ) {
        if !material.tile_meters.is_finite()
            || material.tile_meters <= 0.
            || !material
                .tint
                .iter()
                .all(|value| value.is_finite() && *value >= 0.)
            || [&material.base_color, &material.normal, &material.roughness]
                .iter()
                .any(|path| !valid_path(path))
        {
            return Err("Material de terreno/superfície inválido".into());
        }
    }
    if !(64..=1024).contains(&scene.terrain.paint.bake_resolution)
        || scene
            .terrain
            .paint
            .weights
            .keys()
            .any(|index| *index >= (scene.terrain.size + 1).pow(2))
    {
        return Err("Pintura de terreno inválida".into());
    }
    if scene
        .terrain
        .holes
        .iter()
        .any(|i| *i >= scene.terrain.size * scene.terrain.size)
        || scene.terrain.paint.layers.len() > 4
    {
        return Err("Máscaras de terreno inválidas".into());
    }
    let mut ids = std::collections::BTreeSet::new();
    for layer in &scene.vegetation {
        if !layer.surface_pose.is_finite() || layer.surface_pose.determinant().abs() < 1e-6 {
            return Err("Transformação da superfície de plantio inválida".into());
        }
        if !ids.insert(layer.id) {
            return Err("ID de camada de vegetação duplicado".into());
        }
        for s in &layer.species {
            if s.asset.starts_with(['/', '\\'])
                || s.asset.split(['/', '\\']).any(|p| p == "..")
                || s.asset.contains(':')
                || ![
                    s.weight,
                    s.root_radius,
                    s.clearance_radius,
                    s.height,
                    s.support_tolerance,
                    s.edge_distance,
                    s.flexibility,
                ]
                .iter()
                .all(|v| v.is_finite() && *v >= 0.)
                || !s.scale.iter().all(|v| v.is_finite() && *v > 0.)
                || s.scale[0] > s.scale[1]
                || (s.root_radius + s.edge_distance).max(s.clearance_radius) * s.scale[1] > 128.
                || s.height * s.scale[1] > 2048.
                || !s.max_slope.is_finite()
                || !(0. ..90.).contains(&s.max_slope)
                || !s.altitude.iter().all(|v| v.is_finite())
                || s.altitude[0] > s.altitude[1]
                || !s.fade.iter().all(|v| v.is_finite() && *v >= 0.)
                || s.fade[0] >= s.fade[1]
            {
                return Err(format!("Espécie de vegetação inválida: {}", s.name));
            }
        }
        if layer.cells.values().any(|c| {
            !c.reference_height.is_finite()
                || c.x.unsigned_abs() > 1_000_000
                || c.z.unsigned_abs() > 1_000_000
                || !c.reference_normal.is_finite()
                || (c.reference_normal.length_squared() - 1.).abs() > 0.05
                || c.reference_normal.y <= 0.
                || !c.density.is_finite()
                || !(0. ..=64.).contains(&c.density)
        }) {
            return Err("Máscara de vegetação inválida".into());
        }
    }
    for entity in &scene.entities {
        if let Some(planar) = &entity.planar_reflection
            && (!planar.normal.is_finite()
                || planar.normal.length_squared() < 0.001
                || !planar.resolution_scale.is_finite()
                || !(0.1..=1.).contains(&planar.resolution_scale))
        {
            return Err("Plano de reflexão inválido".into());
        }
        if let Some(probe) = &entity.reflection_probe
            && (!probe.half_extents.is_finite()
                || probe.half_extents.min_element() <= 0.
                || !(64..=1024).contains(&probe.resolution))
        {
            return Err("Probe de reflexão inválido".into());
        }
        if let Some(mesh) = &entity.surface_mesh
            && (mesh.vertices.iter().any(|v| !v.is_finite())
                || mesh
                    .triangles
                    .iter()
                    .flatten()
                    .any(|i| *i as usize >= mesh.vertices.len()))
        {
            return Err("Malha de superfície inválida".into());
        }
    }
    Ok(())
}
