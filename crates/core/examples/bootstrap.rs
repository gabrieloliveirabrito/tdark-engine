use tdark_core::{
    io,
    scene::{Project, Scene},
};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "../tdark-project".into());
    let p = std::path::Path::new(&dir);
    let project = Project {
        name: "Meu projeto".into(),
        ..Default::default()
    };
    io::atomic_write(&p.join("project.json"), &project)?;
    io::atomic_write(&p.join("Assets/Scenes/main.json"), &Scene::new(&project))?;
    println!("Projeto criado em {}", p.display());
    Ok(())
}
