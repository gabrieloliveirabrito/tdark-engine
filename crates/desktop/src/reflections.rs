//! Raster scene reflections: projected mirrors and budgeted local cubemap captures.
use crate::{
    state::EditorState,
    view::{RenderCache, SceneCamera},
};
use bevy::material::OpaqueRendererMethod;
use bevy::{
    camera::{CameraProjection, RenderTarget, SubCameraView, visibility::RenderLayers},
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::{
        RenderApp,
        extract_resource::{ExtractResource, ExtractResourcePlugin},
        render_asset::RenderAssets,
        render_resource::*,
        renderer::{RenderDevice, RenderGraph, RenderGraphSystems, RenderQueue},
        texture::GpuImage,
    },
    shader::ShaderRef,
};
use std::collections::BTreeMap;
#[derive(Component)]
pub struct ReflectionProxy;
#[derive(Component)]
pub struct AuxiliaryCamera;
#[derive(Clone, Debug, ShaderType)]
pub struct ReflectionUniform {
    clip_from_world: Mat4,
    normal: Vec4,
}
#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
pub struct MirrorMaterial {
    #[uniform(100)]
    data: ReflectionUniform,
    #[texture(101)]
    #[sampler(102)]
    image: Handle<Image>,
}
impl MaterialExtension for MirrorMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://tdark_desktop/planar.wesl".into()
    }
}
type Mirror = ExtendedMaterial<StandardMaterial, MirrorMaterial>;
#[derive(Clone, Debug)]
struct Oblique {
    base: PerspectiveProjection,
    plane: Vec4,
}
impl CameraProjection for Oblique {
    fn get_clip_from_view(&self) -> Mat4 {
        let mut matrix = self.base.get_clip_from_view();
        let q = matrix.inverse() * Vec4::new(self.plane.x.signum(), self.plane.y.signum(), 0., 1.);
        let denominator = self.plane.dot(q);
        if denominator.abs() > 0.00001 {
            let row = matrix.row(3) - self.plane / denominator;
            matrix.x_axis.z = row.x;
            matrix.y_axis.z = row.y;
            matrix.z_axis.z = row.z;
            matrix.w_axis.z = row.w;
        }
        matrix
    }
    fn get_clip_from_view_for_sub(&self, _: &SubCameraView) -> Mat4 {
        self.get_clip_from_view()
    }
    fn update(&mut self, width: f32, height: f32) {
        self.base.update(width, height);
    }
    fn far(&self) -> f32 {
        self.base.far
    }
    fn get_frustum_corners(&self, near: f32, far: f32) -> [bevy::math::Vec3A; 8] {
        self.base.get_frustum_corners(near, far)
    }
}
struct Planar {
    camera: Entity,
    proxy: Entity,
    material: Handle<Mirror>,
    image: Handle<Image>,
}
struct Probe {
    resolution: u32,
    camera: Entity,
    faces: [Handle<Image>; 6],
    cubes: [Handle<Image>; 2],
    front: usize,
    face: usize,
    publish: bool,
}
#[derive(Resource, Default)]
struct ReflectionCache {
    planars: BTreeMap<u64, Planar>,
    probes: BTreeMap<u64, Probe>,
    frame: u64,
}
#[derive(Resource, Clone, Default, ExtractResource)]
#[extract_app(RenderApp)]
struct CubeCopies(Vec<(Handle<Image>, Handle<Image>, u32)>);
fn target(resolution: UVec2) -> Image {
    let mut image = Image::new_target_texture(
        resolution.x.max(16),
        resolution.y.max(16),
        TextureFormat::Rgba16Float,
        None,
    );
    image.texture_descriptor.usage |= TextureUsages::COPY_SRC;
    image
}
fn cube(size: u32) -> Image {
    let mut image = Image::new_fill(
        Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 6,
        },
        TextureDimension::D2,
        &[0; 8],
        TextureFormat::Rgba16Float,
        bevy::asset::RenderAssetUsages::default(),
    );
    image.texture_view_descriptor = Some(TextureViewDescriptor {
        dimension: Some(TextureViewDimension::Cube),
        ..default()
    });
    image.texture_descriptor.usage |= TextureUsages::COPY_DST | TextureUsages::COPY_SRC;
    image
}
fn auxiliary(commands: &mut Commands, image: Handle<Image>) -> Entity {
    commands
        .spawn((
            AuxiliaryCamera,
            Camera3d::default(),
            Camera {
                order: -10,
                is_active: false,
                ..default()
            },
            RenderTarget::Image(image.into()),
            bevy::camera::Hdr,
            // Capture scene radiance. Consumers apply their own exposure exactly once.
            bevy::camera::Exposure {
                ev100: -1.2_f32.log2(),
            },
            bevy::core_pipeline::tonemapping::Tonemapping::None,
            bevy::core_pipeline::tonemapping::DebandDither::Disabled,
            Msaa::Off,
            RenderLayers::layer(0),
            Transform::default(),
        ))
        .id()
}
pub fn install(app: &mut App) {
    bevy::asset::embedded_asset!(app, "planar.wesl");
    app.add_plugins(MaterialPlugin::<Mirror>::default())
        .init_resource::<ReflectionCache>()
        .init_resource::<CubeCopies>()
        .add_plugins(ExtractResourcePlugin::<CubeCopies>::default())
        .add_systems(
            Update,
            update
                .after(crate::view::camera)
                .after(crate::view::sync_scene),
        );
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        render.add_systems(RenderGraph, copy_cubes.in_set(RenderGraphSystems::Finish));
    }
}
fn copy_cubes(
    copies: Res<CubeCopies>,
    images: Res<RenderAssets<GpuImage>>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
) {
    if copies.0.is_empty() {
        return;
    }
    let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor {
        label: Some("local reflection cubemap"),
    });
    for (source, target, face) in &copies.0 {
        if let (Some(source), Some(target)) = (images.get(source), images.get(target)) {
            encoder.copy_texture_to_texture(
                TexelCopyTextureInfo {
                    texture: &source.texture,
                    mip_level: 0,
                    origin: Origin3d::ZERO,
                    aspect: TextureAspect::All,
                },
                TexelCopyTextureInfo {
                    texture: &target.texture,
                    mip_level: 0,
                    origin: Origin3d {
                        x: 0,
                        y: 0,
                        z: *face,
                    },
                    aspect: TextureAspect::All,
                },
                Extent3d {
                    width: source.texture_descriptor.size.width,
                    height: source.texture_descriptor.size.height,
                    depth_or_array_layers: 1,
                },
            );
        }
    }
    queue.submit([encoder.finish()]);
}
fn update(
    mut commands: Commands,
    state: Res<EditorState>,
    render: Res<RenderCache>,
    mut cache: ResMut<ReflectionCache>,
    mut copies: ResMut<CubeCopies>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<Mirror>>,
    standard: Res<Assets<StandardMaterial>>,
    roots: Query<(&Mesh3d, &MeshMaterial3d<StandardMaterial>)>,
    main: Query<(Entity, &Camera, &GlobalTransform, &Projection), With<SceneCamera>>,
) {
    let Ok((main_entity, camera, main_transform, projection)) = main.single() else {
        return;
    };
    let scene = state.active_scene();
    let sun = scene.environment.sun();
    let ev = scene
        .environment
        .exposure_ev100
        .unwrap_or(state.settings.current.graphics.exposure_ev100);
    let sky = Color::srgb(sun.sky[0], sun.sky[1], sun.sky[2]).to_linear();
    let inverse_exposure = 1.2 * 2.0_f32.powf(ev);
    let background = bevy::camera::ClearColorConfig::Custom(Color::linear_rgb(
        sky.red * inverse_exposure,
        sky.green * inverse_exposure,
        sky.blue * inverse_exposure,
    ));
    let config = &state.settings.current.graphics.raster_reflections;
    let raster = !(state.game_view && state.preview.is_some())
        && (state.graphics_status.ray_tracing_active == "Desligado"
            || state.settings.current.graphics.ray_tracing
                == tdark_core::graphics::RayTracing::Off);
    commands
        .entity(main_entity)
        .insert(RenderLayers::from_layers(&[0, 1]));
    copies.0.clear();
    cache.frame += 1;
    for planar in cache.planars.values() {
        commands.entity(planar.camera).insert(Camera {
            order: -10,
            is_active: false,
            ..default()
        });
    }
    for probe in cache.probes.values() {
        commands.entity(probe.camera).insert(Camera {
            order: -11,
            is_active: false,
            ..default()
        });
    }
    if !camera.is_active {
        return;
    }
    let planar_ids = scene
        .entities
        .iter()
        .filter(|e| e.planar_reflection.is_some() && scene.enabled_in_hierarchy(e.id))
        .map(|e| e.id)
        .collect::<Vec<_>>();
    let removed = cache
        .planars
        .keys()
        .filter(|id| !planar_ids.contains(id))
        .copied()
        .collect::<Vec<_>>();
    for id in removed {
        if let Some(p) = cache.planars.remove(&id) {
            commands.entity(p.camera).despawn();
            commands.entity(p.proxy).despawn();
        }
    }
    let mut selected = None;
    let mut nearest = f32::INFINITY;
    for id in &planar_ids {
        let Some((root, _)) = render.objects.get(id) else {
            continue;
        };
        let Ok((mesh, material)) = roots.get(*root) else {
            continue;
        };
        let Some(base) = standard.get(&material.0) else {
            continue;
        };
        let matrix = state.render_matrix(*id);
        let position = matrix.transform_point3(Vec3::ZERO);
        let distance = position.distance_squared(main_transform.translation());
        if !cache.planars.contains_key(id) {
            let image = images.add(target(UVec2::new(640, 360)));
            let auxiliary = auxiliary(&mut commands, image.clone());
            let mut base = base.clone();
            base.opaque_render_method = OpaqueRendererMethod::Forward;
            let material = materials.add(ExtendedMaterial {
                base,
                extension: MirrorMaterial {
                    data: ReflectionUniform {
                        clip_from_world: Mat4::IDENTITY,
                        normal: Vec3::Z.extend(0.),
                    },
                    image: image.clone(),
                },
            });
            let proxy = commands
                .spawn((
                    ReflectionProxy,
                    Mesh3d(mesh.0.clone()),
                    MeshMaterial3d(material.clone()),
                    Transform::from_matrix(matrix),
                    RenderLayers::layer(1),
                ))
                .id();
            cache.planars.insert(
                *id,
                Planar {
                    camera: auxiliary,
                    proxy,
                    material,
                    image,
                },
            );
        }
        let planar = &cache.planars[id];
        commands.entity(planar.proxy).insert((
            Transform::from_matrix(matrix),
            if raster && config.planar {
                Visibility::Visible
            } else {
                Visibility::Hidden
            },
        ));
        commands
            .entity(*root)
            .insert(RenderLayers::layer(if raster && config.planar {
                2
            } else {
                0
            }));
        let direction = position - main_transform.translation();
        if raster
            && config.planar
            && main_transform.forward().dot(direction.normalize_or_zero()) > -0.1
            && distance < nearest
        {
            nearest = distance;
            selected = Some(*id);
        }
    }
    if let Some(id) = selected {
        let entity = scene.entity(id).unwrap();
        let source = entity.planar_reflection.as_ref().unwrap();
        let matrix = state.render_matrix(id);
        let position = matrix.transform_point3(Vec3::ZERO);
        let mut normal = matrix
            .inverse()
            .transpose()
            .transform_vector3(source.normal)
            .normalize_or_zero();
        if normal.dot(main_transform.translation() - position) < 0. {
            normal = -normal;
        }
        let reflected = |v: Vec3| v - normal * (2. * normal.dot(v));
        let eye = main_transform.translation()
            - normal * (2. * normal.dot(main_transform.translation() - position));
        let forward = reflected(*main_transform.forward());
        let up = reflected(*main_transform.up());
        let transform = Transform::from_translation(eye).looking_to(forward, up);
        let view_from_world = transform.to_matrix().inverse();
        let plane_world = normal.extend(-normal.dot(position) - 0.02);
        let plane_view = view_from_world.inverse().transpose() * plane_world;
        let base = match projection {
            Projection::Perspective(p) => p.clone(),
            _ => PerspectiveProjection::default(),
        };
        let oblique = Oblique {
            base,
            plane: plane_view,
        };
        let clip = oblique.get_clip_from_view() * view_from_world;
        let planar = &cache.planars[&id];
        let size = camera
            .physical_viewport_size()
            .unwrap_or(UVec2::new(1280, 720));
        let scale = (source.resolution_scale * config.planar_scale / 0.5).clamp(0.1, 1.);
        let size = (size.as_vec2() * scale).as_uvec2().max(UVec2::splat(16));
        if let Some(mut image) = images.get_mut(&planar.image)
            && image.size() != size
        {
            image.resize(Extent3d {
                width: size.x,
                height: size.y,
                depth_or_array_layers: 1,
            });
        }
        if let Some(mut material) = materials.get_mut(&planar.material) {
            material.extension.data = ReflectionUniform {
                clip_from_world: clip,
                normal: normal.extend(0.),
            };
        }
        commands.entity(planar.camera).insert((
            Camera {
                order: -10,
                is_active: true,
                clear_color: background,
                ..default()
            },
            transform,
            Projection::custom(oblique),
        ));
    }
    let ids = scene
        .entities
        .iter()
        .filter(|e| e.reflection_probe.is_some() && scene.enabled_in_hierarchy(e.id))
        .map(|e| e.id)
        .collect::<Vec<_>>();
    let removed = cache
        .probes
        .iter()
        .filter_map(|(id, probe)| {
            let size = scene
                .entity(*id)
                .and_then(|entity| entity.reflection_probe.as_ref())
                .map(|source| {
                    source
                        .resolution
                        .min(config.probe_resolution)
                        .clamp(64, 1024)
                });
            (!ids.contains(id) || size != Some(probe.resolution)).then_some(*id)
        })
        .collect::<Vec<_>>();
    for id in removed {
        if let Some(p) = cache.probes.remove(&id) {
            commands.entity(p.camera).despawn();
        }
    }
    if !raster || !config.probes {
        for id in &ids {
            if let Some((root, _)) = render.objects.get(id) {
                commands.entity(*root).remove::<(
                    bevy::light::LightProbe,
                    bevy::light::GeneratedEnvironmentMapLight,
                )>();
            }
        }
        return;
    }
    for id in &ids {
        if !cache.probes.contains_key(id) {
            let size = scene
                .entity(*id)
                .unwrap()
                .reflection_probe
                .as_ref()
                .unwrap()
                .resolution
                .min(config.probe_resolution)
                .clamp(64, 1024);
            let faces = std::array::from_fn(|_| images.add(target(UVec2::splat(size))));
            let cubes = std::array::from_fn(|_| images.add(cube(size)));
            let camera = auxiliary(&mut commands, faces[0].clone());
            cache.probes.insert(
                *id,
                Probe {
                    resolution: size,
                    camera,
                    faces,
                    cubes,
                    front: 0,
                    face: 0,
                    publish: false,
                },
            );
        }
    }
    if ids.is_empty() {
        return;
    }
    let id = ids[(cache.frame as usize / 6) % ids.len()];
    let entity = scene.entity(id).unwrap();
    let Some((root, _)) = render.objects.get(&id) else {
        return;
    };
    let probe = cache.probes.get_mut(&id).unwrap();
    let half = entity.reflection_probe.as_ref().unwrap().half_extents;
    commands
        .entity(*root)
        .insert(Transform::from_translation(scene.world_position(id)).with_scale(half));
    if probe.publish {
        probe.front = 1 - probe.front;
        probe.publish = false;
        let half = entity.reflection_probe.as_ref().unwrap().half_extents;
        commands.entity(*root).insert((
            bevy::light::LightProbe::default(),
            bevy::light::GeneratedEnvironmentMapLight {
                environment_map: probe.cubes[probe.front].clone(),
                intensity: 1.,
                ..default()
            },
            Transform::from_translation(scene.world_position(id)).with_scale(half),
        ));
    }
    let positions = [
        (Vec3::X, -Vec3::Y),
        (-Vec3::X, -Vec3::Y),
        (Vec3::Y, Vec3::Z),
        (-Vec3::Y, -Vec3::Z),
        (Vec3::Z, -Vec3::Y),
        (-Vec3::Z, -Vec3::Y),
    ];
    let (direction, up) = positions[probe.face];
    commands.entity(probe.camera).insert((
        Camera {
            order: -11,
            is_active: true,
            clear_color: background,
            ..default()
        },
        Transform::from_translation(scene.world_position(id)).looking_to(direction, up),
        Projection::Perspective(PerspectiveProjection {
            fov: std::f32::consts::FRAC_PI_2,
            aspect_ratio: 1.,
            ..default()
        }),
        RenderTarget::Image(probe.faces[probe.face].clone().into()),
    ));
    copies.0.push((
        probe.faces[probe.face].clone(),
        probe.cubes[1 - probe.front].clone(),
        probe.face as u32,
    ));
    probe.face += 1;
    if probe.face == 6 {
        probe.face = 0;
        probe.publish = true;
    }
}
