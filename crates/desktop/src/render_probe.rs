//! Opt-in capture protocol for the requested off-camera reflection comparison.
use crate::{graphics::GraphicsStatus, state::EditorState};
use bevy::prelude::*;
use std::time::Instant;
use tdark_core::graphics::{RayTracing, Reconstruction};

/// Opt-in review of the actual embedded game, renderer and scene-edit channel.
/// It never saves the temporary scene edits or changes project settings on disk.
#[derive(Resource)]
pub struct FpsReview {
    enabled: bool,
    stage: u8,
    since: Instant,
    started: Instant,
    origin: Vec3,
    shots: u32,
    observations: Vec<serde_json::Value>,
}
impl Default for FpsReview {
    fn default() -> Self {
        Self {
            enabled: std::env::args().any(|arg| arg == "--capture-fps-combat"),
            stage: 0,
            since: Instant::now(),
            started: Instant::now(),
            origin: Vec3::ZERO,
            shots: 0,
            observations: Vec::new(),
        }
    }
}
pub fn capture_fps(
    mut probe: ResMut<FpsReview>,
    mut state: ResMut<EditorState>,
    status: Res<GraphicsStatus>,
    mut exit: MessageWriter<AppExit>,
) {
    if !probe.enabled {
        return;
    }
    if probe.started.elapsed().as_secs_f32() > 120. {
        write_fps_report(&mut probe, &state, &status, false);
        exit.write(AppExit::error());
        return;
    }
    if probe.stage == 0 {
        if state.elapsed < 4. || state.game_module.is_none() || status.pipeline_health.pending > 0 {
            return;
        }
        state.scene.environment.automatic = false;
        state.scene.environment.minutes = 660.;
        let graphics = &mut state.settings.current.graphics;
        graphics.ray_tracing = RayTracing::Off;
        graphics.reconstruction = Reconstruction::Off;
        graphics.frame_generation = Reconstruction::Off;
        state.start();
        probe.stage = 1;
        probe.since = Instant::now();
        return;
    }
    let scene = state.active_scene();
    let Some(player) = scene
        .entities
        .iter()
        .find(|entity| entity.player_input.is_some())
    else {
        return;
    };
    let Some(enemy) = scene.entities.iter().find(|entity| {
        entity
            .class
            .as_ref()
            .is_some_and(|class| class.rust_type.ends_with("::soldier::Soldier"))
    }) else {
        return;
    };
    let player_id = player.id;
    let position = scene.world_position(player_id);
    let enemy_position = scene.world_position(enemy.id);
    let health = player.living.as_ref().map_or(0., |living| living.health);
    let enemy_health = enemy.living.as_ref().map_or(0., |living| living.health);
    let rig = scene
        .entities
        .iter()
        .find(|entity| entity.parent == Some(enemy.id) && entity.animator.is_some());
    let reloading = rig
        .and_then(|entity| entity.animator.as_ref())
        .is_some_and(|animator| animator.clip == 4);
    let tick = state
        .live
        .as_ref()
        .map_or(0, |snapshot| snapshot.metrics.tick);
    let recoveries = state
        .live
        .as_ref()
        .map_or(0, |snapshot| snapshot.metrics.boundary_recoveries);
    let seconds = probe.since.elapsed().as_secs_f32();
    let direction =
        (enemy_position + Vec3::Y * 0.3 - position - Vec3::Y * 0.65).normalize_or_zero();
    state.game_yaw = (-direction.x).atan2(-direction.z);
    state.game_pitch = -direction.y.asin();
    let mut capture = None;
    match probe.stage {
        1 if tick > 1 && probe.origin == Vec3::ZERO => {
            probe.origin = enemy_position;
        }
        1 if seconds > 2. => {
            capture = Some("fps-approach");
            probe.stage = 2;
        }
        2 if health < 100. => {
            capture = Some("fps-enemy-fire");
            if let Some(session) = &mut state.session {
                session.paused = true;
            }
            fps_review_tab(&mut state, "Scene");
            state.focus = enemy_position + Vec3::Y * 0.95;
            state.yaw = -0.65;
            state.pitch = 0.12;
            state.distance = 2.7;
            probe.stage = 13;
        }
        13 if seconds > 2. => {
            fps_review_tab(&mut state, "Game");
            if let Some(session) = &mut state.session {
                session.paused = false;
            }
            probe.stage = 3;
            probe.since = Instant::now();
        }
        3 if reloading => {
            capture = Some("fps-enemy-reload");
            if let Some(session) = &mut state.session {
                session.paused = true;
            }
            fps_review_tab(&mut state, "Scene");
            state.focus = enemy_position + Vec3::Y * 0.85;
            state.yaw = -0.3;
            state.pitch = 0.12;
            state.distance = 2.7;
            probe.stage = 4;
        }
        4 if seconds > 2. => {
            fps_review_tab(&mut state, "Game");
            if let Some(session) = &mut state.session {
                session.paused = false;
            }
            probe.stage = 5;
            probe.since = Instant::now();
        }
        5 if enemy_health <= 0. => {
            capture = Some("fps-enemy-defeated");
            *state.action_serials.entry("Reload".into()).or_default() += 1;
            probe.stage = 6;
        }
        5 if seconds > 0.6 * probe.shots as f32 + 0.4 && probe.shots < 3 => {
            *state.action_serials.entry("Fire".into()).or_default() += 1;
            probe.shots += 1;
        }
        6 if seconds > 1. => {
            capture = Some("fps-player-reload");
            probe.stage = 7;
        }
        7 if seconds > 4. => {
            if let Some(entity) = state
                .active_scene_mut()
                .entities
                .iter_mut()
                .find(|entity| entity.id == player_id)
            {
                entity.transform.position.y = -30.;
            }
            state.sequence += 1;
            state.send_edit();
            probe.stage = 8;
            probe.since = Instant::now();
        }
        8 if recoveries > 0 && position.y > 0. => {
            capture = Some("fps-spawn-recovery");
            probe.stage = 9;
        }
        9 if seconds > 2. => {
            // Exercise the safety volume with a game/editor teleport outside X/Z.
            if let Some(entity) = state
                .active_scene_mut()
                .entities
                .iter_mut()
                .find(|entity| entity.id == player_id)
            {
                entity.transform.position.x = 60.;
            }
            state.sequence += 1;
            state.send_edit();
            probe.stage = 10;
            probe.since = Instant::now();
        }
        10 if seconds > 1. && position.x < 47. => {
            capture = Some("fps-world-border");
            probe.stage = 11;
        }
        11 if seconds > 2. => {
            fps_review_tab(&mut state, "Scene");
            if let Some(session) = &mut state.session {
                session.paused = true;
            }
            state.focus = Vec3::ZERO;
            state.yaw = -0.6;
            state.pitch = 0.8;
            state.distance = 82.;
            capture = Some("fps-arena-96m");
            probe.stage = 12;
        }
        12 if seconds > 2. => {
            write_fps_report(&mut probe, &state, &status, true);
            exit.write(AppExit::Success);
        }
        _ => {}
    }
    if let Some(label) = capture {
        state.capture(label);
        let origin = probe.origin;
        probe.observations.push(serde_json::json!({
            "label": label, "file": state.capture, "tick": tick,
            "player_position": position, "player_health": health,
            "enemy_position": enemy_position, "enemy_health": enemy_health,
            "enemy_displacement": enemy_position.distance(origin),
            "enemy_reloading": reloading, "boundary_recoveries": recoveries,
        }));
        probe.since = Instant::now();
    }
}
fn fps_review_tab(state: &mut EditorState, tab: &str) {
    state.game_view = tab == "Game";
    if let Some(dock) = &mut state.dock
        && let Some(path) = dock.find_tab(&tab.to_owned())
    {
        let _ = dock.set_active_tab(path);
    }
}
fn write_fps_report(
    probe: &mut FpsReview,
    state: &EditorState,
    status: &GraphicsStatus,
    complete: bool,
) {
    let report = serde_json::json!({
        "complete": complete, "stage": probe.stage, "observations": probe.observations,
        "renderer": status, "metrics": state.live.as_ref().map(|snapshot| serde_json::json!({
            "tick": snapshot.metrics.tick, "footsteps": snapshot.metrics.footstep_count,
            "nav_polygons": snapshot.metrics.nav_polygons, "routes_rebuilt": snapshot.metrics.routes_rebuilt,
            "boundary_recoveries": snapshot.metrics.boundary_recoveries,
            "simulation_ms": null, "memory_bytes": null,
        })),
        "note": "Real native render and embedded gameplay. Controlled camera and temporary Play edits; no scene saved. No manual playtest or audio listening.",
    });
    let _ = tdark_core::io::atomic_write(&state.capture_directory.join("fps-report.json"), &report);
    probe.enabled = false;
}

