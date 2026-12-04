mod game;
mod gameplay;

fn main() {
    let args = std::env::args().collect::<Vec<_>>();
    if let Some(output) = args.windows(2).find(|a| a[0] == "--describe-classes") {
        if let Err(error) =
            tdark_core::io::atomic_write(std::path::Path::new(&output[1]), &gameplay::definitions())
        {
            eprintln!("{error}");
            std::process::exit(1);
        }
        return;
    }
    tdark_desktop::run_game(|| Box::new(game::SandboxGame::default()));
}
