use crate::state::EditorState;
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
    selected: Option<PathBuf>,
}

fn file_row(
    ui: &mut egui::Ui,
    path: &std::path::Path,
    directory: bool,
    bytes: u64,
    selected: bool,
) -> egui::Response {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), 28.),
        egui::Sense::click_and_drag(),
    );
    let visuals = ui.style().interact_selectable(&response, selected);
    if selected || response.hovered() {
        ui.painter().rect_filled(rect, 2., visuals.bg_fill);
    }
    let center = rect.left_center() + egui::vec2(12., 0.);
    if directory {
        let color = egui::Color32::from_rgb(205, 177, 104);
        ui.painter().rect_filled(
            egui::Rect::from_center_size(center, egui::vec2(15., 10.)),
            1.,
            color,
        );
        ui.painter().rect_filled(
            egui::Rect::from_min_size(center + egui::vec2(-7.5, -8.), egui::vec2(7., 4.)),
            1.,
            color,
        );
    } else {
        ui.painter().rect_stroke(
            egui::Rect::from_center_size(center, egui::vec2(11., 15.)),
            1.,
            egui::Stroke::new(1., visuals.text_color()),
            egui::StrokeKind::Inside,
        );
    }
    let name_width = rect.width() * 0.64;
    ui.painter()
        .with_clip_rect(egui::Rect::from_min_max(
            rect.min + egui::vec2(25., 0.),
            egui::pos2(rect.left() + name_width - 8., rect.bottom()),
        ))
        .text(
            rect.left_center() + egui::vec2(25., 0.),
            egui::Align2::LEFT_CENTER,
            name.as_ref(),
            egui::FontId::proportional(13.),
            visuals.text_color(),
        );
    let kind = if directory {
        "Folder"
    } else {
        path.extension()
            .and_then(|value| value.to_str())
            .unwrap_or("File")
    };
    ui.painter().text(
        egui::pos2(rect.left() + name_width, rect.center().y),
        egui::Align2::LEFT_CENTER,
        kind,
        egui::FontId::proportional(12.),
        ui.visuals().weak_text_color(),
    );
    if !directory {
        ui.painter().text(
            rect.right_center() - egui::vec2(8., 0.),
            egui::Align2::RIGHT_CENTER,
            format!("{:.1} KiB", bytes as f64 / 1024.),
            egui::FontId::proportional(12.),
            ui.visuals().weak_text_color(),
        );
    }
    response.on_hover_text(path.display().to_string())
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
    ui.separator();
    ui.horizontal(|ui| {
        ui.label("Name");
        ui.add_space((ui.available_width() * 0.5).max(0.));
        ui.weak("Type / Size");
    });
    egui::ScrollArea::vertical().show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 1.;
        for (path, directory, bytes) in files.iter().skip(browser.page * 100).take(100) {
            let extension = path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_lowercase();
            let model = matches!(extension.as_str(), "glb" | "gltf");
            ui.push_id(path, |ui| {
                let response = file_row(
                    ui,
                    path,
                    *directory,
                    *bytes,
                    browser.selected.as_ref() == Some(path),
                );
                if response.clicked() {
                    browser.selected = Some(path.clone());
                }
                if model {
                    model_rects.push((path.clone(), response.rect));
                    response.dnd_set_drag_payload(AssetDrop(path.clone()));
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
