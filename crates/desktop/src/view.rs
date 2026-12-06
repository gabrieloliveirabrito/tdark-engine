use crate::{state::EditorState, ui};
use bevy::{
    asset::RenderAssetUsages,
    audio::Volume,
    camera::{RenderTarget, visibility::RenderLayers},
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
    window::{MonitorSelection, PrimaryWindow, WindowMode},
};
use bevy_egui::{
    EguiContexts, EguiGlobalSettings, EguiTextureHandle, EguiUserTextures, PrimaryEguiContext,
};
use std::{
    collections::{BTreeMap, HashMap},
    time::Duration,
};
use tdark_core::{
    audio::AudioBus,
    geometry::MeshData,
    io,
    navigation::NavMesh,
    physics::{Physics, QueryOptions},
    scene::{Perspective, Primitive},
    simulation::InputFrame,
    terrain::{TerrainBake, TileId},
};

#[derive(Component)]
pub struct SceneCamera;
#[derive(Component)]
pub struct SunLight;
#[derive(Component)]
pub struct ObjectId;
#[derive(Component)]
pub struct TerrainTag;
#[derive(Component)]
pub struct TerrainTileId(pub TileId);
#[derive(Component)]
pub(crate) struct AudioMix {
    bus: AudioBus,
    source_volume: f32,
}
#[derive(Component)]
pub(crate) struct AnimationToPlay {
    source_id: u64,
    graph: Handle<AnimationGraph>,
    index: AnimationNodeIndex,
    clip: usize,
}
#[derive(Resource, Default)]
pub struct RenderCache {
    editor_target: Option<Handle<Image>>,
    overlay_target: Option<Handle<Image>>,
    meshes: HashMap<(Primitive, u32), Handle<Mesh>>,
    pub(crate) objects: HashMap<u64, (Entity, String)>,
    terrain: TerrainBake,
    terrain_entities: BTreeMap<TileId, (Entity, u64)>,
    terrain_material: Option<Handle<StandardMaterial>>,
    nav: Option<NavMesh>,
    queries: Option<Physics>,
    query_signature: String,
    materials: HashMap<String, Handle<StandardMaterial>>,
    pub scene_count: usize,
}
fn mesh(data: MeshData) -> Mesh {
    let mut m = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    m.insert_attribute(Mesh::ATTRIBUTE_POSITION, data.positions);
    m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, data.normals);
    m.insert_attribute(Mesh::ATTRIBUTE_UV_0, data.uvs);
    m.insert_attribute(Mesh::ATTRIBUTE_TANGENT, data.tangents);
    m.insert_attribute(Mesh::ATTRIBUTE_COLOR, data.colors);
    m.insert_indices(Indices::U32(data.indices));
    m
}
pub fn setup(
    mut commands: Commands,
    mut settings: ResMut<EguiGlobalSettings>,
    mut state: ResMut<EditorState>,
    mut cache: ResMut<RenderCache>,
    mut images: ResMut<Assets<Image>>,
    mut textures: ResMut<EguiUserTextures>,
) {
    settings.auto_create_primary_context = false;
    let editor_target = if !state.standalone && !state.launcher {
        let image = Image::new_target_texture(
            1280,
            720,
            bevy::render::render_resource::TextureFormat::Bgra8UnormSrgb,
            None,
        );
        let handle = images.add(image);
        state.viewport_texture =
            Some(textures.add_image(EguiTextureHandle::Strong(handle.clone())));
        cache.editor_target = Some(handle.clone());
        Some(handle)
    } else {
        None
    };
    let mut camera = commands.spawn((
        Camera3d::default(),
        Camera {
            is_active: !state.launcher,
            order: if editor_target.is_some() { -2 } else { 0 },
            ..default()
        },
        bevy::camera::Hdr,
        SceneCamera,
        Transform::from_xyz(12., 10., 16.).looking_at(Vec3::ZERO, Vec3::Y),
        SpatialListener::new(0.2),
        DistanceFog {
            color: Color::srgb(0.3, 0.4, 0.5),
            falloff: FogFalloff::Linear {
                start: 25.,
                end: 70.,
            },
            ..default()
        },
    ));
    if let Some(target) = editor_target {
        camera.insert(RenderTarget::Image(target.into()));
        let overlay = images.add(Image::new_target_texture(
            1280,
            720,
            bevy::render::render_resource::TextureFormat::Bgra8UnormSrgb,
            None,
        ));
        state.viewport_overlay_texture =
            Some(textures.add_image(EguiTextureHandle::Strong(overlay.clone())));
        cache.overlay_target = Some(overlay.clone());
        commands.spawn((
            Camera3d::default(),
            Camera {
                order: -1,
                clear_color: ClearColorConfig::Custom(Color::NONE),
                ..default()
            },
            RenderTarget::Image(overlay.into()),
            crate::selection::SelectionCamera,
            RenderLayers::layer(crate::selection::LAYER),
            bevy::render::view::Msaa::Off,
            Transform::default(),
        ));
    }
    commands.spawn((
        Camera2d,
        PrimaryEguiContext,
        Camera {
            order: 1,
            output_mode: bevy::camera::CameraOutputMode::Write {
                blend_state: Some(bevy::render::render_resource::BlendState::ALPHA_BLENDING),
                clear_color: ClearColorConfig::None,
            },
            clear_color: ClearColorConfig::Custom(Color::NONE),
            ..default()
        },
        RenderLayers::none(),
    ));
    commands.spawn((
        DirectionalLight {
            illuminance: 18000.,
            shadow_maps_enabled: true,
            ..default()
        },
        SunLight,
        Transform::from_xyz(8., 16., 7.).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.insert_resource(GlobalAmbientLight {
        color: Color::WHITE,
        brightness: 210.,
        ..default()
    });
}
pub fn interface(
    timings: Res<crate::diagnostics::CpuTimings>,
    mut contexts: EguiContexts,
    mut state: ResMut<EditorState>,
    window: Single<&Window, With<PrimaryWindow>>,
    cache: Res<RenderCache>,
    mut images: ResMut<Assets<Image>>,
    graphics: Res<crate::graphics::GraphicsStatus>,
) -> Result {
    let _timer = timings.measure("interface");
    state.editor_backend = graphics.backend.clone();
    state.graphics_status = if state.game_view {
        state
            .preview
            .as_ref()
            .map(|p| p.status.clone())
            .unwrap_or_else(|| graphics.clone())
    } else {
        graphics.clone()
    };
    if let Some(nav) = &cache.nav {
        state.navigation_summary = (nav.polygon_count(), nav.tiles.len(), nav.last_rebuilt.len());
    }
    let ctx = contexts.ctx_mut()?;
    if state.launcher {
        crate::projects::show(&mut state, ctx);
    } else if state.standalone {
        ui::runtime_ui(&mut state, ctx);
    } else {
        ui::editor_ui(&mut state, ctx);
    }
    if !state.standalone {
        ui::fps_corner(&state, ctx);
    }
    let rect = state.viewport;
    let scale = window.scale_factor();
    if rect.is_positive() {
        let size = bevy::render::render_resource::Extent3d {
            width: (rect.width() * scale).max(1.) as u32,
            height: (rect.height() * scale).max(1.) as u32,
            depth_or_array_layers: 1,
        };
        for handle in [cache.editor_target.as_ref(), cache.overlay_target.as_ref()]
            .into_iter()
            .flatten()
        {
            if let Some(mut image) = images.get_mut(handle)
                && image.texture_descriptor.size != size
            {
                image.resize(size);
            }
        }
    }
    Ok(())
}
#[allow(clippy::too_many_arguments)]
pub fn sync_scene(
    timings: Res<crate::diagnostics::CpuTimings>,
    mut commands: Commands,
    state: Res<EditorState>,
    mut cache: ResMut<RenderCache>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut transforms: Query<&mut Transform, With<ObjectId>>,
    mut visibility: Query<&mut Visibility, With<ObjectId>>,
    assets: Res<AssetServer>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
) {
    let _timer = timings.measure("sync_scene");
    if state.launcher {
        return;
    }
    let scene = state.active_scene();
    let ids = scene
        .entities
        .iter()
        .filter(|e| scene.enabled_in_hierarchy(e.id))
        .map(|e| e.id)
        .collect::<Vec<_>>();
    let removed = cache
        .objects
        .keys()
        .filter(|id| !ids.contains(id))
        .copied()
        .collect::<Vec<_>>();
    for id in removed {
        if let Some((entity, _)) = cache.objects.remove(&id) {
            commands.entity(entity).despawn();
        }
    }
    for e in &scene.entities {
        if !scene.enabled_in_hierarchy(e.id) {
            continue;
        }
        let signature = format!(
            "{:?}:{:?}:{:?}:{:?}:{:?}:{}",
            e.mesh,
            e.gltf_asset,
            e.lighting,
            e.audio,
            e.animator.as_ref().map(|animator| &animator.asset),
            e.ragdoll.as_ref().is_some_and(|r| r.enabled)
        );
        let signature = format!("{signature}:{:?}", e.surface_mesh);
        let visible = if state.render_visible(e.id) {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if cache
            .objects
            .get(&e.id)
            .is_some_and(|(_, s)| *s != signature)
        {
            let old = cache.objects.remove(&e.id).unwrap();
            commands.entity(old.0).despawn();
        }
        let transform = Transform::from_matrix(state.render_matrix(e.id));
        if let Some((entity, _)) = cache.objects.get(&e.id) {
            if let Ok(mut t) = transforms.get_mut(*entity) {
                t.set_if_neq(transform);
            }
            if let Ok(mut current) = visibility.get_mut(*entity) {
                current.set_if_neq(visible);
            }
            continue;
        }
        let entity = if let Some(surface) = e.surface_mesh.as_ref().filter(|surface| surface.render)
        {
            let material = materials.add(StandardMaterial {
                base_color: Color::srgb(
                    surface.material.tint[0],
                    surface.material.tint[1],
                    surface.material.tint[2],
                ),
                base_color_texture: (!surface.material.base_color.is_empty())
                    .then(|| assets.load(surface.material.base_color.clone())),
                normal_map_texture: (!surface.material.normal.is_empty())
                    .then(|| assets.load(surface.material.normal.clone())),
                cull_mode: None,
                double_sided: true,
                perceptual_roughness: 0.9,
                ..default()
            });
            commands
                .spawn((
                    Mesh3d(meshes.add(crate::foliage::surface_mesh(surface))),
                    MeshMaterial3d(material),
                    transform,
                    ObjectId,
                ))
                .id()
        } else if let Some(r) = &e.mesh {
            let key = (r.primitive, r.tessellation);
            let handle = cache
                .meshes
                .entry(key)
                .or_insert_with(|| {
                    meshes.add(mesh(MeshData::primitive(r.primitive, r.tessellation)))
                })
                .clone();
            let color_key = format!(
                "{:?}:{}:{}:{:?}",
                r.color, r.metallic, r.roughness, r.emissive
            );
            let material = cache
                .materials
                .entry(color_key)
                .or_insert_with(|| {
                    materials.add(StandardMaterial {
                        base_color: Color::srgb(r.color[0], r.color[1], r.color[2]),
                        metallic: r.metallic,
                        perceptual_roughness: r.roughness,
                        emissive: LinearRgba::new(r.emissive[0], r.emissive[1], r.emissive[2], 1.),
                        ..default()
                    })
                })
                .clone();
            commands
                .spawn((
                    Mesh3d(handle),
                    MeshMaterial3d(material),
                    transform,
                    ObjectId,
                ))
                .id()
        } else if let Some(path) = &e.gltf_asset {
            commands
                .spawn((
                    WorldAssetRoot(assets.load(format!("{path}#Scene0"))),
                    transform,
                    ObjectId,
                ))
                .observe(play_animation_when_ready)
                .id()
        } else if e.lighting.is_some() || e.audio.is_some() || e.reflection_probe.is_some() {
            commands.spawn((transform, ObjectId)).id()
        } else {
            continue;
        };
        commands.entity(entity).insert(visible);
        if let Some(light) = &e.lighting {
            let color = Color::srgb(light.color[0], light.color[1], light.color[2]);
            if light.directional {
                commands.entity(entity).insert(DirectionalLight {
                    color,
                    illuminance: light.intensity,
                    shadow_maps_enabled: light.shadows,
                    ..default()
                });
            } else {
                commands.entity(entity).insert(PointLight {
                    color,
                    intensity: light.intensity,
                    range: light.range,
                    shadow_maps_enabled: light.shadows,
                    ..default()
                });
            }
        }
        if let Some(anim) = &e.animator
            && !e.ragdoll.as_ref().is_some_and(|r| r.enabled)
        {
            let (graph, index) = AnimationGraph::from_clip(
                assets.load(format!("{}#Animation{}", anim.asset, anim.clip)),
            );
            commands.entity(entity).insert(AnimationToPlay {
                source_id: e.id,
                graph: graphs.add(graph),
                index,
                clip: anim.clip,
            });
        }
        if e.ragdoll.is_some() {
            commands.entity(entity).insert(crate::rig::RigRoot(e.id));
        }
        if let Some(source) = &e.audio
            && !state.render_worker
            && source.looping
            && !source.path.is_empty()
        {
            let path = source
                .path
                .strip_prefix("assets/")
                .unwrap_or(&source.path)
                .to_string();
            let volume = state
                .settings
                .current
                .volumes
                .gain(source.bus, source.volume);
            commands.entity(entity).with_children(|parent| {
                parent.spawn((
                    AudioPlayer::new(assets.load(path)),
                    AudioMix {
                        bus: source.bus,
                        source_volume: source.volume,
                    },
                    PlaybackSettings::LOOP
                        .with_spatial(source.spatial)
                        .with_volume(Volume::Linear(volume)),
                    Transform::default(),
                ));
            });
        }
        cache.objects.insert(e.id, (entity, signature));
    }
    let changes = cache.terrain.update(&scene.terrain);
    for id in changes.removed.iter().chain(&changes.rebuilt) {
        if let Some((entity, _)) = cache.terrain_entities.remove(id) {
            commands.entity(entity).despawn();
        }
    }
    let terrain_material = cache
        .terrain_material
        .get_or_insert_with(|| {
            materials.add(StandardMaterial {
                base_color: Color::WHITE,
                perceptual_roughness: 0.9,
                ..default()
            })
        })
        .clone();
    for id in changes.rebuilt {
        let tile = &cache.terrain.tiles[&id];
        let generation = tile.generation;
        let m = meshes.add(mesh(MeshData::terrain_tile(&scene.terrain, tile)));
        let entity = commands
            .spawn((
                Mesh3d(m),
                MeshMaterial3d(terrain_material.clone()),
                Transform::default(),
                TerrainTag,
                TerrainTileId(id),
            ))
            .id();
        cache.terrain_entities.insert(id, (entity, generation));
    }
    let signature = scene
        .entities
        .iter()
        .filter(|e| e.collider.is_some() || e.ragdoll.is_some())
        .map(|e| {
            let (world_scale, _, _) = state.render_matrix(e.id).to_scale_rotation_translation();
            let scale = if e.parent.is_none() {
                e.transform.scale
            } else {
                (world_scale * 10000.).round() / 10000.
            };
            format!(
                "{}:{}:{:?}:{:?}:{:?}:{:?}:{:?}:{:?}",
                e.id,
                e.enabled,
                e.body,
                e.collider,
                e.collider_dimensions(),
                scale,
                e.ragdoll.as_ref().map(|r| (&r.setup, r.enabled)),
                e.surface_mesh,
            )
        })
        .collect::<String>();
    if cache.query_signature != signature || cache.queries.is_none() {
        cache.queries = Some(Physics::new(scene));
        cache.query_signature = signature;
    }
    if let Some(queries) = &mut cache.queries {
        queries.sync_query_poses(scene, |id| state.render_matrix(id));
    }
    if cache.nav.is_none() {
        cache.nav = Some(NavMesh::build(scene));
    }
    let RenderCache { nav, terrain, .. } = &mut *cache;
    if let Some(nav) = nav {
        nav.update(scene, terrain);
    }
    cache.scene_count = cache.meshes.len();
    cache.meshes.retain(|(kind, tess), _| {
        scene.entities.iter().any(|e| {
            e.enabled
                && e.mesh
                    .as_ref()
                    .is_some_and(|m| m.primitive == *kind && m.tessellation == *tess)
        })
    });
    cache.materials.retain(|key, _| {
        scene.entities.iter().any(|e| {
            e.enabled
                && e.mesh.as_ref().is_some_and(|m| {
                    format!(
                        "{:?}:{}:{}:{:?}",
                        m.color, m.metallic, m.roughness, m.emissive
                    ) == *key
                })
        })
    });
}
#[allow(clippy::too_many_arguments)] // Bevy system parameters are independent resources.
pub fn update(
    timings: Res<crate::diagnostics::CpuTimings>,
    mut commands: Commands,
    mut state: ResMut<EditorState>,
    time: Res<Time>,
    real_time: Res<Time<Real>>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut wheel: MessageReader<bevy::input::mouse::MouseWheel>,
    mut motion: MessageReader<bevy::input::mouse::MouseMotion>,
    window: Single<(&Window, &mut bevy::window::CursorOptions), With<PrimaryWindow>>,
    cameras: Query<(&Camera, &GlobalTransform), With<SceneCamera>>,
    mut exit: MessageWriter<AppExit>,
    mut stats: Local<(f32, sysinfo::System)>,
    cache: Res<RenderCache>,
    assets: Res<AssetServer>,
    mut contexts: EguiContexts,
) {
    let _timer = timings.measure("update");
    let (window, mut cursor_options) = window.into_inner();
    let dt = time.delta_secs().min(0.25);
    state.elapsed += dt;
    crate::projects::poll_build(&mut state);
    {
        let _timer = timings.measure("code_watch");
        crate::projects::watch_code(&mut state);
    }
    crate::preview::poll(&mut state);
    if state.render_worker {
        return;
    }
    state.cpu_ms = real_time.delta_secs() * 1000.;
    let ms = state.cpu_ms;
    if ms.is_finite() && ms > 0. {
        state.frame_times.push_back(ms);
        if state.frame_times.len() > 600 {
            state.frame_times.pop_front();
        }
    }
    if state.launcher {
        if state.auto_capture && state.elapsed > 3. && state.capture_index == 0 {
            state.capture("inicio-projetos");
        }
        if let Some(path) = state.capture.take() {
            if let Some(parent) = std::path::Path::new(&path).parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(path));
        }
        if state.exit_requested || (state.auto_capture && state.elapsed > 5.) {
            exit.write(AppExit::Success);
        }
        return;
    }
    stats.0 += dt;
    if stats.0 > 1. {
        stats.0 = 0.;
        stats.1.refresh_processes(
            sysinfo::ProcessesToUpdate::Some(&[sysinfo::Pid::from_u32(std::process::id())]),
            true,
        );
        state.memory = stats
            .1
            .process(sysinfo::Pid::from_u32(std::process::id()))
            .map(|p| p.memory())
            .unwrap_or(0);
    }
    // Confirmation deadlines must expire even when virtual time is paused or a
    // long frame is clamped by Bevy's simulation clock.
    state.settings.tick(real_time.delta());
    let control = window.focused
        && (keys.pressed(KeyCode::ControlLeft) || keys.pressed(KeyCode::ControlRight));
    let alt = window.focused && (keys.pressed(KeyCode::AltLeft) || keys.pressed(KeyCode::AltRight));
    if keys.just_pressed(KeyCode::F9) {
        state.capture("manual");
    }
    if keys.just_pressed(KeyCode::F5) && !state.standalone {
        if state.session.is_some() {
            state.stop();
        } else {
            state.start();
        }
    }
    if keys.just_pressed(KeyCode::F6)
        && let Some(s) = &mut state.session
    {
        s.paused = !s.paused;
    }
    if control && keys.just_pressed(KeyCode::KeyS) {
        state.save();
    }
    if control && keys.just_pressed(KeyCode::KeyN) {
        state.new_scene();
    }
    if control && keys.just_pressed(KeyCode::KeyZ) && state.session.is_none() {
        let EditorState { history, scene, .. } = &mut *state;
        history.undo(scene);
    }
    if control && keys.just_pressed(KeyCode::KeyY) && state.session.is_none() {
        let EditorState { history, scene, .. } = &mut *state;
        history.redo(scene);
    }
    if alt && keys.pressed(KeyCode::ShiftLeft) && keys.just_pressed(KeyCode::F3) {
        state.metrics_open = !state.metrics_open;
    }
    if alt && keys.just_pressed(KeyCode::Enter) {
        let mut draft = state.settings.current.clone();
        draft.window = if draft.window == tdark_core::settings::WindowMode::Windowed {
            tdark_core::settings::WindowMode::Borderless
        } else {
            tdark_core::settings::WindowMode::Windowed
        };
        let _ = state
            .settings
            .apply_with_timeout(draft, Duration::from_secs(15));
    }
    if keys.just_pressed(KeyCode::Escape) {
        if state.pointer_captured {
            state.pointer_captured = false;
        } else if state.standalone {
            state.settings_open = !state.settings_open;
        }
    }
    let ui_blocks_game = state.utility_window_open()
        || contexts
            .ctx_mut()
            .is_ok_and(|ctx| ctx.egui_wants_keyboard_input());
    let hovering = window.cursor_position().is_some_and(|p| {
        let position = bevy_egui::egui::pos2(p.x, p.y);
        state.viewport.contains(position)
            && contexts
                .ctx_mut()
                .is_ok_and(|ctx| ctx.layer_id_at(position) == Some(state.viewport_layer))
    });
    let running_game = state.standalone || (state.game_view && state.session.is_some());
    let captured_before = state.pointer_captured;
    if running_game && hovering && mouse.just_pressed(MouseButton::Left) && !ui_blocks_game {
        state.pointer_captured = true;
    }
    if !running_game || ui_blocks_game || !window.focused {
        state.pointer_captured = false;
    }
    cursor_options.visible = !state.pointer_captured;
    cursor_options.grab_mode = if state.pointer_captured {
        if cfg!(windows) {
            bevy::window::CursorGrabMode::Confined
        } else {
            bevy::window::CursorGrabMode::Locked
        }
    } else {
        bevy::window::CursorGrabMode::None
    };
    for event in motion.read() {
        // Ignore travel into the viewport on the click that captures the mouse.
        if state.pointer_captured && !captured_before {
            continue;
        }
        if running_game
            && (state.pointer_captured || (hovering && mouse.pressed(MouseButton::Right)))
        {
            state.game_yaw -= event.delta.x * 0.003;
            state.game_pitch = (state.game_pitch + event.delta.y * 0.003).clamp(-1.45, 1.45);
        } else if mouse.pressed(MouseButton::Right) && hovering {
            state.yaw -= event.delta.x * 0.005;
            state.pitch = (state.pitch + event.delta.y * 0.005).clamp(-0.1, 1.45);
        }
    }
    for event in wheel.read() {
        if hovering {
            state.distance = (state.distance - event.y).clamp(2., 60.);
        }
    }
    let movement = state
        .project
        .actions
        .get("Move")
        .map(String::as_str)
        .unwrap_or("WASD")
        .chars()
        .map(|c| key_code(&c.to_string()))
        .collect::<Vec<_>>();
    let held = |index: usize| {
        movement
            .get(index)
            .copied()
            .flatten()
            .is_some_and(|key| keys.pressed(key))
    };
    let mut direction = Vec3::ZERO;
    if held(0) {
        direction.z -= 1.;
    }
    if held(2) && !control {
        direction.z += 1.;
    }
    if held(1) {
        direction.x -= 1.;
    }
    if held(3) {
        direction.x += 1.;
    }
    let direction = Quat::from_rotation_y(if running_game {
        state.game_yaw
    } else {
        state.yaw
    }) * direction.normalize_or_zero();
    if !state.game_view && !state.standalone && mouse.pressed(MouseButton::Right) && hovering {
        state.focus += direction * dt * 10.;
    }
    if keys.just_pressed(KeyCode::KeyF)
        && let Some(e) = state
            .selected
            .and_then(|id| state.active_scene().entity(id))
    {
        state.focus = state.active_scene().world_position(e.id);
        state.distance = 8.;
    }
    if action_pressed(&keys, &state, "ToggleCameraPerspective") {
        let mode = state
            .active_scene()
            .entities
            .iter()
            .find_map(|e| e.camera.as_ref())
            .map(|c| c.mode);
        if mode == Some(Perspective::Toggle) {
            state.third_person = !state.third_person;
        }
    }
    let manipulating = handle_gizmo(&mut state, &mouse, &keys, &window, &cameras, hovering);
    if hovering
        && !manipulating
        && mouse.just_pressed(MouseButton::Left)
        && state.session.is_none()
        && !state.standalone
        && !state.terrain_tool
        && let (Some(cursor), Ok((camera, global))) = (window.cursor_position(), cameras.single())
        && let Ok(ray) = camera.viewport_to_world(global, scene_cursor(&state, &window, cursor))
        && let Some(hit) = cache.queries.as_ref().and_then(|physics| {
            physics.raycast(ray.origin, *ray.direction, 200., QueryOptions::default())
        })
    {
        if state.terrain_tool && hit.entity == 0 {
            state.checkpoint();
            let amount = state.brush_strength
                * if keys.pressed(KeyCode::ShiftLeft) {
                    -1.
                } else {
                    1.
                };
            let radius = state.brush_radius;
            state.scene.terrain.sculpt(hit.point, radius, amount);
            state.dirty = true;
        } else if hit.entity != 0 {
            state.selected = Some(hit.entity);
            state.inspector_tab = 0;
        }
    }
    state.sequence += 1;
    let game_input =
        running_game && !ui_blocks_game && (state.pointer_captured || hovering || state.standalone);
    if game_input {
        let bindings = state.project.actions.clone();
        for (action, binding) in bindings {
            let pressed = match binding.as_str() {
                "MouseLeft" => hovering && mouse.just_pressed(MouseButton::Left),
                "MouseRight" => hovering && mouse.just_pressed(MouseButton::Right),
                _ => key_code(&binding).is_some_and(|key| keys.just_pressed(key)),
            };
            if pressed {
                *state.action_serials.entry(action).or_default() += 1;
            }
        }
    }
    if game_input && (state.session.is_some() || state.standalone) {
        if action_pressed(&keys, &state, "Jump") {
            state.jump_serial += 1;
        }
        if action_pressed(&keys, &state, "Interact") {
            state.interact_serial += 1;
        }
    }
    let paused = state.session.as_ref().is_some_and(|s| s.paused) || state.settings_open;
    let mut input = InputFrame {
        aim_ray: if running_game && state.preview.is_some() {
            state.preview_aim_ray.clone()
        } else if running_game {
            cameras.single().ok().and_then(|(camera, transform)| {
                let center = state.viewport.center();
                camera
                    .viewport_to_world(
                        transform,
                        scene_cursor(&state, &window, Vec2::new(center.x, center.y)),
                    )
                    .ok()
                    .map(|ray| tdark_core::simulation::InputRay {
                        origin: transform.translation(),
                        direction: *ray.direction,
                    })
            })
        } else {
            None
        },
        actions: state.action_serials.clone(),
        direction: if game_input { direction } else { Vec3::ZERO },
        look_direction: Quat::from_euler(EulerRot::YXZ, state.game_yaw, -state.game_pitch, 0.)
            * Vec3::NEG_Z,
        jump: game_input && action_pressed(&keys, &state, "Jump"),
        interact: game_input && action_pressed(&keys, &state, "Interact"),
        paused,
        sequence: state.sequence,
        jump_serial: state.jump_serial,
        interact_serial: state.interact_serial,
        acknowledged_footstep: state.last_footstep_sequence,
        ..Default::default()
    };
    if state.auto_capture && state.screenshot_stage == 5 && state.elapsed < 32. {
        input.direction = Vec3::X;
    }
    if state.standalone && state.session.is_none() {
        if let Some(mut sim) = state.simulation.take() {
            sim.advance(dt, &input);
            state.live = Some(sim.snapshot());
            state.simulation = Some(sim);
        }
    } else {
        state.poll(&input, dt);
    }
    let mut last_footstep = state.last_footstep_sequence;
    if let Some(live) = &state.live {
        for event in &live.footstep_events {
            if event.sequence > last_footstep {
                last_footstep = event.sequence;
                // An interrupted renderer must not play a backlog of stale sounds.
                if live.metrics.tick.saturating_sub(event.tick) > 120 {
                    continue;
                }
                let path = event
                    .sample
                    .strip_prefix("assets/")
                    .unwrap_or(&event.sample);
                commands.spawn((
                    AudioPlayer::new(assets.load(path.to_string())),
                    AudioMix {
                        bus: AudioBus::Footsteps,
                        source_volume: event.volume,
                    },
                    PlaybackSettings::DESPAWN
                        .with_spatial(true)
                        .with_volume(Volume::Linear(
                            state
                                .settings
                                .current
                                .volumes
                                .gain(AudioBus::Footsteps, event.volume),
                        )),
                    Transform::from_translation(event.position),
                    GlobalTransform::default(),
                ));
            }
        }
    }
    state.last_footstep_sequence = last_footstep;
    if state.auto_capture {
        tour(&mut state, &mut exit);
    }
    if state
        .capture_after
        .as_ref()
        .is_some_and(|(at, _)| state.elapsed >= *at)
    {
        let (_, label) = state.capture_after.take().unwrap();
        state.capture(&label);
    }
    if let Some(path) = state.capture.take() {
        if let Some(parent) = std::path::Path::new(&path).parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(path));
    }
}
fn tour(state: &mut EditorState, exit: &mut MessageWriter<AppExit>) {
    let target = (state.screenshot_stage + 1) as f32 * 6.;
    if state.elapsed < target {
        return;
    }
    match state.screenshot_stage {
        0 => {
            state.selected = None;
            let _ = state.scene.environment.set_time("12:00");
        }
        1 => {
            state.selected = state
                .scene
                .entities
                .iter()
                .find(|e| e.name == "Cubo")
                .map(|e| e.id);
        }
        2 => {
            state.environment_open = true;
            let _ = state.scene.environment.set_time("06:00");
        }
        3 => {
            let _ = state.scene.environment.set_time("00:00");
        }
        4 => {
            state.environment_open = false;
            let _ = state.scene.environment.set_time("12:00");
            state.start();
            state.metrics_open = true;
        }
        5 => {
            if let Some(s) = &mut state.session {
                s.paused = true;
            }
        }
        6 => {
            state.navigation_debug = true;
        }
        7 => {
            state.navigation_debug = false;
            state.metrics_open = false;
            state.selected = state
                .active_scene()
                .entities
                .iter()
                .find(|e| e.name == "Living")
                .map(|e| e.id);
        }
        8 => {
            let mut intervals = state.frame_times.iter().copied().collect::<Vec<_>>();
            intervals.sort_by(|a, b| a.total_cmp(b));
            let mean = intervals.iter().sum::<f32>() / intervals.len().max(1) as f32;
            let p99 = intervals
                .get((intervals.len() as f32 * 0.99) as usize)
                .copied();
            let report = serde_json::json!({"version":"0.1.0","profile":if cfg!(debug_assertions){"debug"}else{"release"},"os":std::env::consts::OS,"renderer":"Vulkan","editor_pid":std::process::id(),"runtime_pid":state.session.as_ref().map(|_|std::process::id()),"runtime_metrics":state.live.as_ref().map(|s|&s.metrics),"player_position":state.live.as_ref().and_then(|s|s.scene.entities.iter().find(|e|e.name=="Living")).map(|e|e.transform.position),"editor_memory_bytes":state.memory,"mean_frame_interval_ms":mean,"p99_frame_interval_ms":p99,"fps_presented":null,"captures":state.capture_index,"note":"Real GPU render tour; mixed editor/play samples, not a controlled benchmark; no RT/DLSS/FG validation"});
            let _ = io::atomic_write(&state.capture_directory.join("tour-report.json"), &report);
            state.stop();
        }
        _ => {
            exit.write(AppExit::Success);
        }
    }
    let label = match state.screenshot_stage {
        0 => Some("sandbox-inicial"),
        1 => Some("inspector-primitivas"),
        2 => Some("amanhecer"),
        3 => Some("noite"),
        4 => Some("play-dentro-do-editor"),
        5 => Some("play-pausado-metricas"),
        6 => Some("navmesh-rotas"),
        7 => Some("passos-superficies"),
        _ => None,
    };
    if let Some(label) = label {
        state.capture_after = Some((state.elapsed + 1., label.into()));
    }
    state.screenshot_stage += 1;
}
#[allow(clippy::type_complexity, clippy::too_many_arguments)] // Disjoint Bevy camera/light resources.
pub fn camera(
    state: Res<EditorState>,
    mut cameras: Query<
        (
            &mut Transform,
            &mut Camera,
            &mut Projection,
            &mut DistanceFog,
        ),
        With<SceneCamera>,
    >,
    mut sun: Query<(&mut Transform, &mut DirectionalLight), (With<SunLight>, Without<SceneCamera>)>,
    mut ambient: ResMut<GlobalAmbientLight>,
    mut clear: ResMut<ClearColor>,
    mut window: Single<&mut Window, With<PrimaryWindow>>,
    mut applied: Local<Option<(u32, u32, bool)>>,
    cache: Res<RenderCache>,
) {
    if state.launcher {
        return;
    }
    let env = state.active_scene().environment.sun();
    clear.0 = Color::srgb(env.sky[0], env.sky[1], env.sky[2]);
    ambient.brightness = env.ambient;
    for (mut t, mut light) in &mut sun {
        t.set_if_neq(
            Transform::from_translation(-env.direction * 20.).looking_at(Vec3::ZERO, Vec3::Y),
        );
        light.illuminance = env.illuminance;
        light.color = Color::srgb(env.color[0], env.color[1], env.color[2]);
        light.shadow_maps_enabled = state.settings.current.shadows;
    }
    window.mode = if state.settings.current.window == tdark_core::settings::WindowMode::Borderless {
        WindowMode::BorderlessFullscreen(MonitorSelection::Current)
    } else {
        WindowMode::Windowed
    };
    let video = (
        state.settings.current.width,
        state.settings.current.height,
        state.settings.current.vsync,
    );
    if let Some(previous) = *applied
        && previous != video
    {
        window.resolution.set(video.0 as f32, video.1 as f32);
        window.present_mode = if video.2 {
            bevy::window::PresentMode::AutoVsync
        } else {
            bevy::window::PresentMode::AutoNoVsync
        };
    }
    *applied = Some(video);
    for (mut t, _, mut projection, mut fog) in &mut cameras {
        fog.color = clear.0;
        let side = state.active_scene().terrain.size as f32;
        fog.falloff = if side > 32. {
            FogFalloff::Linear {
                start: side * 0.75,
                end: side * 2.5,
            }
        } else {
            FogFalloff::Linear {
                start: 25.,
                end: 70.,
            }
        };
        let playing = state.game_view || state.standalone;
        if playing {
            if let Some(player) = state
                .active_scene()
                .entities
                .iter()
                .find(|e| e.camera.is_some())
            {
                let c = player.camera.as_ref().unwrap();
                let third = match c.mode {
                    Perspective::First => false,
                    Perspective::Third => true,
                    Perspective::Toggle => state.third_person,
                };
                let eye =
                    state.render_matrix(player.id).transform_point3(Vec3::ZERO) + Vec3::Y * 0.65;
                let forward =
                    Quat::from_euler(EulerRot::YXZ, state.game_yaw, -state.game_pitch, 0.)
                        * Vec3::NEG_Z;
                let desired = if third {
                    eye - forward * c.distance
                } else {
                    eye
                };
                let actual = if third {
                    let delta = desired - eye;
                    cache
                        .queries
                        .as_ref()
                        .and_then(|physics| {
                            physics.sweep(
                                eye,
                                delta,
                                delta.length(),
                                0.2,
                                0.,
                                QueryOptions {
                                    ignore: Some(player.id),
                                    ..Default::default()
                                },
                            )
                        })
                        .map(|h| eye + delta.normalize_or_zero() * (h.distance - 0.15).max(0.3))
                        .unwrap_or(desired)
                } else {
                    desired
                };
                t.set_if_neq(
                    Transform::from_translation(actual)
                        .looking_at(if third { eye } else { eye + forward }, Vec3::Y),
                );
                if let Projection::Perspective(p) = &mut *projection {
                    p.fov = c.fov.to_radians();
                }
            }
        } else {
            let offset = Vec3::new(
                state.yaw.sin() * state.pitch.cos(),
                state.pitch.sin(),
                state.yaw.cos() * state.pitch.cos(),
            ) * state.distance;
            t.set_if_neq(
                Transform::from_translation(state.focus + offset).looking_at(state.focus, Vec3::Y),
            );
        }
    }
}
pub fn gizmos(state: Res<EditorState>, cache: Res<RenderCache>, mut gizmos: Gizmos) {
    if state.standalone || state.launcher || state.game_view {
        return;
    }
    let color = Color::srgb(0.52, 0.84, 0.65);
    for entity in &state.active_scene().entities {
        if entity
            .gltf_asset
            .as_ref()
            .is_some_and(|asset| state.model_issues.contains_key(asset))
            && state.active_scene().enabled_in_hierarchy(entity.id)
        {
            let matrix = state.render_matrix(entity.id);
            let (_, rotation, position) = matrix.to_scale_rotation_translation();
            gizmos.cube(
                Transform::from_translation(position)
                    .with_rotation(rotation)
                    .with_scale(entity.dimensions()),
                Color::srgb(1., 0.05, 0.05),
            );
        }
    }
    if state.navigation_debug {
        if let Some(nav) = &cache.nav {
            for polygon in nav.polygons() {
                let p = polygon.vertices.map(|v| v + Vec3::Y * 0.025);
                for i in 0..3 {
                    gizmos.line(p[i], p[(i + 1) % 3], Color::srgb(0.1, 0.65, 0.95));
                }
            }
            let half = state.active_scene().terrain.size as f32 * 0.5;
            for tile in cache.terrain.tiles.values() {
                let a = tile.cells[0] as f32 - half;
                let b = tile.cells[1] as f32 - half;
                let c = tile.cells[2] as f32 - half;
                let d = tile.cells[3] as f32 - half;
                let corners = [
                    Vec3::new(a, state.active_scene().terrain.height(a, b) + 0.04, b),
                    Vec3::new(c, state.active_scene().terrain.height(c, b) + 0.04, b),
                    Vec3::new(c, state.active_scene().terrain.height(c, d) + 0.04, d),
                    Vec3::new(a, state.active_scene().terrain.height(a, d) + 0.04, d),
                ];
                for i in 0..4 {
                    gizmos.line(
                        corners[i],
                        corners[(i + 1) % 4],
                        Color::srgb(0.95, 0.6, 0.12),
                    );
                }
            }
        }
        if let Some(snapshot) = &state.live {
            for path in snapshot.routes.values() {
                for points in path.points.windows(2) {
                    gizmos.line(
                        points[0] + Vec3::Y * 0.1,
                        points[1] + Vec3::Y * 0.1,
                        Color::srgb(1., 0.25, 0.1),
                    );
                }
            }
        }
    }
    if let Some(e) = state
        .selected
        .and_then(|id| state.active_scene().entity(id))
    {
        let p = state.render_matrix(e.id).transform_point3(Vec3::ZERO);
        if e.mesh.is_some() && e.gltf_asset.is_none() {
            gizmos.primitive_3d(
                &Cuboid::from_size(e.dimensions() * 1.03),
                Isometry3d::new(
                    p,
                    state.render_matrix(e.id).to_scale_rotation_translation().1,
                ),
                color,
            );
        }
        gizmos.arrow(p, p + Vec3::X * 2., Color::srgb(0.9, 0.3, 0.3));
        gizmos.arrow(p, p + Vec3::Y * 2., Color::srgb(0.3, 0.9, 0.4));
        gizmos.arrow(p, p + Vec3::Z * 2., Color::srgb(0.3, 0.5, 0.95));
    }
    for e in &state.active_scene().entities {
        if e.spawn_point {
            gizmos.circle(
                Isometry3d::new(
                    e.transform.position,
                    Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
                ),
                0.6,
                color,
            );
        }
    }
}

fn play_animation_when_ready(
    ready: On<bevy::world_serialization::WorldInstanceReady>,
    mut commands: Commands,
    children: Query<&Children>,
    animations: Query<&AnimationToPlay>,
    mut players: Query<&mut AnimationPlayer>,
) {
    if let Ok(anim) = animations.get(ready.entity) {
        for child in children.iter_descendants(ready.entity) {
            if let Ok(mut player) = players.get_mut(child) {
                player.play(anim.index).set_speed(0.).repeat();
                commands
                    .entity(child)
                    .insert(AnimationGraphHandle(anim.graph.clone()));
            }
        }
    }
}
pub fn animation_pause(
    state: Res<EditorState>,
    mut roots: Query<(Entity, &mut AnimationToPlay)>,
    children: Query<&Children>,
    mut players: Query<&mut AnimationPlayer>,
    assets: Res<AssetServer>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
) {
    for (root, mut graph) in &mut roots {
        let Some(animator) = state
            .active_scene()
            .entity(graph.source_id)
            .and_then(|e| e.animator.as_ref())
        else {
            continue;
        };
        // Switching a clip must not despawn and reload the entire skinned model.
        let switched = graph.clip != animator.clip;
        if switched {
            let (next, index) = AnimationGraph::from_clip(
                assets.load(format!("{}#Animation{}", animator.asset, animator.clip)),
            );
            if let Some(mut current) = graphs.get_mut(&graph.graph) {
                *current = next;
            }
            graph.index = index;
            graph.clip = animator.clip;
        }
        let phase = state
            .live
            .as_ref()
            .and_then(|s| {
                s.animation_playback.get(&graph.source_id).map(|playback| {
                    let offset = if s.metrics.tick > 0 {
                        -f64::from(
                            tdark_core::physics::FIXED_DT
                                * animator.speed
                                * (1. - state.render_alpha()),
                        )
                    } else {
                        0.
                    };
                    playback.phase(offset)
                })
            })
            .unwrap_or(0.);
        for entity in std::iter::once(root).chain(children.iter_descendants(root)) {
            if let Ok(mut player) = players.get_mut(entity) {
                if switched {
                    player.stop_all();
                    player.play(graph.index).set_speed(0.).repeat();
                }
                if let Some(active) = player.animation_mut(graph.index) {
                    // The simulation owns both loop and one-shot time.
                    active.set_speed(0.).set_seek_time(phase);
                }
            }
        }
    }
}
pub fn audio_mixer(
    state: Res<EditorState>,
    mut sinks: Query<(
        &AudioMix,
        Option<&mut AudioSink>,
        Option<&mut SpatialAudioSink>,
    )>,
) {
    for (mix, sink, spatial) in &mut sinks {
        let gain = Volume::Linear(
            state
                .settings
                .current
                .volumes
                .gain(mix.bus, mix.source_volume),
        );
        if let Some(mut sink) = sink {
            sink.set_volume(gain);
        }
        if let Some(mut sink) = spatial {
            sink.set_volume(gain);
        }
    }
}

fn action_pressed(keys: &ButtonInput<KeyCode>, state: &EditorState, action: &str) -> bool {
    state
        .project
        .actions
        .get(action)
        .and_then(|key| key_code(key))
        .is_some_and(|key| keys.just_pressed(key))
}
pub fn apply_asset_drop(
    mut state: ResMut<EditorState>,
    window: Single<&Window, With<PrimaryWindow>>,
    cameras: Query<(&Camera, &GlobalTransform), With<SceneCamera>>,
    cache: Res<RenderCache>,
) {
    let Some((relative, cursor)) = state.pending_asset_drop.take() else {
        return;
    };
    let result = (|| -> Result<(), String> {
        let root = crate::asset_browser::root(&state.project_dir)
            .canonicalize()
            .map_err(|e| e.to_string())?;
        let source = root
            .join(&relative)
            .canonicalize()
            .map_err(|e| e.to_string())?;
        if !source.starts_with(&root) {
            return Err("Modelo fora de Assets".into());
        }
        let (camera, transform) = cameras.single().map_err(|e| e.to_string())?;
        let ray = camera
            .viewport_to_world(transform, scene_cursor(&state, &window, cursor))
            .map_err(|e| e.to_string())?;
        let position = cache
            .queries
            .as_ref()
            .and_then(|physics| {
                physics.raycast(ray.origin, *ray.direction, 1000., QueryOptions::default())
            })
            .map(|hit| hit.point)
            .unwrap_or_else(|| {
                let distance = if ray.direction.y.abs() > 0.001 {
                    -ray.origin.y / ray.direction.y
                } else {
                    5.
                };
                ray.origin + *ray.direction * distance.clamp(0., 1000.)
            });
        if relative.to_string_lossy().ends_with(".prefab.json") {
            let prefab: tdark_core::prefab::Prefab =
                io::read(&source).map_err(|error| error.to_string())?;
            state.checkpoint();
            let id = prefab.instantiate(
                state.active_scene_mut(),
                position,
                &relative.to_string_lossy(),
            )?;
            state.selected = Some(id);
            state.inspector_tab = 0;
            state.sequence += 1;
            state.send_edit();
            state.log("Prefab inserido com hierarquia e referências próprias");
            return Ok(());
        }
        let mut entity = tdark_core::scene::SceneEntity::primitive(Primitive::Cube, position);
        entity.name = relative
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        entity.mesh = None;
        entity.collider = None;
        entity.gltf_asset = Some(relative.to_string_lossy().replace('\\', "/"));
        state.checkpoint();
        state.selected = Some(entity.id);
        state.inspector_tab = 0;
        state.active_scene_mut().entities.push(entity);
        state.sequence += 1;
        state.send_edit();
        state.log("Modelo inserido na posição do arraste");
        Ok(())
    })();
    if let Err(error) = result {
        state.log(error);
    }
}

fn scene_cursor(state: &EditorState, window: &Window, cursor: Vec2) -> Vec2 {
    if state.standalone {
        cursor
    } else {
        (cursor - Vec2::new(state.viewport.left(), state.viewport.top())) * window.scale_factor()
    }
}

fn handle_gizmo(
    state: &mut EditorState,
    mouse: &ButtonInput<MouseButton>,
    keys: &ButtonInput<KeyCode>,
    window: &Window,
    cameras: &Query<(&Camera, &GlobalTransform), With<SceneCamera>>,
    hovering: bool,
) -> bool {
    if state.standalone || state.terrain_tool {
        return false;
    }
    let (Some(cursor), Ok((camera, global))) = (window.cursor_position(), cameras.single()) else {
        return false;
    };
    let cursor = scene_cursor(state, window, cursor);
    if mouse.just_pressed(MouseButton::Left)
        && hovering
        && let Some(id) = state.selected
    {
        let origin = state.active_scene().world_position(id);
        if let Ok(start) = camera.world_to_viewport(global, origin) {
            for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
                if let Ok(end) = camera.world_to_viewport(global, origin + axis * 2.) {
                    let line = end - start;
                    let t = (cursor - start).dot(line) / line.length_squared().max(0.001);
                    if (0.15..=1.15).contains(&t)
                        && cursor.distance(start + line * t.clamp(0., 1.))
                            < 9. * window.scale_factor()
                    {
                        state.checkpoint();
                        state.gizmo_drag = Some(crate::state::GizmoDrag {
                            entity: id,
                            axis,
                            origin,
                            mouse: cursor,
                        });
                        break;
                    }
                }
            }
        }
    }
    if let Some(drag) = state.gizmo_drag.take() {
        if mouse.pressed(MouseButton::Left) {
            if let (Ok(start), Ok(end)) = (
                camera.world_to_viewport(global, drag.origin),
                camera.world_to_viewport(global, drag.origin + drag.axis * 2.),
            ) {
                let line = end - start;
                let amount =
                    (cursor - drag.mouse).dot(line) / line.length_squared().max(0.001) * 2.;
                let mut world = drag.origin + drag.axis * amount;
                if keys.pressed(KeyCode::ControlLeft) {
                    world = world.round();
                }
                let parent = state
                    .active_scene()
                    .entity(drag.entity)
                    .and_then(|e| e.parent)
                    .map(|id| state.active_scene().world_matrix(id).inverse())
                    .unwrap_or(Mat4::IDENTITY);
                if let Some(e) = state
                    .active_scene_mut()
                    .entities
                    .iter_mut()
                    .find(|e| e.id == drag.entity)
                {
                    e.transform.position = parent.transform_point3(world);
                    state.sequence += 1;
                    state.send_edit();
                }
            }
            state.gizmo_drag = Some(drag);
        }
        return true;
    }
    false
}
fn key_code(name: &str) -> Option<KeyCode> {
    Some(match name.to_ascii_uppercase().as_str() {
        "A" => KeyCode::KeyA,
        "B" => KeyCode::KeyB,
        "C" => KeyCode::KeyC,
        "D" => KeyCode::KeyD,
        "E" => KeyCode::KeyE,
        "F" => KeyCode::KeyF,
        "G" => KeyCode::KeyG,
        "H" => KeyCode::KeyH,
        "I" => KeyCode::KeyI,
        "J" => KeyCode::KeyJ,
        "K" => KeyCode::KeyK,
        "L" => KeyCode::KeyL,
        "M" => KeyCode::KeyM,
        "N" => KeyCode::KeyN,
        "O" => KeyCode::KeyO,
        "P" => KeyCode::KeyP,
        "Q" => KeyCode::KeyQ,
        "R" => KeyCode::KeyR,
        "S" => KeyCode::KeyS,
        "T" => KeyCode::KeyT,
        "U" => KeyCode::KeyU,
        "V" => KeyCode::KeyV,
        "W" => KeyCode::KeyW,
        "X" => KeyCode::KeyX,
        "Y" => KeyCode::KeyY,
        "Z" => KeyCode::KeyZ,
        "SPACE" => KeyCode::Space,
        "ENTER" => KeyCode::Enter,
        "UP" => KeyCode::ArrowUp,
        "DOWN" => KeyCode::ArrowDown,
        "LEFT" => KeyCode::ArrowLeft,
        "RIGHT" => KeyCode::ArrowRight,
        _ => return None,
    })
}
