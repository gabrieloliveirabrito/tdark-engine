use crate::state::EditorState;
use bevy_egui::egui::{self, RichText};
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    process::Command,
};
use tdark_core::{
    io,
    scene::{Project, Scene},
};
pub struct ProjectBuild {
    child: std::process::Child,
    log: PathBuf,
}
#[derive(Default)]
pub struct CodeWatch {
    observed: Option<u64>,
    attempted: Option<u64>,
    ready: bool,
    changed: Option<std::time::Instant>,
    scanned: Option<std::time::Instant>,
}

fn code_signature(root: &Path) -> (u64, std::time::SystemTime) {
    use std::hash::{Hash, Hasher};
    fn visit(path: &Path, hash: &mut impl Hasher, newest: &mut std::time::SystemTime) {
        let Ok(metadata) = path.metadata() else {
            return;
        };
        if metadata.is_dir() {
            let Ok(entries) = path.read_dir() else { return };
            let mut paths = entries.flatten().map(|e| e.path()).collect::<Vec<_>>();
            paths.sort();
            for child in paths {
                if !child.is_symlink() {
                    visit(&child, hash, newest);
                }
            }
        } else if path
            .extension()
            .is_some_and(|extension| extension == "rs" || extension == "toml")
        {
            path.hash(hash);
            metadata.len().hash(hash);
            if let Ok(time) = metadata.modified() {
                time.hash(hash);
                *newest = (*newest).max(time);
            }
        }
    }
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    let mut newest = std::time::UNIX_EPOCH;
    for path in [
        root.join("src"),
        root.join("Cargo.toml"),
        root.join("build.rs"),
    ] {
        visit(&path, &mut hash, &mut newest);
    }
    // An SDK update must refresh the native module too. Assets are deliberately
    // outside this signature so editing textures or scenes cannot trigger Cargo.
    if let Ok(sdk) = sdk_directory() {
        visit(&sdk.join("crates/core/src"), &mut hash, &mut newest);
        visit(&sdk.join("crates/core/Cargo.toml"), &mut hash, &mut newest);
    }
    (hash.finish(), newest)
}

fn project_binary(state: &EditorState) -> Option<PathBuf> {
    let name = state.project.game_crate.as_ref()?.replace('-', "_");
    Some(state.project_dir.join("target/debug").join(format!(
        "{}{name}.{}",
        std::env::consts::DLL_PREFIX,
        std::env::consts::DLL_EXTENSION
    )))
}
fn install_module(state: &mut EditorState) -> Result<(), String> {
    let path = project_binary(state).ok_or("Projeto sem nome do m?dulo Rust")?;
    let module = crate::game_module::GameModule::load(&path, &state.project_dir)?;
    state.project.classes = module.classes()?;
    if let Some(session) = &mut state.session {
        let scene = state
            .live
            .as_ref()
            .map(|live| &live.scene)
            .unwrap_or(&state.scene);
        session.runtime = crate::game_module::EmbeddedRuntime::Module(module.create(scene)?);
    }
    state.game_module = Some(module);
    Ok(())
}

pub fn watch_code(state: &mut EditorState) {
    if state.launcher
        || state.standalone
        || state.project.code_manifest.is_none()
        || state
            .code_watch
            .scanned
            .is_some_and(|time| time.elapsed().as_secs_f32() < 1.)
    {
        return;
    }
    state.code_watch.scanned = Some(std::time::Instant::now());
    let (signature, newest) = code_signature(&state.project_dir);
    if state.code_watch.observed != Some(signature) {
        if state.code_watch.observed.is_none()
            && project_binary(state)
                .and_then(|p| p.metadata().ok())
                .and_then(|m| m.modified().ok())
                .is_some_and(|time| time >= newest)
        {
            match install_module(state) {
                Ok(()) => {
                    state.code_watch.attempted = Some(signature);
                    state.code_watch.ready = true;
                }
                Err(error) => state.log(error),
            }
        } else {
            state.code_watch.ready = false;
        }
        state.code_watch.observed = Some(signature);
        state.code_watch.changed = Some(std::time::Instant::now());
    }
    if state.project_build.is_none()
        && state.code_watch.attempted != state.code_watch.observed
        && state
            .code_watch
            .changed
            .is_some_and(|time| time.elapsed().as_secs_f32() >= 1.)
    {
        build(state);
    }
}