#[derive(Resource)]
pub struct ReflectionProbe {
    enabled: bool,
    stage: u8,
    since: Instant,
    observations: Vec<serde_json::Value>,
}
impl Default for ReflectionProbe {
    fn default() -> Self {
        Self {
            enabled: std::env::args().any(|arg| arg == "--capture-reflections"),
            stage: 0,
            since: Instant::now(),
            observations: Vec::new(),
        }
    }
}
impl ReflectionProbe {
    pub fn active(&self) -> bool {
        self.enabled
    }
}
pub fn capture_reflections(
    mut probe: ResMut<ReflectionProbe>,
    mut state: ResMut<EditorState>,
    status: Res<GraphicsStatus>,
    mut exit: MessageWriter<AppExit>,
) {
    if !probe.enabled {
        return;
    }
    let seconds = probe.since.elapsed().as_secs_f32();
    if seconds > 180. {
        finish(
            &mut probe,
            &state,
            "Tempo esgotado; capturas incompletas",
            &mut exit,
        );
        return;
    }
    let ready = !status.gpu.is_empty()
        && status.pipeline_health.pending == 0
        && status.pipeline_health.errors.is_empty();
    if probe.stage == 0 {
        if !ready
            || state.elapsed < 3.
            || (state.project.code_manifest.is_some() && state.game_module.is_none())
        {
            return;
        }
        if !status.ray_tracing_available {
            finish(
                &mut probe,
                &state,
                "Ray Tracing indisponível neste backend",
                &mut exit,
            );
            return;
        }
        state.start();
        let Some(session) = &mut state.session else {
            return;
        };
        session.paused = true;
        let graphics = &mut state.settings.current.graphics;
        graphics.reconstruction = Reconstruction::Off;
        graphics.frame_generation = Reconstruction::Off;
        graphics.ray_tracing = RayTracing::Off;
        graphics.bloom = false;
        state.status = "Comparação de reflexos / raster / câmera fixa".into();
        probe.stage = 1;
        probe.since = Instant::now();
        return;
    }
    let capture = match probe.stage {
        1 if ready && seconds > 4. => Some("reflections-raster"),
        3 if ready && seconds > 8. => Some("reflections-realtime"),
        5 if ready && seconds > 8. => Some("reflections-reference-raw"),
        12 if ready && seconds > 8. => Some("reflections-reference-denoised"),
        8 if ready && seconds > 8. => Some("reflections-no-objects"),
        10 if ready && seconds > 12. => Some("reflections-ray-reconstruction"),
        _ => None,
    };
    if let Some(label) = capture {
        state.capture(label);
        probe.observations.push(serde_json::json!({
            "label": label,
            "file": state.capture,
            "renderer": &*status,
            "reference_denoise": state.settings.current.graphics.path_tracing_denoise,
            "offscreen_objects_enabled": state.active_scene().entities.iter()
                .filter(|entity| entity.name.starts_with("FORA DA CÂMERA"))
                .map(|entity| (entity.name.clone(), entity.enabled)).collect::<Vec<_>>(),
        }));
        probe.stage += 1;
        probe.since = Instant::now();
        return;
    }
    match probe.stage {
        2 if seconds > 2. => {
            state.settings.current.graphics.ray_tracing = RayTracing::Realtime;
            state.status = "Comparação de reflexos / RT em tempo real / câmera fixa".into();
            probe.stage = 3;
            probe.since = Instant::now();
        }
        4 if seconds > 2. && status.ray_reconstruction_available => {
            state.settings.current.graphics.reconstruction = Reconstruction::Dlss;
            state.settings.current.graphics.reconstruction_quality =
                tdark_core::graphics::ReconstructionQuality::NativeAa;
            state.status =
                "Comparação de reflexos / DLSS Ray Reconstruction / resolução nativa".into();
            probe.stage = 10;
            probe.since = Instant::now();
        }
        4 | 11 if seconds > 2. => {
            state.settings.current.graphics.reconstruction = Reconstruction::Off;
            state.settings.current.graphics.ray_tracing = RayTracing::Reference;
            state.settings.current.graphics.path_tracing_denoise = false;
            state.status = "Comparação de reflexos / path tracing / câmera fixa".into();
            probe.stage = 5;
            probe.since = Instant::now();
        }
        6 if seconds > 2. => {
            state.settings.current.graphics.path_tracing_denoise = true;
            // Equal accumulation time for the raw/filtered comparison.
            state.settings.current.graphics.ray_tracing = RayTracing::Off;
            probe.stage = 14;
            probe.since = Instant::now();
        }
        14 if seconds > 2. => {
            state.settings.current.graphics.ray_tracing = RayTracing::Reference;
            state.status = "Comparação de reflexos / path tracing / filtro de ruído".into();
            probe.stage = 12;
            probe.since = Instant::now();
        }
        13 if seconds > 2. => {
            for entity in &mut state.active_scene_mut().entities {
                if entity.name.starts_with("FORA DA CÂMERA") {
                    entity.enabled = false;
                }
            }
            state.sequence += 1;
            state.send_edit();
            // Remove and recreate the reference renderer to clear its accumulation.
            state.settings.current.graphics.ray_tracing = RayTracing::Off;
            probe.stage = 7;
            probe.since = Instant::now();
        }
        7 if seconds > 2. => {
            state.settings.current.graphics.ray_tracing = RayTracing::Reference;
            state.status = "Controle negativo / objetos fora da câmera removidos".into();
            probe.stage = 8;
            probe.since = Instant::now();
        }
        9 if seconds > 3. => {
            let files_exist = probe.observations.iter().all(|observation| {
                observation["file"].as_str().is_some_and(|path| {
                    std::fs::metadata(path).is_ok_and(|metadata| metadata.len() > 0)
                })
            });
            if files_exist {
                finish(
                    &mut probe,
                    &state,
                    "Capturas gravadas; avaliação visual pendente",
                    &mut exit,
                );
            }
        }
        _ => {}
    }
}
fn finish(
    probe: &mut ReflectionProbe,
    state: &EditorState,
    outcome: &str,
    exit: &mut MessageWriter<AppExit>,
) {
    let report = serde_json::json!({ "outcome": outcome, "scene": state.path,
        "visual_assessment": "Pendente de inspeção das imagens; não é aprovação automática de reflexos",
        "observations": probe.observations });
    let _ = tdark_core::io::atomic_write(
        &state.capture_directory.join("reflection-report.json"),
        &report,
    );
    probe.enabled = false;
    exit.write(AppExit::Success);
}

