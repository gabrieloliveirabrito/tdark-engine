use glam::Vec3;
use tdark_core::{
    audio::{AnimationPlayback, FootstepMode, MAX_PENDING_FOOTSTEPS},
    physics::FIXED_DT,
    scene::{Animator, Primitive, Scene, SceneEntity},
    simulation::{InputFrame, Simulation},
};

fn animator() -> Animator {
    Animator {
        asset: "walk.glb".into(),
        clip: 0,
        speed: 1.,
        duration_seconds: 1.,
        foot_markers: vec![0.25, 0.75],
        once: false,
        restart: 0,
    }
}
fn walking(markers: bool) -> (Simulation, u64) {
    let mut scene = Scene::new(&Default::default());
    scene.entities.retain(|e| e.living.is_some());
    let player = &mut scene.entities[0];
    let id = player.id;
    player.transform.position = Vec3::new(-6., 1., 0.);
    let foot = player.footsteps.as_mut().unwrap();
    foot.stride_metres = 0.4;
    foot.surface_sounds.insert(
        "wood".into(),
        vec!["wood-a.wav".into(), "wood-b.wav".into()],
    );
    if markers {
        player.animator = Some(animator());
    }
    let mut platform = SceneEntity::primitive(Primitive::Cube, Vec3::new(0., 0.1, 0.));
    platform.transform.scale = Vec3::new(30., 0.2, 8.);
    platform.collider.as_mut().unwrap().surface = "wood".into();
    scene.entities.push(platform);
    let mut sim = Simulation::new(scene);
    for _ in 0..60 {
        sim.advance(FIXED_DT, &InputFrame::default());
    }
    assert!(sim.physics.grounded[&id]);
    (sim, id)
}
fn walk(sim: &mut Simulation, ticks: usize) {
    for _ in 0..ticks {
        sim.advance(
            FIXED_DT,
            &InputFrame {
                direction: Vec3::X,
                ..Default::default()
            },
        );
    }
}

#[test]
fn clip_markers_follow_speed_wraps_reverse_pause_and_clip_changes() {
    let mut animator = animator();
    let mut playback = AnimationPlayback::new(&animator);
    assert_eq!(playback.advance(&animator, 0.25), 1);
    assert_eq!(playback.advance(&animator, 0.5), 1);
    assert_eq!(playback.advance(&animator, 2.5), 5);
    assert!((playback.phase(0.) - 0.25).abs() < 0.00001);
    animator.speed = -1.;
    assert_eq!(playback.advance(&animator, 1.), 2);
    animator.speed = 0.;
    assert_eq!(playback.advance(&animator, 4.), 0);
    animator.clip = 1;
    assert_eq!(playback.advance(&animator, 0.), 0);
    assert_eq!(playback.elapsed_seconds, 0.);
}

#[test]
fn grounded_steps_choose_surface_variants_and_survive_snapshot_coalescing() {
    let (mut sim, id) = walking(false);
    walk(&mut sim, 90);
    let first = sim.snapshot();
    assert!(first.footstep_events.len() >= 10);
    assert!(first.footstep_events.iter().all(|e| e.entity == id
        && e.surface == "wood"
        && e.sample.starts_with("wood-")
        && e.position.y > 1.));
    assert_ne!(
        first.footstep_events[0].sample,
        first.footstep_events[1].sample
    );
    for _ in 0..10 {
        sim.snapshot();
    }
    let latest = sim.snapshot();
    assert_eq!(
        latest.footstep_events[0].sequence,
        first.footstep_events[0].sequence
    );
    let ack = latest.footstep_events.last().unwrap().sequence;
    sim.advance(
        0.,
        &InputFrame {
            paused: true,
            acknowledged_footstep: ack,
            ..Default::default()
        },
    );
    assert!(sim.snapshot().footstep_events.is_empty());
    let emitter = sim.scene.entity(id).unwrap().footsteps.as_ref().unwrap();
    assert_eq!(emitter.sample("unknown", 0), Some("step.wav"));
}

