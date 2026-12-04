use std::{
    path::Path,
    time::{Duration, Instant},
};
use tdark_core::{
    io,
    simulation::{InputFrame, SceneEdit, Simulation},
};
pub fn run(
    dir: &Path,
    game: tdark_core::game::GameFactory,
) -> Result<(), Box<dyn std::error::Error>> {
    let scene = io::load_scene(&dir.join("initial.json"))?;
    let mut sim = Simulation::new(scene);
    sim.set_game(game());
    let mut input = InputFrame::default();
    let mut last = Instant::now();
    let mut edit_seq = 0;
    let mut last_input = Instant::now();
    loop {
        let now = Instant::now();
        let dt = now.duration_since(last).as_secs_f32();
        last = now;
        if let Ok(frame) = io::read::<InputFrame>(&dir.join("input.json")) {
            if frame.sequence != input.sequence {
                last_input = now;
            }
            input = frame;
        }
        if input.stop || last_input.elapsed() > Duration::from_secs(15) {
            break;
        }
        if let Ok(edit) = io::read::<SceneEdit>(&dir.join("edit.json"))
            && edit.sequence > edit_seq
        {
            edit_seq = edit.sequence;
            if let Err(error) = sim.apply_edit(edit) {
                eprintln!("Edição recusada: {error}");
            }
        }
        let tick = Instant::now();
        sim.advance(dt, &input);
        sim.metrics.simulation_ms = tick.elapsed().as_secs_f32() * 1000.;
        let mut system = sysinfo::System::new();
        system.refresh_processes(
            sysinfo::ProcessesToUpdate::Some(&[sysinfo::Pid::from_u32(std::process::id())]),
            true,
        );
        sim.metrics.memory_bytes = system
            .process(sysinfo::Pid::from_u32(std::process::id()))
            .map(|p| p.memory())
            .unwrap_or(0);
        io::atomic_write(&dir.join("snapshot.json"), &sim.snapshot())?;
        std::thread::sleep(Duration::from_millis(8));
    }
    Ok(())
}
