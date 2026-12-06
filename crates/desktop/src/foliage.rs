//! Sector-derived renderer instances. No vegetation enters the persistent entity list.
use crate::state::EditorState;
use bevy::{
    camera::primitives::{Aabb, MeshAabb},
    gltf::GltfAssetLabel,
    mesh::VertexAttributeValues,
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    shader::ShaderRef,
};
use std::{
    collections::{BTreeMap, HashMap},
    hash::{Hash, Hasher},
};
use tdark_core::{
    surface::SurfaceIndex,
    vegetation::{self, Rejection, VegetationInstance},
};
#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct VegetationStats {
    pub instances: usize,
    pub sectors: usize,
    pub rejected: usize,
    pub rebuilt: usize,
    pub pending: bool,
}
#[derive(Clone, PartialEq)]
struct GeometryRecord {
    id: u64,
    matrix: Mat4,
    surface: Option<tdark_core::surface::SurfaceMesh>,
    mesh: Option<tdark_core::scene::MeshRenderer>,
    collider: Option<tdark_core::scene::Collider>,
    enabled: bool,
}

#[derive(Component)]
pub struct Foliage {
    bounds: Aabb,
    flexibility: f32,
    scale: f32,
}
#[derive(Asset, TypePath, Clone, Debug)]
pub struct WindMaterial {
    pub(crate) flexibility: f32,
}
impl MaterialExtension for WindMaterial {
    fn vertex_shader() -> ShaderRef {
        "embedded://tdark_desktop/foliage_vertex.wesl".into()
    }
    fn prepass_vertex_shader() -> ShaderRef {
        "embedded://tdark_desktop/foliage_prepass.wesl".into()
    }
    fn deferred_vertex_shader() -> ShaderRef {
        "embedded://tdark_desktop/foliage_prepass.wesl".into()
    }
}
type GrassMaterial = ExtendedMaterial<StandardMaterial, WindMaterial>;
#[derive(Default)]
struct Chunk {
    signature: u64,
    entities: Vec<Entity>,
    ray_meshes: Vec<Handle<Mesh>>,
    count: usize,
    rejected: BTreeMap<Rejection, usize>,
}
#[derive(Resource, Default)]
pub struct FoliageCache {
    pub surfaces: Option<SurfaceIndex>,
    geometry_signature: u64,
    chunks: BTreeMap<(u64, i32, i32), Chunk>,
    source_meshes: HashMap<String, Handle<Mesh>>,
    materials: HashMap<String, Handle<StandardMaterial>>,
    gltf_materials: HashMap<String, Handle<bevy::gltf::GltfMaterial>>,
    ray_materials: HashMap<(String, u32, u32), Handle<StandardMaterial>>,
    wind_materials: HashMap<(String, u32), Handle<GrassMaterial>>,
    wind_budget: f32,
    geometry: Vec<GeometryRecord>,
    last_terrain: Option<tdark_core::scene::Terrain>,
    last_layers: Vec<vegetation::VegetationLayer>,
    last_rt: bool,
    pub stats: VegetationStats,
}
pub fn install(app: &mut App) {
    bevy::asset::embedded_asset!(app, "foliage_vertex.wesl");
    bevy::asset::embedded_asset!(app, "foliage_prepass.wesl");
    app.add_plugins(MaterialPlugin::<GrassMaterial>::default());
    crate::foliage_uniform::install(app);
    app.init_resource::<FoliageCache>().add_systems(
        Update,
        sync.after(crate::view::sync_scene)
            .after(crate::view::camera),
    );
}
pub fn sync(
    timings: Res<crate::diagnostics::CpuTimings>,
    mut commands: Commands,
    mut state: ResMut<EditorState>,
    mut cache: ResMut<FoliageCache>,
    assets: Res<AssetServer>,
    cameras: Query<(&Camera, &GlobalTransform), With<crate::view::SceneCamera>>,
    mut bounds: Query<(&Foliage, &mut Aabb)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    gltf_materials: Res<Assets<bevy::gltf::GltfMaterial>>,
    mut grass_materials: ResMut<Assets<GrassMaterial>>,
    mut wind_meshes: ResMut<bevy::solari::scene::wind::WindMeshes>,
) {
    let _timer = timings.measure("vegetation_sectors");
    if state.launcher {
        return;
    }
    let scene = state.active_scene();
    let wind = &scene.environment.wind;
    let velocity = if wind.enabled {
        wind.velocity
    } else {
        Vec3::ZERO
    };
    let velocity_time = velocity.extend(scene.environment.wind_seconds);
    let gust = Vec4::new(
        if wind.enabled { wind.gust_strength } else { 0. },
        wind.gust_frequency,
        if wind.enabled { wind.turbulence } else { 0. },
        wind.seed as f32,
    );
    wind_meshes.velocity_time = velocity_time.to_array();
    wind_meshes.gust = gust.to_array();
    if let Ok((camera, transform)) = cameras.single() {
        wind_meshes.render_enabled = camera.is_active;
        wind_meshes.camera_position = transform.translation().to_array();
    }
    let budget = (wind.velocity.length() + wind.gust_strength + wind.turbulence) * 0.035;
    if budget > cache.wind_budget {
        cache.wind_budget = budget;
        for (foliage, mut aabb) in &mut bounds {
            *aabb = foliage.bounds;
            aabb.half_extents +=
                bevy::math::Vec3A::splat(budget * foliage.flexibility / foliage.scale.max(0.01));
        }
    }
    let use_rt = state.settings.current.graphics.ray_tracing
        != tdark_core::graphics::RayTracing::Off
        && state.graphics_status.ray_tracing_available
        && !(state.game_view && state.preview.is_some());
    let geometry = scene
        .entities
        .iter()
        .filter(|e| {
            e.surface_mesh.is_some()
                || ((e.collider.is_some() || e.mesh.is_some())
                    && e.body == tdark_core::scene::BodyKind::Fixed)
        })
        .collect::<Vec<_>>();
    let geometry_changed = geometry.len() != cache.geometry.len()
        || geometry.iter().zip(&cache.geometry).any(|(entity, old)| {
            entity.id != old.id
                || scene.world_matrix(entity.id) != old.matrix
                || entity.surface_mesh != old.surface
                || entity.mesh != old.mesh
                || entity.collider != old.collider
                || scene.enabled_in_hierarchy(entity.id) != old.enabled
        });
    if cache.surfaces.is_none() || geometry_changed {
        cache.surfaces = Some(SurfaceIndex::build(scene));
        cache.geometry = geometry
            .iter()
            .map(|entity| GeometryRecord {
                id: entity.id,
                matrix: scene.world_matrix(entity.id),
                surface: entity.surface_mesh.clone(),
                mesh: entity.mesh.clone(),
                collider: entity.collider.clone(),
                enabled: scene.enabled_in_hierarchy(entity.id),
            })
            .collect();
        cache.geometry_signature += 1;
    }
    let changed = geometry_changed
        || cache.last_rt != use_rt
        || cache.last_terrain.as_ref() != Some(&scene.terrain)
        || cache.last_layers != scene.vegetation;
    if !changed && !cache.stats.pending {
        cache.stats.rebuilt = 0;
        return;
    }
    if changed {
        cache.last_terrain = Some(scene.terrain.clone());
        cache.last_layers = scene.vegetation.clone();
        cache.last_rt = use_rt;
    }
    cache.stats.pending = false;
    let layer_signatures = scene
        .vegetation
        .iter()
        .map(|layer| {
            let mut hash = std::collections::hash_map::DefaultHasher::new();
            format!(
                "{:?}:{:?}:{:?}",
                layer.species, layer.surface, layer.soil_layers
            )
            .hash(&mut hash);
            (layer.id, hash.finish())
        })
        .collect::<BTreeMap<_, _>>();
    let mut groups = BTreeMap::<(u64, i32, i32), Vec<&vegetation::VegetationCell>>::new();
    for layer in &scene.vegetation {
        if layer.enabled {
            for cell in layer.cells.values() {
                groups
                    .entry((layer.id, cell.x.div_euclid(8), cell.z.div_euclid(8)))
                    .or_default()
                    .push(cell);
            }
        }
    }
    let removed = cache
        .chunks
        .keys()
        .filter(|key| !groups.contains_key(*key))
        .copied()
        .collect::<Vec<_>>();
    for key in removed {
        if let Some(chunk) = cache.chunks.remove(&key) {
            for mesh in chunk.ray_meshes {
                wind_meshes.meshes.remove(&mesh.id());
            }
            for entity in chunk.entities {
                commands.entity(entity).despawn();
            }
        }
    }
    let mut rebuilt = 0;
    for (key, cells) in groups {
        let Some(layer) = scene.vegetation.iter().find(|l| l.id == key.0) else {
            continue;
        };
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        let padding = layer
            .species
            .iter()
            .map(|s| (s.root_radius + s.edge_distance + s.clearance_radius) * s.scale[1])
            .fold(1., f32::max)
            .ceil() as i32;
        let mut region_min = Vec2::new((key.1 * 8 - padding) as f32, (key.2 * 8 - padding) as f32);
        let mut region_max = Vec2::new(
            (key.1 * 8 + 8 + padding) as f32,
            (key.2 * 8 + 8 + padding) as f32,
        );
        if let tdark_core::surface::SurfaceRef::Mesh(id) = layer.surface {
            let matrix = scene.world_matrix(id) * layer.surface_pose.inverse();
            let low = cells
                .iter()
                .map(|c| c.reference_height)
                .fold(f32::INFINITY, f32::min);
            let high = cells
                .iter()
                .map(|c| c.reference_height)
                .fold(f32::NEG_INFINITY, f32::max);
            let (a, b) = (region_min, region_max);
            region_min = Vec2::splat(f32::INFINITY);
            region_max = Vec2::splat(f32::NEG_INFINITY);
            for x in [a.x, b.x] {
                for z in [a.y, b.y] {
                    for y in [low, high] {
                        let point = matrix.transform_point3(Vec3::new(x, y, z));
                        let point = Vec2::new(point.x, point.z);
                        region_min = region_min.min(point);
                        region_max = region_max.max(point);
                    }
                }
            }
            for value in layer.surface_pose.to_cols_array() {
                value.to_bits().hash(&mut hash);
            }
        }
        cache
            .surfaces
            .as_ref()
            .unwrap()
            .fingerprint_region(region_min, region_max)
            .hash(&mut hash);
        if let tdark_core::surface::SurfaceRef::Mesh(id) = layer.surface {
            format!("{:?}", scene.world_matrix(id)).hash(&mut hash);
        }
        layer.seed.hash(&mut hash);
        layer_signatures[&layer.id].hash(&mut hash);
        use_rt.hash(&mut hash);
        for cell in &cells {
            cell.x.hash(&mut hash);
            cell.z.hash(&mut hash);
            cell.density.to_bits().hash(&mut hash);
            cell.allowed_candidates.hash(&mut hash);
            cell.reference_height.to_bits().hash(&mut hash);
            for value in cell.reference_normal.to_array() {
                value.to_bits().hash(&mut hash);
            }
        }
        let half = scene.terrain.size as i32 / 2;
        for z in (region_min.y.floor() as i32 + half).max(0)
            ..=(region_max.y.ceil() as i32 + half).min(scene.terrain.size as i32)
        {
            for x in (region_min.x.floor() as i32 + half).max(0)
                ..=(region_max.x.ceil() as i32 + half).min(scene.terrain.size as i32)
            {
                scene.terrain.heights[(z as u32 * (scene.terrain.size + 1) + x as u32) as usize]
                    .to_bits()
                    .hash(&mut hash);
                scene.terrain.is_hole(x as u32, z as u32).hash(&mut hash);
                if !layer.soil_layers.is_empty() {
                    scene
                        .terrain
                        .paint
                        .weights_at(scene.terrain.size, x as u32, z as u32)
                        .hash(&mut hash);
                }
            }
        }
        let signature = hash.finish();
        if cache
            .chunks
            .get(&key)
            .is_some_and(|c| c.signature == signature)
        {
            continue;
        }
        // Process a bounded number of dirty sectors per frame, preserving editor input.
        if rebuilt >= 4 {
            cache.stats.pending = true;
            continue;
        }
        let mut ready = true;
        for species in &layer.species {
            let id = format!(
                "{}#Mesh{}/Primitive{}",
                species.asset, species.mesh, species.primitive
            );
            let handle = cache
                .source_meshes
                .entry(id.clone())
                .or_insert_with(|| {
                    assets.load(
                        GltfAssetLabel::Primitive {
                            mesh: species.mesh,
                            primitive: species.primitive,
                        }
                        .from_asset(species.asset.clone()),
                    )
                })
                .clone();
            if meshes.get(&handle).is_none() {
                ready = false;
            }
            let material_id = format!("{}#Material{}", species.asset, species.material);
            if !cache.materials.contains_key(&material_id) {
                let handle = cache
                    .gltf_materials
                    .entry(material_id.clone())
                    .or_insert_with(|| assets.load(material_id.clone()))
                    .clone();
                if let Some(source) = gltf_materials.get(&handle) {
                    let material = materials.add(StandardMaterial {
                        base_color: source.base_color,
                        base_color_texture: source.base_color_texture.clone(),
                        normal_map_texture: source.normal_map_texture.clone(),
                        metallic_roughness_texture: source.metallic_roughness_texture.clone(),
                        occlusion_texture: source.occlusion_texture.clone(),
                        perceptual_roughness: source.perceptual_roughness,
                        metallic: source.metallic,
                        reflectance: source.reflectance,
                        double_sided: true,
                        cull_mode: None,
                        alpha_mode: source.alpha_mode,
                        ..default()
                    });
                    cache.materials.insert(material_id, material);
                } else {
                    ready = false;
                }
            }
        }
        if !ready {
            cache.stats.pending = true;
            continue;
        }
        rebuilt += 1;
        if let Some(old) = cache.chunks.remove(&key) {
            for mesh in old.ray_meshes {
                wind_meshes.meshes.remove(&mesh.id());
            }
            for entity in old.entities {
                commands.entity(entity).despawn();
            }
        }
        let mut rejected = BTreeMap::new();
        let instances = cells
            .into_iter()
            .flat_map(|cell| {
                vegetation::generate_cell(
                    scene,
                    cache.surfaces.as_ref().unwrap(),
                    layer,
                    cell,
                    &mut rejected,
                )
            })
            .collect::<Vec<VegetationInstance>>();
        let mut chunk = Chunk {
            signature,
            count: instances.len(),
            rejected,
            ..Default::default()
        };
        let mut ray_batches = BTreeMap::<String, RayBatch>::new();
        for instance in instances {
            let species = &layer.species[instance.species];
            let id = format!(
                "{}#Mesh{}/Primitive{}",
                species.asset, species.mesh, species.primitive
            );
            let source = cache.source_meshes[&id].clone();
            let material_id = format!("{}#Material{}", species.asset, species.material);
            let material = cache.materials[&material_id].clone();
            let wind_key = (material_id.clone(), species.flexibility.to_bits());
            let grass = if let Some(handle) = cache.wind_materials.get(&wind_key) {
                handle.clone()
            } else {
                let Some(base) = materials.get(&material) else {
                    continue;
                };
                let mut base = base.clone();
                base.cull_mode = None;
                base.double_sided = true;
                base.alpha_mode = AlphaMode::Mask(0.5);
                let handle = grass_materials.add(ExtendedMaterial {
                    base,
                    extension: WindMaterial {
                        flexibility: species.flexibility,
                    },
                });
                cache.wind_materials.insert(wind_key, handle.clone());
                handle
            };
            let transform = Transform::from_translation(instance.position)
                .with_rotation(
                    Quat::from_rotation_arc(Vec3::Y, instance.normal)
                        * Quat::from_rotation_y(instance.yaw),
                )
                .with_scale(Vec3::splat(instance.scale));
            if use_rt && let Some(mesh) = meshes.get(&source) {
                let ray_key = (
                    material_id.clone(),
                    species.fade[0].to_bits(),
                    species.fade[1].to_bits(),
                );
                let ray_material = cache
                    .ray_materials
                    .entry(ray_key)
                    .or_insert_with(|| {
                        let mut base = materials.get(&material).unwrap().clone();
                        base.alpha_mode = AlphaMode::Mask(0.5);
                        let handle = materials.add(base);
                        wind_meshes.material_fades.insert(handle.id(), species.fade);
                        handle
                    })
                    .clone();
                ray_batches
                    .entry(format!(
                        "{}:{}:{}",
                        material_id, species.fade[0], species.fade[1]
                    ))
                    .or_insert_with(|| RayBatch {
                        material: ray_material,
                        ..Default::default()
                    })
                    .append(mesh, &transform, species.flexibility);
            }
            let Some(base_bounds) = meshes.get(&source).and_then(MeshAabb::get_aabb) else {
                continue;
            };
            let mut wind_bounds = base_bounds;
            wind_bounds.half_extents += bevy::math::Vec3A::splat(
                cache.wind_budget * species.flexibility / instance.scale.max(0.01),
            );
            chunk.entities.push(
                commands
                    .spawn((
                        Foliage {
                            bounds: base_bounds,
                            flexibility: species.flexibility,
                            scale: instance.scale,
                        },
                        wind_bounds,
                        Mesh3d(source),
                        MeshMaterial3d(grass),
                        transform,
                        bevy::camera::visibility::VisibilityRange {
                            start_margin: 0. ..0.,
                            end_margin: species.fade[0]..species.fade[1],
                            use_aabb: false,
                        },
                    ))
                    .id(),
            );
        }
        for (_, batch) in ray_batches {
            let material = batch.material.clone();
            let vertices = std::sync::Arc::new(batch.wind.clone());
            let handle = meshes.add(batch.finish());
            wind_meshes.meshes.insert(handle.id(), vertices);
            chunk.entities.push(
                commands
                    .spawn((
                        bevy::solari::prelude::RaytracingMesh3d(handle.clone()),
                        MeshMaterial3d(material),
                        Transform::IDENTITY,
                    ))
                    .id(),
            );
            chunk.ray_meshes.push(handle);
        }
        cache.chunks.insert(key, chunk);
    }
    let count: usize = cache.chunks.values().map(|c| c.count).sum();
    let rejected: usize = cache
        .chunks
        .values()
        .flat_map(|c| c.rejected.values())
        .sum();
    cache.stats.instances = count;
    cache.stats.rejected = rejected;
    cache.stats.sectors = cache.chunks.len();
    cache.stats.rebuilt = rebuilt;
    let _ = &mut meshes;
    state.vegetation_summary = format!(
        "{count} instâncias · {} setores · {rebuilt} reconstruídos · {rejected} rejeitadas",
        cache.chunks.len()
    );
}

