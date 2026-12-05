//! Opt-in native profiling protocol. Captures actual renderer output and timings.
use crate::{graphics::GraphicsStatus, state::EditorState};
use bevy::prelude::*;
use std::time::Instant;
use tdark_core::{
    graphics::{GraphicsBackend, RayTracing, RayTracingQuality},
    scene::Scene,
};

#[derive(Resource, Default)]
struct Review {
    template: Option<Scene>,
    stage: usize,
    end: usize,
    configured: bool,
    started: Option<Instant>,
    sampling: Option<Instant>,
    samples: Vec<f32>,
    received: u64,
    records: Vec<serde_json::Value>,
    finished: bool,
    capture_wait: Option<Instant>,
}
const LABELS: [&str; 13] = [
    "raster-0",
    "raster-10k",
    "raster-50k",
    "wind-transition",
    "wind-paused",
    "planar-marker",
    "planar-control",
    "ssr",
    "probe",
    "rt-realtime",
    "path-tracing",
    "embedded-dx12",
    "embedded-vulkan",
];
pub fn install(app: &mut App) {
    if std::env::args().any(|a| a == "--capture-vegetation") {
        let args = std::env::args().collect::<Vec<_>>();
        let stage = args
            .windows(2)
            .find(|a| a[0] == "--vegetation-review-start")
            .and_then(|a| a[1].parse::<usize>().ok())
            .unwrap_or(0)
            .min(LABELS.len() - 1);
        let end = args
            .windows(2)
            .find(|pair| pair[0] == "--vegetation-review-end")
            .and_then(|pair| pair[1].parse::<usize>().ok())
            .unwrap_or(LABELS.len())
            .clamp(stage + 1, LABELS.len());
        let records = if stage > 0 {
            tdark_core::io::read(
                &app.world()
                    .resource::<EditorState>()
                    .capture_directory
                    .join("vegetation-report.json"),
            )
            .unwrap_or_default()
        } else {
            vec![]
        };
        app.insert_resource(Review {
            stage,
            end,
            records,
            ..Default::default()
        })
        .add_systems(
            Update,
            capture
                .after(crate::view::update)
                .after(crate::graphics::apply),
        );
    }
}
fn configure(stage: usize, state: &mut EditorState, template: &Scene) {
    if stage <= 2 {
        state.stop();
        state.scene = template.clone();
        state.game_view = false;
        state.focus = Vec3::new(0., 1., 18.);
        state.distance = 12.;
        state.yaw = 0.;
        state.pitch = 0.23;
        if stage == 0 {
            state.scene.vegetation.clear();
        }
        if stage == 1 {
            for layer in &mut state.scene.vegetation {
                layer.cells = layer
                    .cells
                    .iter()
                    .enumerate()
                    .filter(|(index, _)| index % 5 == 0)
                    .map(|(_, entry)| entry)
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect();
            }
        }
    } else if state.session.is_none() {
        state.scene = template.clone();
        state.start();
        state.game_yaw = 0.;
        state.game_pitch = 0.;
        state.third_person = false;
    }
    state.settings.current.graphics.ray_tracing = RayTracing::Off;
    let reflection = &mut state.settings.current.graphics.raster_reflections;
    reflection.ssr = true;
    reflection.planar = true;
    reflection.probes = true;
    if let Some(session) = &mut state.session {
        session.paused = false;
    }
    if stage >= 3 {
        let scene = state.active_scene_mut();
        let mut wind = scene.environment.wind.clone();
        wind.enabled = true;
        if stage == 3 {
            wind.velocity = Vec3::new(6., 0., -2.);
            let _ = scene.environment.transition_wind(wind, 2.);
        } else if stage != 4 {
            wind.enabled = false;
            let _ = scene.environment.set_wind(wind);
        }
        if let Some(marker) = scene.entities.iter_mut().find(|e| e.id == 91010) {
            marker.enabled = stage != 6;
        }
        state.send_edit();
    }
    if (4..=8).contains(&stage) {
        if let Some(session) = &mut state.session {
            session.paused = true;
        }
    }
    if stage == 5 || stage == 6 {
        let r = &mut state.settings.current.graphics.raster_reflections;
        r.ssr = false;
        r.probes = false;
    }
    if stage == 7 {
        if let Some(marker) = state
            .active_scene_mut()
            .entities
            .iter_mut()
            .find(|e| e.id == 91010)
        {
            marker.transform.position = Vec3::new(-5., 1.5, 18.);
            marker.transform.scale = Vec3::splat(0.8);
        }
        state.send_edit();
        let r = &mut state.settings.current.graphics.raster_reflections;
        r.planar = false;
        r.probes = false;
    }
    if stage == 8 {
        if let Some(marker) = state
            .active_scene_mut()
            .entities
            .iter_mut()
            .find(|e| e.id == 91010)
        {
            marker.transform.position = Vec3::new(-12., 2., 29.);
            marker.transform.scale = Vec3::splat(2.);
        }
        state.send_edit();
        let r = &mut state.settings.current.graphics.raster_reflections;
        r.ssr = false;
        r.planar = false;
    }
    if stage == 9 {
        state.settings.current.graphics.ray_tracing = RayTracing::Realtime;
        state.settings.current.graphics.ray_tracing_quality = RayTracingQuality::Performance;
        let mut wind = state.active_scene().environment.wind.clone();
        wind.enabled = true;
        let _ = state.active_scene_mut().environment.set_wind(wind);
        state.send_edit();
    }
    if stage == 10 {
        state.settings.current.graphics.ray_tracing = RayTracing::Reference;
        if let Some(session) = &mut state.session {
            session.paused = true;
        }
    }
    if stage == 11 {
        crate::preview::launch(state, GraphicsBackend::DirectX12);
    }
    if stage == 12 {
        crate::preview::launch(state, GraphicsBackend::Vulkan);
    }
}
fn capture(
    mut review: ResMut<Review>,
    mut state: ResMut<EditorState>,
    status: Res<GraphicsStatus>,
    foliage: Res<crate::foliage::FoliageCache>,
    timings: Res<crate::diagnostics::CpuTimings>,
    mut exit: MessageWriter<AppExit>,
) {
    if review.finished {
        return;
    }
    if let Some(started) = review.capture_wait {
        if started.elapsed().as_secs_f32() < 2. {
            return;
        }
        review.capture_wait = None;
        review.stage += 1;
        review.configured = false;
        if review.stage >= review.end {
            finish(&mut review, &mut state, &mut exit);
            return;
        }
    }
    if review.template.is_none() {
        if state.game_module.is_none() && state.project.code_manifest.is_some() {
            return;
        }
        review.template = Some(state.scene.clone());
    }
    if !review.configured {
        let template = review.template.as_ref().unwrap().clone();
        configure(review.stage, &mut state, &template);
        review.configured = true;
        review.started = Some(Instant::now());
        review.sampling = None;
        review.samples.clear();
        review.received = state.preview.as_ref().map_or(0, |p| p.delivered);
    }
    let actual = state
        .preview
        .as_ref()
        .map(|p| p.status.clone())
        .unwrap_or_else(|| status.clone());
    let error = state.preview.as_ref().and_then(|p| p.error.clone());
    if error.is_some()
        || !actual.pipeline_health.errors.is_empty()
        || review.started.unwrap().elapsed().as_secs() > 90
    {
        let record = serde_json::json!({"stage":LABELS[review.stage],"error":error,"pipeline_errors":actual.pipeline_health.errors,"timeout":review.started.unwrap().elapsed().as_secs()>90});
        review.records.push(record);
        finish(&mut review, &mut state, &mut exit);
        return;
    }
    let ready = review.started.unwrap().elapsed().as_secs_f32() > 8.
        && !foliage.stats.pending
        && !actual.terrain_materials.loading
        && actual.terrain_materials.ready == actual.terrain_materials.total
        && actual.pipeline_health.pending == 0
        && actual.pipeline_health.ready > 0
        && state.preview.as_ref().is_none_or(|p| p.delivered > 20);
    if !ready {
        return;
    }
    if review.sampling.is_none() {
        review.sampling = Some(Instant::now());
        review.received = state.preview.as_ref().map_or(0, |p| p.delivered);
        review.samples.clear();
    }
    review.samples.push(state.cpu_ms);
    let elapsed = review.sampling.unwrap().elapsed().as_secs_f64();
    if elapsed < 5. {
        return;
    }
    let mut sorted = review.samples.clone();
    sorted.sort_by(f32::total_cmp);
    let average = sorted.iter().sum::<f32>() / sorted.len().max(1) as f32;
    let p99 = sorted[((sorted.len() as f32 * 0.99) as usize).min(sorted.len() - 1)];
    let incoming = state
        .preview
        .as_ref()
        .map(|p| (p.delivered - review.received) as f64 / elapsed);
    let record = serde_json::json!({"stage":LABELS[review.stage],"editor_frame_mean_ms":average,"editor_frame_p99_ms":p99,"editor_loop_fps":1000./average,"game_received_frames_per_second":incoming,"game_presented_fps":null,"renderer":actual,"cpu_stage_ms":timings.snapshot(),"wind":state.active_scene().environment.wind,"wind_seconds":state.active_scene().environment.wind_seconds,"simulation_tick":state.live.as_ref().map(|s|s.metrics.tick)});
    let mut record = record;
    state.capture(LABELS[review.stage]);
    record["capture"] = serde_json::json!(state.capture);
    record["profile"] = serde_json::json!(
        "development: opt-level=1, dependency opt-level=2; optimized GPU shaders unless --graphics-debug"
    );
    review.records.push(record);
    let _ = tdark_core::io::atomic_write(
        &state.capture_directory.join("vegetation-report.json"),
        &review.records,
    );
    review.capture_wait = Some(Instant::now());
}
fn finish(review: &mut Review, state: &mut EditorState, exit: &mut MessageWriter<AppExit>) {
    let _ = tdark_core::io::atomic_write(
        &state.capture_directory.join("vegetation-report.json"),
        &review.records,
    );
    review.finished = true;
    state.stop();
    if !std::env::args().any(|arg| arg == "--vegetation-review-keep-open") {
        exit.write(AppExit::Success);
    }
}
