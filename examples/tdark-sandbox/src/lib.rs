pub mod game;
pub mod gameplay;

tdark_core::export_game_plugin!(
    || Box::new(game::SandboxGame::default()),
    gameplay::definitions
);