/// Opt-in native evidence for editor overlays and prefab presentation.
#[derive(Resource)]
pub struct EditorReview {
    enabled: bool,
    stage: u8,
    since: Instant,
    observations: Vec<serde_json::Value>,
}
impl Default for EditorReview {
    fn default() -> Self {
        Self {
            enabled: std::env::args().any(|arg| arg == "--capture-editor-review"),
            stage: 0,
            since: Instant::now(),
            observations: Vec::new(),
        }
    }
}
pub fn capture_editor_review(
    mut probe: ResMut<EditorReview>,
    mut state: ResMut<EditorState>,
    status: Res<GraphicsStatus>,
    overlay: Query<
        (&Camera, &GlobalTransform, &bevy::camera::RenderTarget),
        With<crate::selection::SelectionCamera>,
    >,
    selected_meshes: Query<
        &bevy::camera::visibility::ViewVisibility,
        With<crate::selection::SelectionMesh>,
    >,
    mut exit: MessageWriter<AppExit>,
    mut commands: Commands,
) {
    if !probe.enabled {
        return;
    }
    let seconds = probe.since.elapsed().as_secs_f32();
    let ready = !status.gpu.is_empty()
        && status.pipeline_health.pending == 0
        && status.pipeline_health.errors.is_empty();
    if probe.stage == 0 && ready && state.elapsed > 5. {
        let selected = state
            .active_scene()
            .entities
            .iter()
            .find(|entity| entity.gltf_asset.is_some() && entity.name.contains("Flight Helmet"))
            .map(|entity| (entity.id, state.active_scene().world_position(entity.id)));
        if let Some((id, position)) = selected {
            state.selected = Some(id);
            state.focus = position + Vec3::Y * 1.5;
            state.distance = 5.3;
        }
        state.game_view = false;
        state.asset_browser.navigate_to("Prefabs/Characters".into());
        state.settings.current.graphics.ray_tracing = RayTracing::Realtime;
        probe.stage = 1;
        probe.since = Instant::now();
    } else if ready && ((probe.stage == 1 && seconds > 8.) || (probe.stage == 3 && seconds > 8.)) {
        let label = if probe.stage == 1 {
            "selection-rt-prefab-grid"
        } else {
            "selection-path-tracing"
        };
        state.capture(label);
        for (_, _, target) in &overlay {
            if let bevy::camera::RenderTarget::Image(target) = target {
                commands
                    .spawn(bevy::render::view::screenshot::Screenshot::image(
                        target.handle.clone(),
                    ))
                    .observe(bevy::render::view::screenshot::save_to_disk(
                        state.capture_directory.join(format!("{label}-overlay.png")),
                    ));
            }
        }
        probe.observations.push(serde_json::json!({
            "file": state.capture, "renderer": &*status, "selected": state.selected,
            "selection_meshes": selected_meshes.iter().count(),
            "selection_meshes_visible": selected_meshes.iter().filter(|visibility| visibility.get()).count(),
            "overlay": overlay.iter().map(|(camera, transform, _)| serde_json::json!({
                "active": camera.is_active, "position": transform.translation().to_array()
            })).collect::<Vec<_>>()
        }));
        probe.stage += 1;
        probe.since = Instant::now();
    } else if probe.stage == 2 && seconds > 2. {
        state.settings.current.graphics.ray_tracing = RayTracing::Reference;
        probe.stage = 3;
        probe.since = Instant::now();
    } else if (probe.stage == 4 && seconds > 3.) || seconds > 180. {
        let _ = tdark_core::io::atomic_write(
            &state.capture_directory.join("selection-report.json"),
            &probe.observations,
        );
        probe.enabled = false;
        exit.write(AppExit::Success);
    }
}