#[derive(Default)]
struct RayBatch {
    material: Handle<StandardMaterial>,
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    tangents: Vec<[f32; 4]>,
    indices: Vec<u32>,
    wind: Vec<bevy::solari::scene::wind::WindVertex>,
}
impl RayBatch {
    fn append(&mut self, mesh: &Mesh, transform: &Transform, flexibility: f32) {
        let Some(positions) = mesh
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .and_then(|v| v.as_float3())
        else {
            return;
        };
        let Some(normals) = mesh
            .attribute(Mesh::ATTRIBUTE_NORMAL)
            .and_then(|v| v.as_float3())
        else {
            return;
        };
        let Some(VertexAttributeValues::Float32x2(uvs)) = mesh.attribute(Mesh::ATTRIBUTE_UV_0)
        else {
            return;
        };
        let Some(VertexAttributeValues::Float32x4(tangents)) =
            mesh.attribute(Mesh::ATTRIBUTE_TANGENT)
        else {
            return;
        };
        let wind = match mesh.attribute(Mesh::ATTRIBUTE_UV_1) {
            Some(VertexAttributeValues::Float32x2(v)) => Some(v),
            _ => None,
        };
        let offset = self.positions.len() as u32;
        let matrix = transform.to_matrix();
        for i in 0..positions.len() {
            let position = matrix.transform_point3(Vec3::from_array(positions[i]));
            self.positions.push(position.to_array());
            self.normals
                .push((transform.rotation * Vec3::from_array(normals[i])).to_array());
            self.uvs.push(uvs[i]);
            let tangent = Vec4::from_array(tangents[i]);
            self.tangents.push(
                (transform.rotation * tangent.truncate())
                    .extend(tangent.w)
                    .to_array(),
            );
            self.wind.push(bevy::solari::scene::wind::WindVertex {
                position_weight: position.extend(wind.map_or(1., |v| v[i][0])).to_array(),
                root_flex: transform.translation.extend(flexibility).to_array(),
            });
        }
        match mesh.indices() {
            Some(bevy::mesh::Indices::U16(v)) => self
                .indices
                .extend(v.iter().map(|i| offset + u32::from(*i))),
            Some(bevy::mesh::Indices::U32(v)) => self.indices.extend(v.iter().map(|i| offset + *i)),
            None => self.indices.extend(offset..offset + positions.len() as u32),
        }
    }
    fn finish(self) -> Mesh {
        let mut mesh = Mesh::new(
            bevy::mesh::PrimitiveTopology::TriangleList,
            bevy::asset::RenderAssetUsages::default(),
        );
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.positions);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals);
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs);
        mesh.insert_attribute(Mesh::ATTRIBUTE_TANGENT, self.tangents);
        mesh.insert_indices(bevy::mesh::Indices::U32(self.indices));
        mesh.enable_raytracing = true;
        mesh
    }
}

pub fn surface_mesh(source: &tdark_core::surface::SurfaceMesh) -> Mesh {
    let mut mesh = Mesh::new(
        bevy::mesh::PrimitiveTopology::TriangleList,
        bevy::asset::RenderAssetUsages::default(),
    );
    let mut positions = vec![];
    let mut normals = vec![];
    let mut uvs = vec![];
    for tri in &source.triangles {
        let p = tri.map(|i| source.vertices[i as usize]);
        let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
        for point in p {
            positions.push(point.to_array());
            normals.push(n.to_array());
            let a = n.abs();
            uvs.push(if a.y > a.x && a.y > a.z {
                [
                    point.x / source.material.tile_meters,
                    point.z / source.material.tile_meters,
                ]
            } else if a.x > a.z {
                [
                    point.z / source.material.tile_meters,
                    point.y / source.material.tile_meters,
                ]
            } else {
                [
                    point.x / source.material.tile_meters,
                    point.y / source.material.tile_meters,
                ]
            });
        }
    }
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_indices(bevy::mesh::Indices::U32(
        (0..source.triangles.len() as u32 * 3).collect(),
    ));
    let _ = mesh.generate_tangents();
    mesh
}
