//! Exercise the actual runtime binary and IPC without requiring a GPU.
use std::{
    path::PathBuf,
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};
use tdark_core::{
    io,
    scene::{History, Scene},
    simulation::{InputFrame, SceneEdit, Snapshot},
};
struct Runtime(Child);
impl Drop for Runtime {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
fn wait_snapshot(dir: &std::path::Path, min_tick: u64) -> Snapshot {
    let start = Instant::now();
    loop {
        if let Ok(s) = io::read::<Snapshot>(&dir.join("snapshot.json"))
            && s.metrics.tick >= min_tick
        {
            return s;
        }
        assert!(
            start.elapsed() < Duration::from_secs(8),
            "runtime did not provide snapshot"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}
#[test]
fn play_pause_apply_by_id_undo_and_stop() {
    let temp = std::env::temp_dir();
    let dir = temp.join(format!("tdark-play-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let original = Scene::new(&Default::default());
    let id = original.entities[1].id;
    io::atomic_write(&dir.join("initial.json"), &original).unwrap();
    io::atomic_write(&dir.join("scene.json"), &original).unwrap();
    let mut input = InputFrame {
        direction: glam_vec(),
        sequence: 1,
        ..Default::default()
    };
    io::atomic_write(&dir.join("input.json"), &input).unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_tdark-runtime"));
    command
        .arg("--headless-session")
        .arg(&dir)
        .stdout(Stdio::null())
        .stderr(Stdio::inherit());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let mut runtime = Runtime(command.spawn().unwrap());
    assert_ne!(runtime.0.id(), std::process::id());
    let moving = wait_snapshot(&dir, 50);
    assert!(moving.scene.entity(id).unwrap().transform.position.x > 0.5);
    assert_eq!(io::load_scene(&dir.join("scene.json")).unwrap(), original);
    input.paused = true;
    input.sequence = 2;
    io::atomic_write(&dir.join("input.json"), &input).unwrap();
    std::thread::sleep(Duration::from_millis(100));
    let paused = wait_snapshot(&dir, 24);
    std::thread::sleep(Duration::from_millis(100));
    let still = wait_snapshot(&dir, 24);
    assert_eq!(paused.metrics.tick, still.metrics.tick);
    assert!(still.sample_sequence > paused.sample_sequence);
    assert!(still.paused);
    assert!(!still.footstep_events.is_empty());
    let acknowledged_event = still.footstep_events.last().unwrap().sequence;
    assert_eq!(
        still.footstep_events[0].sequence,
        moving.footstep_events[0].sequence
    );
    input.acknowledged_footstep = acknowledged_event;
    input.sequence += 1;
    io::atomic_write(&dir.join("input.json"), &input).unwrap();
    let started = Instant::now();
    loop {
        let snapshot = wait_snapshot(&dir, 50);
        if snapshot.footstep_events.is_empty() {
            break;
        }
        assert!(started.elapsed() < Duration::from_secs(3));
        std::thread::sleep(Duration::from_millis(20));
    }
    let mut spawn = still.scene.entities[0].clone();
    spawn.name = "Edited spawn".into();
    io::atomic_write(
        &dir.join("edit.json"),
        &SceneEdit {
            sequence: 1,
            entities: vec![spawn],
            ..Default::default()
        },
    )
    .unwrap();
    let wait_for_edit = |sequence| {
        let start = Instant::now();
        loop {
            let s = wait_snapshot(&dir, 24);
            if s.last_edit_sequence >= sequence {
                return s;
            }
            assert!(start.elapsed() < Duration::from_secs(3));
            std::thread::sleep(Duration::from_millis(20));
        }
    };
    let acknowledged = wait_for_edit(1);
    assert_eq!(acknowledged.metrics.tick, still.metrics.tick);
    assert_eq!(acknowledged.scene.entities[0].name, "Edited spawn");
    assert_eq!(
        acknowledged.scene.entity(id).unwrap().transform,
        still.scene.entity(id).unwrap().transform
    );
    let mut invalid = acknowledged.scene.entity(id).unwrap().clone();
    invalid.transform.scale = tdark_core::math::Vec3::ZERO;
    io::atomic_write(
        &dir.join("edit.json"),
        &SceneEdit {
            sequence: 2,
            entities: vec![invalid],
            ..Default::default()
        },
    )
    .unwrap();
    let rejected = wait_for_edit(2);
    assert!(rejected.edit_error.is_some());
    assert!(rejected.scene.validate().is_ok());
    assert!(runtime.0.try_wait().unwrap().is_none());
    let mut edited = original.clone();
    let mut history = History::default();
    history.checkpoint(&edited);
    edited.apply_editable(&still.scene, Some(id));
    io::atomic_write(&dir.join("scene.json"), &edited).unwrap();
    assert_eq!(
        io::load_scene(&dir.join("scene.json"))
            .unwrap()
            .entity(id)
            .unwrap()
            .transform,
        still.scene.entity(id).unwrap().transform
    );
    history.undo(&mut edited);
    assert_eq!(edited, original);
    input.paused = false;
    input.direction = tdark_core::math::Vec3::ZERO;
    input.sequence += 1;
    input.jump_serial = 1;
    input.jump = false;
    io::atomic_write(&dir.join("input.json"), &input).unwrap();
    let jumped = wait_snapshot(&dir, still.metrics.tick + 1);
    assert!(jumped.scene.entity(id).unwrap().velocity.y > 4.);
    input.stop = true;
    input.sequence += 1;
    io::atomic_write(&dir.join("input.json"), &input).unwrap();
    let started = Instant::now();
    loop {
        if let Some(status) = runtime.0.try_wait().unwrap() {
            assert!(status.success());
            break;
        }
        assert!(started.elapsed() < Duration::from_secs(3));
        std::thread::sleep(Duration::from_millis(20));
    }
    drop(runtime);
    let resolved: PathBuf = dir.canonicalize().unwrap();
    assert!(resolved.starts_with(temp.canonicalize().unwrap()));
    std::fs::remove_dir_all(resolved).unwrap();
}
fn glam_vec() -> tdark_core::math::Vec3 {
    tdark_core::math::Vec3::X
}
