use crate::{state::EditorState, ui};
use bevy_egui::egui;
use std::{path::PathBuf, time::Instant};

#[derive(Clone)]
pub struct AssetDrop(pub PathBuf);

#[derive(Default)]
pub struct AssetBrowser {
    directory: PathBuf,
    filter: String,
    files: Vec<(PathBuf, bool, u64)>,
    refreshed: Option<Instant>,
    error: Option<String>,
    page: usize,
    drag: Option<(PathBuf, egui::Pos2)>,
}

pub fn root(project: &std::path::Path) -> PathBuf {
    let preferred = project.join("Assets");
    if preferred.is_dir() {
        preferred
    } else {
        project.join("assets")
    }
}

pub fn show(state: &mut EditorState, ui: &mut egui::Ui) {
    let mut browser = std::mem::take(&mut state.asset_browser);
    let root = root(&state.project_dir);
    ui.horizontal(|ui| {
        if ui.button("Assets").clicked() {
            browser.directory.clear();
            browser.refreshed = None;
            browser.page = 0;
        }
        if !browser.directory.as_os_str().is_empty() && ui.button("Subir pasta").clicked() {
            browser.directory.pop();
            browser.refreshed = None;
            browser.page = 0;
        }
        ui.weak(browser.directory.display().to_string());
        if ui.button("Atualizar").clicked() {
            browser.refreshed = None;
        }
    });
    ui.horizontal(|ui| {
        ui.label("Buscar nesta pasta");
        if ui.text_edit_singleline(&mut browser.filter).changed() {
            browser.page = 0;
        }
        ui.menu_button("Criar objeto primitivo", |ui| {
            for kind in tdark_core::scene::Primitive::ALL {
                if ui.button(kind.label()).clicked() {
                    ui::add_primitive(state, kind);
                    ui.close();
                }
            }
        });
    });
    if browser
        .refreshed
        .is_none_or(|last| last.elapsed().as_secs_f32() > 2.)
    {
        let result = (|| -> Result<Vec<_>, String> {
            let directory = root
                .join(&browser.directory)
                .canonicalize()
                .map_err(|e| e.to_string())?;
            let canonical_root = root.canonicalize().map_err(|e| e.to_string())?;
            if !directory.starts_with(&canonical_root) {
                return Err("Pasta fora de Assets".into());
            }
            let mut files = Vec::new();
            for entry in std::fs::read_dir(directory).map_err(|e| e.to_string())? {
                let entry = entry.map_err(|e| e.to_string())?;
                let kind = entry.file_type().map_err(|e| e.to_string())?;
                if kind.is_symlink() {
                    continue;
                }
                let bytes = entry.metadata().map_err(|e| e.to_string())?.len();
                files.push((
                    browser.directory.join(entry.file_name()),
                    kind.is_dir(),
                    bytes,
                ));
            }
            files.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
            Ok(files)
        })();
        match result {
            Ok(files) => {
                browser.files = files;
                browser.error = None;
            }
            Err(error) => {
                browser.files.clear();
                browser.error = Some(error);
            }
        }
        browser.refreshed = Some(Instant::now());
    }
    if let Some(error) = &browser.error {
        ui.colored_label(egui::Color32::LIGHT_RED, error);
    }
    let filter = browser.filter.to_lowercase();
    let files = browser
        .files
        .iter()
        .filter(|(path, _, _)| {
            path.file_name()
                .is_some_and(|name| name.to_string_lossy().to_lowercase().contains(&filter))
        })
        .cloned()
        .collect::<Vec<_>>();
    let pages = files.len().div_ceil(100).max(1);
    browser.page = browser.page.min(pages - 1);
    ui.horizontal(|ui| {
        if ui
            .add_enabled(browser.page > 0, egui::Button::new("Anterior"))
            .clicked()
        {
            browser.page -= 1;
        }
        ui.weak(format!(
            "{} arquivos · página {} de {}",
            files.len(),
            browser.page + 1,
            pages
        ));
        if ui
            .add_enabled(browser.page + 1 < pages, egui::Button::new("Próxima"))
            .clicked()
        {
            browser.page += 1;
        }
    });
    let mut model_rects = Vec::new();
    egui::ScrollArea::vertical().show(ui, |ui| {
        for (path, directory, bytes) in files.iter().skip(browser.page * 100).take(100) {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            let extension = path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_lowercase();
            let model = matches!(extension.as_str(), "glb" | "gltf");
            ui.horizontal(|ui| {
                ui.monospace(if *directory {
                    "PASTA"
                } else if model {
                    "MODELO"
                } else {
                    &extension
                });
                let response = if model {
                    ui.dnd_drag_source(
                        egui::Id::new(("asset", path)),
                        AssetDrop(path.clone()),
                        |ui| {
                            ui.label(name.as_ref());
                        },
                    )
                    .response
                } else {
                    ui.button(name.as_ref())
                };
                if model {
                    model_rects.push((path.clone(), response.rect));
                }
                if model && ui.small_button("Inserir").clicked() {
                    let center = state.viewport.center();
                    state.pending_asset_drop =
                        Some((path.clone(), bevy::prelude::Vec2::new(center.x, center.y)));
                }
                if response.double_clicked() {
                    if *directory {
                        browser.directory = path.clone();
                        browser.page = 0;
                        browser.refreshed = None;
                    } else if extension == "json" && path.starts_with("Scenes") {
                        state.open_scene(root.join(path));
                    }
                }
                if !directory {
                    ui.weak(format!("{:.1} KiB", *bytes as f64 / 1024.));
                }
                response.on_hover_text(path.display().to_string());
            });
        }
    });
    // Preserve the actual press/release positions even when a fast drag spans
    // one rendered frame. Picking uses the final cursor position; assets must
    // retain the press origin so a busy GPU cannot turn a drag into a scene click.
    let buttons = ui.input(|input| {
        input
            .events
            .iter()
            .filter_map(|event| {
                if let egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    ..
                } = event
                {
                    Some((*pos, *pressed))
                } else {
                    None
                }
            })
            .collect::<Vec<_>>()
    });
    for (position, pressed) in buttons {
        if pressed {
            browser.drag = model_rects
                .iter()
                .find(|(_, rect)| rect.contains(position))
                .map(|(path, _)| (path.clone(), position));
        } else if let Some((path, origin)) = browser.drag.take()
            && !state.game_view
            && origin.distance(position) > 4.
            && state.viewport.contains(position)
        {
            state.pending_asset_drop =
                Some((path, bevy::prelude::Vec2::new(position.x, position.y)));
        }
    }
    if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
        browser.drag = None;
    }
    ui.weak("Duplo clique abre pastas e cenas. Arraste GLB/glTF para a aba Scene.");
    state.asset_browser = browser;
}
