//! Default sky irradiance shared by raster and raytraced materials.
use crate::{state::EditorState, view::SceneCamera};
use bevy::{
    asset::RenderAssetUsages,
    camera::Exposure,
    light::GeneratedEnvironmentMapLight,
    prelude::*,
    render::render_resource::{
        Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension,
    },
};

/// Optional rendering module, configured by the project rather than its scripts.
/// Reflection comparisons retain fixed exposure so their images are comparable.
pub fn update_auto_exposure(
    mut commands: Commands,
    state: Res<EditorState>,
    probe: Res<crate::render_probe::ReflectionProbe>,
    mut cameras: Query<
        (
            Entity,
            Has<bevy::post_process::auto_exposure::AutoExposure>,
            &mut Exposure,
        ),
        With<SceneCamera>,
    >,
    mut status: ResMut<crate::graphics::GraphicsStatus>,
) {
    let environment = &state.active_scene().environment;
    let enabled = environment.auto_exposure.unwrap_or_else(|| {
        state
            .project
            .modules
            .iter()
            .any(|module| module == "auto_exposure")
    }) && !probe.active();
    status.auto_exposure_active = enabled;
    for (entity, present, mut exposure) in &mut cameras {
        exposure.ev100 = environment
            .exposure_ev100
            .unwrap_or(state.settings.current.graphics.exposure_ev100);
        if enabled && !present {
            commands
                .entity(entity)
                .insert(bevy::post_process::auto_exposure::AutoExposure::default());
        } else if !enabled && present {
            commands
                .entity(entity)
                .remove::<bevy::post_process::auto_exposure::AutoExposure>();
        }
    }
}

/// Refilter a small sky cubemap only when the clock crosses a five-minute step.
/// This lights surfaces facing away from the sun without adding artificial lights.
pub fn update_sky_light(
    mut commands: Commands,
    state: Res<EditorState>,
    mut images: ResMut<Assets<Image>>,
    cameras: Query<
        (Entity, Option<&GeneratedEnvironmentMapLight>),
        Or<(With<SceneCamera>, With<crate::reflections::AuxiliaryCamera>)>,
    >,
    mut cached: Local<Option<(u32, Handle<Image>)>>,
) {
    if state.launcher {
        return;
    }
    let environment = &state.active_scene().environment;
    let step = (environment.minutes.rem_euclid(1440.) / 5.) as u32;
    if let Some((previous, image)) = &*cached {
        if *previous == step {
            let intensity = environment.sun().ambient * 8.;
            for (camera, existing) in &cameras {
                if existing.is_none_or(|light| light.environment_map != *image) {
                    commands
                        .entity(camera)
                        .insert(GeneratedEnvironmentMapLight {
                            environment_map: image.clone(),
                            intensity,
                            ..default()
                        });
                }
            }
            return;
        }
    }
    let sun = environment.sun();
    let sky = Color::srgb(sun.sky[0], sun.sky[1], sun.sky[2]).to_linear();
    let sky = Vec3::new(sky.red, sky.green, sky.blue);
    let size = 64;
    let mut pixels = Vec::with_capacity((size * size * 6 * 4) as usize);
    for face in 0..6 {
        for y in 0..size {
            for x in 0..size {
                let u = (x as f32 + 0.5) / size as f32 * 2. - 1.;
                let v = (y as f32 + 0.5) / size as f32 * 2. - 1.;
                let direction = match face {
                    0 => Vec3::new(1., -v, -u),
                    1 => Vec3::new(-1., -v, u),
                    2 => Vec3::new(u, 1., v),
                    3 => Vec3::new(u, -1., -v),
                    4 => Vec3::new(u, -v, 1.),
                    _ => Vec3::new(-u, -v, -1.),
                }
                .normalize();
                let color = if direction.y >= 0. {
                    sky.lerp(Vec3::splat(sky.max_element()), 1. - direction.y) * 0.8
                } else {
                    sky * (0.12 + 0.2 * (1. + direction.y))
                };
                pixels.extend(
                    color
                        .to_array()
                        .map(|value| (value.clamp(0., 1.) * 255.).round() as u8),
                );
                pixels.push(255);
            }
        }
    }
    let mut image = Image::new(
        Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 6,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    image.texture_view_descriptor = Some(TextureViewDescriptor {
        dimension: Some(TextureViewDimension::Cube),
        ..default()
    });
    let handle = images.add(image);
    for (camera, _) in &cameras {
        commands
            .entity(camera)
            .insert(GeneratedEnvironmentMapLight {
                environment_map: handle.clone(),
                intensity: sun.ambient * 8.,
                ..default()
            });
    }
    *cached = Some((step, handle));
}
