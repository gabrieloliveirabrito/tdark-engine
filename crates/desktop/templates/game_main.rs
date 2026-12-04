use tdark_core::{game::GameCode, scene::{Scene, ClassDefinition}, physics::Physics};

/// Add the gameplay classes of this project here or in src/gameplay/.
struct MyGame;
impl GameCode for MyGame {
    fn before_physics(&mut self, _scene: &mut Scene, _physics: &Physics, _delta_seconds: f32) {
    }
}
fn main() {
    let args = std::env::args().collect::<Vec<_>>();
    if let Some(output) = args.windows(2).find(|a| a[0] == "--describe-classes") {
        let definitions: Vec<ClassDefinition> = Vec::new();
        if let Err(error) = tdark_core::io::atomic_write(std::path::Path::new(&output[1]), &definitions) {
            eprintln!("{error}"); std::process::exit(1);
        }
        return;
    }
    tdark_desktop::run_game(|| Box::new(MyGame));
}