#[test]
fn humanoid_uses_animation_contacts_while_fallback_uses_distance() {
    let (mut sim, id) = walking(true);
    let start = sim.metrics.footstep_count;
    walk(&mut sim, 120);
    assert_eq!(sim.metrics.footstep_count - start, 4);
    let elapsed = sim.animation_playback[&id].elapsed_seconds;
    sim.advance(
        5.,
        &InputFrame {
            paused: true,
            ..Default::default()
        },
    );
    assert_eq!(sim.animation_playback[&id].elapsed_seconds, elapsed);
    assert_eq!(sim.metrics.footstep_count - start, 4);
    for _ in 0..60 {
        sim.advance(FIXED_DT, &InputFrame::default());
    }
    assert_eq!(
        sim.metrics.footstep_count - start,
        4,
        "no walking sounds from an idle clip"
    );
    sim.scene.entities[0].footsteps.as_mut().unwrap().mode = FootstepMode::Distance;
    walk(&mut sim, 30);
    assert!(sim.metrics.footstep_count - start > 7);
}

#[test]
fn character_contacts_can_follow_an_animated_child_rig_by_typed_reference() {
    let (mut sim, id) = walking(false);
    let mut rig = SceneEntity::primitive(Primitive::Cube, Vec3::new(0., -0.9, 0.));
    rig.parent = Some(id);
    rig.mesh = None;
    rig.collider = None;
    rig.animator = Some(animator());
    let rig_id = rig.id;
    sim.scene.entities[0]
        .footsteps
        .as_mut()
        .unwrap()
        .animation_source = Some(tdark_core::scene::EntityRef::new(rig_id));
    sim.scene.entities.push(rig);
    sim.scene.validate().unwrap();
    walk(&mut sim, 120);
    assert_eq!(sim.metrics.footstep_count, 4);
    assert!(sim.animation_playback.contains_key(&rig_id));
    sim.scene.entities.retain(|e| e.id != rig_id);
    assert!(sim.scene.validate().is_err());
}

#[test]
fn unacknowledged_stream_is_bounded_and_never_replays_acknowledged_events() {
    let (mut sim, _) = walking(false);
    sim.scene.entities[0]
        .footsteps
        .as_mut()
        .unwrap()
        .stride_metres = 0.001;
    walk(&mut sim, 15);
    assert_eq!(sim.footsteps.len(), MAX_PENDING_FOOTSTEPS);
    assert!(sim.metrics.audio_events_dropped > 0);
    let ack = sim.footsteps.back().unwrap().sequence;
    sim.advance(
        0.,
        &InputFrame {
            acknowledged_footstep: ack,
            ..Default::default()
        },
    );
    walk(&mut sim, 1);
    assert!(sim.footsteps.iter().all(|e| e.sequence > ack));
}

#[test]
fn rejects_invalid_audio_paths_marker_times_and_durations() {
    let mut scene = Scene::new(&Default::default());
    let id = scene
        .entities
        .iter()
        .find(|e| e.living.is_some())
        .unwrap()
        .id;
    let player = scene.entities.iter_mut().find(|e| e.id == id).unwrap();
    player.footsteps.as_mut().unwrap().fallback_sounds = vec!["../private.wav".into()];
    assert!(scene.validate().is_err());
    scene
        .entities
        .iter_mut()
        .find(|e| e.id == id)
        .unwrap()
        .footsteps
        .as_mut()
        .unwrap()
        .fallback_sounds = vec!["steps/wood.wav".into()];
    let mut animation = animator();
    animation.foot_markers.push(1.);
    scene
        .entities
        .iter_mut()
        .find(|e| e.id == id)
        .unwrap()
        .animator = Some(animation);
    assert!(scene.validate().is_err());
}

#[test]
fn all_volume_buses_apply_live_and_restore_after_preview_expiry() {
    use tdark_core::{audio::AudioBus, settings::Settings};
    let mut settings = Settings::default();
    let original = settings.current.clone();
    let mut draft = original.clone();
    draft.volumes.master = 0.5;
    draft.volumes.footsteps = 0.2;
    draft.volumes.objects = 0.4;
    draft.volumes.music = 0.6;
    draft.volumes.interface = 0.8;
    settings
        .apply_with_timeout(draft, std::time::Duration::from_secs(15))
        .unwrap();
    for (bus, expected) in [
        (AudioBus::Footsteps, 0.05),
        (AudioBus::Objects, 0.1),
        (AudioBus::Music, 0.15),
        (AudioBus::Interface, 0.2),
    ] {
        assert!((settings.current.volumes.gain(bus, 0.5) - expected).abs() < 0.00001);
    }
    settings.tick(std::time::Duration::from_secs(15));
    assert_eq!(settings.current, original);
}