fn hidden(command: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    #[cfg(not(windows))]
    let _ = command;
}
fn sdk_directory() -> Result<PathBuf, String> {
    let installed = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.join("sdk/tdark-engine")));
    let candidates = [
        std::env::var_os("TDARK_ENGINE_SOURCE").map(PathBuf::from),
        installed,
        Some(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")),
    ];
    candidates
        .into_iter()
        .flatten()
        .find(|p| p.join("crates/desktop/Cargo.toml").is_file())
        .and_then(|p| p.canonicalize().ok())
        .ok_or_else(|| "SDK Rust da engine não encontrado".into())
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct RecentProject {
    pub name: String,
    pub directory: PathBuf,
}
#[derive(Default, Serialize, Deserialize)]
struct Preferences {
    recent: Vec<RecentProject>,
}
fn preferences_file() -> PathBuf {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from))
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config")
        })
        .join("TDark/editor.json")
}
pub fn recent() -> Vec<RecentProject> {
    io::read::<Preferences>(&preferences_file())
        .unwrap_or_default()
        .recent
}
fn forget(directory: &Path) -> Result<(), String> {
    let mut items = recent();
    items.retain(|item| item.directory != directory);
    io::atomic_write(&preferences_file(), &Preferences { recent: items })
        .map_err(|error| error.to_string())
}
pub fn remember(directory: &Path, name: &str) {
    let mut items = recent();
    items.retain(|item| item.directory != directory);
    items.insert(
        0,
        RecentProject {
            name: name.into(),
            directory: directory.into(),
        },
    );
    items.truncate(20);
    let _ = io::atomic_write(&preferences_file(), &Preferences { recent: items });
}
pub fn create(directory: &Path, name: &str) -> Result<(), String> {
    if name.trim().is_empty() {
        return Err("Informe o nome do projeto".into());
    }
    if directory.exists()
        && std::fs::read_dir(directory)
            .map_err(|e| e.to_string())?
            .next()
            .is_some()
    {
        return Err("Escolha uma pasta vazia para criar o projeto".into());
    }
    let package = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect::<String>();
    let package = format!("game-{}", package.trim_matches('-'));
    let sdk = sdk_directory()?;
    std::fs::create_dir_all(directory).map_err(|e| e.to_string())?;
    let directory = directory.canonicalize().map_err(|e| e.to_string())?;
    let sdk = sdk.canonicalize().map_err(|e| e.to_string())?;
    if directory.starts_with(sdk.join("crates")) || directory == sdk {
        return Err("Escolha uma pasta de projeto; não use o core ou a raiz da engine".into());
    }
    let project = Project {
        name: name.trim().into(),
        code_manifest: Some("Cargo.toml".into()),
        game_crate: Some(package.clone()),
        class_export: true,
        ..Default::default()
    };
    std::fs::create_dir_all(directory.join("Assets")).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(directory.join("src")).map_err(|e| e.to_string())?;
    std::fs::write(
        directory.join("Assets/step.wav"),
        include_bytes!("../assets/default-step.wav"),
    )
    .map_err(|e| e.to_string())?;
    std::fs::write(
        directory.join(".gitignore"),
        "/target/\n/.tdark/\n/dist/\n*.log\n",
    )
    .map_err(|e| e.to_string())?;
    std::fs::write(directory.join("README.md"), format!("# {}\n\nProjeto TDark independente da engine. Cenas em scenes/, assets em assets/ e código do jogo em src/.\n", project.name)).map_err(|e|e.to_string())?;
    let core = sdk.join("crates/core").to_string_lossy().replace('\\', "/");
    let desktop = sdk
        .join("crates/desktop")
        .to_string_lossy()
        .replace('\\', "/");
    let renderer_patch = sdk
        .join("vendor/bevy_render")
        .to_string_lossy()
        .replace('\\', "/");
    let manifest = format!(
        r#"[package]
name = {package:?}
version = "0.1.0"
edition = "2024"

[workspace]

[patch.crates-io]
bevy_render = {{ path = {renderer_patch:?} }}

[lib]
crate-type = ["cdylib", "rlib"]

[[bin]]
name = {package:?}
path = "src/main.rs"
required-features = ["runtime"]

[features]
default = []
runtime = ["dep:tdark-desktop"]

[dependencies]
tdark-core = {{ path = {core:?} }}
tdark-desktop = {{ path = {desktop:?}, optional = true }}
"#
    );
    std::fs::write(directory.join("Cargo.toml"), manifest).map_err(|e| e.to_string())?;
    std::fs::write(
        directory.join("src/lib.rs"),
        include_str!("../templates/game_lib.rs"),
    )
    .map_err(|e| e.to_string())?;
    std::fs::write(
        directory.join("src/main.rs"),
        include_str!("../templates/game_main.rs"),
    )
    .map_err(|e| e.to_string())?;
    io::atomic_write(&directory.join(&project.entry_scene), &Scene::new(&project))
        .map_err(|e| e.to_string())?;
    // Commit marker is written last: incomplete directories are not offered as projects.
    io::atomic_write(&directory.join("project.json"), &project).map_err(|e| e.to_string())?;
    remember(&directory, &project.name);
    Ok(())
}
pub fn open(state: &mut EditorState, directory: PathBuf) {
    let result = (|| -> Result<(), String> {
        let directory = directory.canonicalize().map_err(|e| e.to_string())?;
        let project: Project =
            io::read(&directory.join("project.json")).map_err(|e| e.to_string())?;
        io::load_scene(&directory.join(&project.entry_scene)).map_err(|e| e.to_string())?;
        let mut command = Command::new(std::env::current_exe().map_err(|e| e.to_string())?);
        command.arg("--project").arg(&directory);
        hidden(&mut command);
        command.spawn().map_err(|e| e.to_string())?;
        remember(&directory, &project.name);
        state.exit_requested = true;
        Ok(())
    })();
    if let Err(error) = result {
        state.log(error);
    }
}
pub fn build(state: &mut EditorState) {
    if state.project_build.is_some() {
        return;
    }
    state.code_watch.attempted = state.code_watch.observed;
    state.code_watch.ready = false;
    let result = (|| -> Result<ProjectBuild, String> {
        let manifest = state
            .project
            .code_manifest
            .as_ref()
            .ok_or("Projeto sem manifesto Rust")?;
        let log = state.project_dir.join(".tdark/build.log");
        std::fs::create_dir_all(log.parent().unwrap()).map_err(|e| e.to_string())?;
        let output = std::fs::File::create(&log).map_err(|e| e.to_string())?;
        let mut command = Command::new("cargo");
        command
            .arg("build")
            .arg("--lib")
            .arg("--no-default-features")
            .arg("--manifest-path")
            .arg(state.project_dir.join(manifest))
            .current_dir(&state.project_dir)
            .stdout(output.try_clone().map_err(|e| e.to_string())?)
            .stderr(output);
        hidden(&mut command);
        Ok(ProjectBuild {
            child: command.spawn().map_err(|e| e.to_string())?,
            log,
        })
    })();
    match result {
        Ok(build) => {
            state.project_build = Some(build);
            state.log("Compilando código Rust do projeto…");
        }
        Err(error) => state.log(error),
    }
}
pub fn poll_build(state: &mut EditorState) {
    let Some(mut build) = state.project_build.take() else {
        return;
    };
    match build.child.try_wait() {
        Ok(Some(exit)) if exit.success() => match install_module(state) {
            Ok(()) => {
                state.code_watch.ready = state.code_watch.attempted == state.code_watch.observed;
                let _ = io::atomic_write(&state.project_dir.join("project.json"), &state.project);
                state.log("Scripts atualizados ? m?dulo carregado no editor ? Play sem compila??o");
            }
            Err(error) => state.log(error),
        },
        Ok(Some(_)) => {
            state.play_requested = false;
            use std::io::{Read, Seek};
            let mut tail = String::new();
            if let Ok(mut file) = std::fs::File::open(&build.log) {
                let len = file.metadata().map(|m| m.len()).unwrap_or(0);
                let _ = file.seek(std::io::SeekFrom::Start(len.saturating_sub(8192)));
                let mut bytes = Vec::new();
                let _ = file.take(8192).read_to_end(&mut bytes);
                tail = String::from_utf8_lossy(&bytes).into_owned();
            }
            state.log(format!(
                "Compilação falhou. {}\n{tail}",
                build.log.display()
            ));
            if let Some(dock) = &mut state.dock
                && let Some(path) = dock.find_tab(&"Console".to_owned())
            {
                let _ = dock.set_active_tab(path);
            }
        }
        Ok(None) => state.project_build = Some(build),
        Err(error) => state.log(error.to_string()),
    }
}
pub fn report_asset_errors(
    mut state: bevy::prelude::ResMut<EditorState>,
    mut failures: bevy::prelude::MessageReader<bevy::asset::UntypedAssetLoadFailedEvent>,
) {
    for failure in failures.read() {
        state.log(format!(
            "Asset não carregado: {}\n{}",
            failure.path, failure.error
        ));
        if let Some(dock) = &mut state.dock
            && let Some(path) = dock.find_tab(&"Console".to_owned())
        {
            let _ = dock.set_active_tab(path);
        }
    }
}
pub fn show(state: &mut EditorState, ctx: &mut egui::Context) {
    crate::ui::theme(ctx);
    let mut root = crate::ui::root_ui(ctx);
    egui::CentralPanel::default().show(&mut root, |ui| {
        ui.add_space(45.);
        ui.horizontal(|ui| {
            ui.add_space(50.);
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("TDARK ENGINE")
                        .size(15.)
                        .color(egui::Color32::from_rgb(132, 213, 166)),
                );
                ui.add_space(16.);
                ui.heading(RichText::new("Seu próximo mundo.").size(38.));
                ui.label("Crie um projeto independente ou continue de onde parou.");
                ui.add_space(25.);
                ui.horizontal(|ui| {
                    if ui
                        .add_sized([170., 42.], egui::Button::new("+  Novo projeto"))
                        .clicked()
                    {
                        state.create_project_open = true;
                    }
                    if ui
                        .add_sized([170., 42.], egui::Button::new("Abrir projeto…"))
                        .clicked()
                        && let Some(folder) = rfd::FileDialog::new().pick_folder()
                    {
                        open(state, folder);
                    }
                });
                ui.add_space(35.);
                ui.heading("Recentes");
                let items = recent();
                if items.is_empty() {
                    ui.weak("Seus projetos aparecerão aqui depois de criados ou abertos.");
                }
                egui::ScrollArea::vertical()
                    .max_height((ui.available_height() - 75.).max(180.))
                    .show(ui, |ui| {
                for item in items {
                    ui.add_space(8.);
                    egui::Frame::group(ui.style())
                        .inner_margin(16.)
                        .show(ui, |ui| {
                            ui.set_min_width(ui.available_width().min(800.));
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.set_max_width((ui.available_width() - 240.).max(180.));
                                    ui.strong(&item.name);
                                    ui.add(egui::Label::new(RichText::new(item.directory.display().to_string()).weak()).truncate());
                                    if !item.directory.join("project.json").is_file() {
                                        ui.colored_label(egui::Color32::LIGHT_RED, "Projeto não encontrado");
                                    }
                                });
                                if ui
                                    .add_enabled(
                                        item.directory.join("project.json").is_file(),
                                        egui::Button::new("Abrir"),
                                    )
                                    .clicked()
                                {
                                    open(state, item.directory.clone());
                                }
                                if ui.button("Remover da lista")
                                    .on_hover_text("Remove somente o atalho dos recentes; mantém os arquivos no disco.")
                                    .clicked()
                                {
                                    if let Err(error) = forget(&item.directory) {
                                        state.log(format!("Não foi possível atualizar os recentes: {error}"));
                                    } else {
                                        state.status = "Projeto removido dos recentes".into();
                                    }
                                }
                            });
                        });
                }
                });
                ui.add_space(30.);
                ui.weak("Rust · Vulkan / Metal · projetos e código separados da engine");
                ui.label(&state.status);
            });
        });
    });
    if state.create_project_open {
        egui::Window::new("Novo projeto")
            .collapsible(false)
            .show(ctx, |ui| {
                ui.label("Nome");
                ui.text_edit_singleline(&mut state.new_project_name);
                ui.label("Pasta do projeto");
                ui.text_edit_singleline(&mut state.new_project_directory);
                if ui.button("Escolher pasta…").clicked()
                    && let Some(folder) = rfd::FileDialog::new().pick_folder()
                {
                    state.new_project_directory = folder.display().to_string();
                }
                ui.weak("A pasta deve estar vazia. A engine não receberá os arquivos deste jogo.");
                ui.horizontal(|ui| {
                    if ui.button("Criar e abrir").clicked() {
                        let directory = PathBuf::from(&state.new_project_directory);
                        match create(&directory, &state.new_project_name) {
                            Ok(()) => open(state, directory),
                            Err(error) => state.log(error),
                        }
                    }
                    if ui.button("Cancelar").clicked() {
                        state.create_project_open = false;
                    }
                });
            });
    }
}
