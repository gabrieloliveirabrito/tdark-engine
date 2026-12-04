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
    descriptions: std::collections::HashMap<PathBuf, AssetInfo>,
    thumbnails: crate::thumbnails::Thumbnails,
}
impl AssetBrowser {
    pub(crate) fn navigate_to(&mut self, directory: PathBuf) {
        self.directory = directory;
        self.page = 0;
        self.refreshed = None;
    }
}

#[derive(Clone, Default)]
struct AssetInfo {
    name: String,
    kind: String,
    detail: String,
}

fn describe(path: &std::path::Path, absolute: &std::path::Path, directory: bool) -> AssetInfo {
    let filename = path.file_name().unwrap_or_default().to_string_lossy();
    if directory {
        return AssetInfo {
            name: filename.into_owned(),
            kind: "Pasta".into(),
            detail: String::new(),
        };
    }
    if filename.ends_with(".prefab.json") {
        return match tdark_core::io::read::<tdark_core::prefab::Prefab>(absolute) {
            Ok(prefab) => AssetInfo {
                name: prefab
                    .entities
                    .iter()
                    .find(|entity| entity.id == prefab.root)
                    .map(|entity| entity.name.clone())
                    .unwrap_or_else(|| filename.to_string()),
                kind: "Prefab".into(),
                detail: format!("{} objetos", prefab.entities.len()),
            },
            Err(error) => AssetInfo {
                name: filename.trim_end_matches(".prefab.json").into(),
                kind: "Prefab inválido".into(),
                detail: error.to_string(),
            },
        };
    }
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_lowercase();
    let kind = match extension.as_str() {
        "glb" | "gltf" => "Modelo 3D",
        "png" | "jpg" | "jpeg" | "ktx2" => "Textura",
        "wav" | "ogg" | "mp3" => "Áudio",
        "json" if path.starts_with("Scenes") => "Cena",
        _ => "Arquivo",
    };
    AssetInfo {
        name: path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        kind: kind.into(),
        detail: String::new(),
    }
}

fn asset_card(
    ui: &mut egui::Ui,
    info: &AssetInfo,
    directory: bool,
    selected: bool,
    thumbnail: Option<egui::TextureId>,
) -> egui::Response {
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(132., 120.), egui::Sense::click_and_drag());
    let visuals = ui.style().interact_selectable(&response, selected);
    let fill = if selected || response.hovered() {
        visuals.bg_fill
    } else {
        egui::Color32::from_rgb(37, 42, 49)
    };
    let painter = ui.painter().with_clip_rect(rect);
    painter.rect_filled(rect.shrink(2.), 6., fill);
    let center = rect.center_top() + egui::vec2(0., 35.);
    if let Some(texture) = thumbnail {
        painter.image(
            texture,
            egui::Rect::from_center_size(center, egui::vec2(68., 68.)),
            egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
            egui::Color32::WHITE,
        );
    } else if directory {
        let color = egui::Color32::from_rgb(205, 177, 104);
        painter.rect_filled(
            egui::Rect::from_center_size(center, egui::vec2(46., 30.)),
            3.,
            color,
        );
        painter.rect_filled(
            egui::Rect::from_min_size(center + egui::vec2(-23., -22.), egui::vec2(23., 12.)),
            3.,
            color,
        );
    } else {
        let color = if info.kind == "Prefab" {
            egui::Color32::from_rgb(119, 193, 235)
        } else {
            egui::Color32::from_rgb(146, 206, 170)
        };
        let corners = [
            egui::vec2(0., -23.),
            egui::vec2(22., -11.),
            egui::vec2(22., 14.),
            egui::vec2(0., 26.),
            egui::vec2(-22., 14.),
            egui::vec2(-22., -11.),
        ]
        .map(|offset| center + offset);
        painter.add(egui::Shape::closed_line(
            corners.to_vec(),
            egui::Stroke::new(1.8, color),
        ));
        for corner in [corners[1], corners[3], corners[5]] {
            painter.line_segment([center, corner], egui::Stroke::new(1.8, color));
        }
    }
    let text = egui::WidgetText::from(info.name.as_str()).into_galley(
        ui,
        Some(egui::TextWrapMode::Truncate),
        rect.width() - 14.,
        egui::FontId::proportional(13.),
    );
    painter.galley(
        rect.left_top() + egui::vec2(7., 72.),
        text,
        visuals.text_color(),
    );
    painter.text(
        rect.center_bottom() - egui::vec2(0., 15.),
        egui::Align2::CENTER_CENTER,
        &info.kind,
        egui::FontId::proportional(11.),
        ui.visuals().weak_text_color(),
    );
    response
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
    browser.thumbnails.poll(ui.ctx());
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
                browser.thumbnails.refresh(
                    &root,
                    files
                        .iter()
                        .filter(|(path, directory, _)| {
                            !*directory
                                && (path.to_string_lossy().ends_with(".prefab.json")
                                    || path.extension().is_some_and(|extension| {
                                        extension == "glb" || extension == "gltf"
                                    }))
                        })
                        .map(|(path, _, _)| root.join(path)),
                );
                browser.descriptions = files
                    .iter()
                    .map(|(path, directory, _)| {
                        (path.clone(), describe(path, &root.join(path), *directory))
                    })
                    .collect();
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
                || browser
                    .descriptions
                    .get(path)
                    .is_some_and(|info| info.name.to_lowercase().contains(&filter))
        })
        .cloned()
        .collect::<Vec<_>>();
    let pages = files.len().div_ceil(100).max(1);
    browser.page = browser.page.min(pages - 1);
    if pages > 1 {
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
    }
    let mut model_rects = Vec::new();
    ui.separator();
    egui::ScrollArea::vertical().show(ui, |ui| {
        let columns = ((ui.available_width() + 6.) / 138.).floor().max(1.) as usize;
        egui::Grid::new("asset-cards")
            .num_columns(columns)
            .spacing(egui::vec2(6., 6.))
            .show(ui, |ui| {
                for (index, (path, directory, bytes)) in
                    files.iter().skip(browser.page * 100).take(100).enumerate()
                {
                    let extension = path
                        .extension()
                        .and_then(|e| e.to_str())
                        .unwrap_or("")
                        .to_lowercase();
                    let model = matches!(extension.as_str(), "glb" | "gltf");
                    let prefab = path.to_string_lossy().ends_with(".prefab.json");
                    ui.push_id(path, |ui| {
                        let info = browser.descriptions.get(path).cloned().unwrap_or_default();
                        let thumbnail = if model || prefab {
                            browser.thumbnails.get(&root, path)
                        } else {
                            None
                        };
                        let response = asset_card(
                            ui,
                            &info,
                            *directory,
                            browser.selected.as_ref() == Some(path),
                            thumbnail,
                        )
                        .on_hover_text(format!(
                            "{}\n{}\n{:.1} KiB",
                            path.display(),
                            info.detail,
                            *bytes as f64 / 1024.
                        ));
                        if response.clicked() {
                            browser.selected = Some(path.clone());
                        }
                        if model || prefab {
                            model_rects
                                .push((path.clone(), response.rect.intersect(ui.clip_rect())));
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
                    if (index + 1) % columns == 0 {
                        ui.end_row();
                    }
                }
            });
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
    ui.weak("Duplo clique abre pastas e cenas. Arraste modelos ou prefabs para Scene.");
    state.asset_browser = browser;
}
